//! Runtime rebinding through public Application Resources.
use sim_logic::prelude::*;
use std::time::Duration;

#[derive(Copy, Clone, Debug, Eq, PartialEq, Hash)]
enum ActionId {
    Dash,
    Jump,
}
const OLD: PhysicalKeyCode = PhysicalKeyCode::Space;
const NEW: PhysicalKeyCode = PhysicalKeyCode::Enter;
const STEP: Duration = Duration::from_millis(10);
type Settings = BindingControls<ActionId>;
#[derive(Default)]
struct Log {
    edges: Vec<ActionEdge<ActionId>>,
    held: bool,
}
fn key(key: PhysicalKeyCode, state: ButtonState) -> InputEvent {
    InputEvent::key(key, state)
}
fn advance(r: &mut HeadlessRunner<ActionId>, events: &[InputEvent]) -> LogicResult {
    let FrameOutcome::Advanced(report) = r.advance_frame(FrameRequest::new(
        STEP,
        events,
        LogicalViewport::new(640., 480.)?,
    )) else {
        panic!("unexpected rejection")
    };
    assert!(report.failure().is_none());
    Ok(())
}

#[test]
fn capture_suppresses_repeats_and_conflicts_require_explicit_displacement() -> LogicResult {
    let mut config = AppConfig::default();
    config.set_time(TimeConfig::new(STEP, 2)?);
    let mut app = Application::<ActionId>::new(config)?;
    app.bind_key(OLD, ActionId::Dash)?
        .bind_key(NEW, ActionId::Jump)?;
    app.register_app_resource(app.binding_profile())?;
    app.register_app_resource(Settings::default())?;
    app.register_app_resource(Log::default())?;
    app.add_fixed_system(|input: FixedInput<ActionId>, mut log: AppResMut<Log>| {
        log.held = input.held(ActionId::Dash);
        log.edges.extend(input.edges());
    });
    app.add_frame_system(
        |mut settings: AppResMut<Settings>,
         mut profile: AppResMut<BindingProfile<ActionId>>,
         log: AppRes<Log>| {
            if let Some(control) = settings.captured() {
                assert_eq!(control, InputControl::Key(NEW));
                assert_eq!(
                    profile
                        .assign(control, ActionId::Dash)
                        .unwrap_err()
                        .existing,
                    ActionId::Jump
                );
                assert_eq!(profile.remove(control), Some(ActionId::Jump));
                profile.remove(InputControl::Key(OLD));
                profile.assign(control, ActionId::Dash).unwrap();
                settings.apply(profile.clone());
            } else if log.edges.len() == 1 {
                settings.begin_capture();
            }
        },
    );
    let camera = ActiveCamera2d::centered(10.)?;
    let id = app.register_world("capture", move |w| {
        w.spawn(camera)?;
        Ok(())
    })?;
    let mut r = app.build_headless(id)?;
    advance(&mut r, &[key(OLD, ButtonState::Pressed)])?;
    advance(
        &mut r,
        &[
            key(OLD, ButtonState::Pressed),
            key(NEW, ButtonState::Pressed),
        ],
    )?;
    let log = r.app_resource::<Log>().unwrap();
    assert!(!log.held);
    assert_eq!(log.edges.len(), 2);
    assert_eq!(
        log.edges[1].cancellation_reason(),
        Some(InputCancellationReason::BindingsChanged)
    );
    advance(
        &mut r,
        &[
            key(OLD, ButtonState::Released),
            key(NEW, ButtonState::Pressed),
            key(NEW, ButtonState::Released),
        ],
    )?;
    assert_eq!(r.app_resource::<Log>().unwrap().edges.len(), 2);
    advance(
        &mut r,
        &[
            key(OLD, ButtonState::Pressed),
            key(NEW, ButtonState::Pressed),
        ],
    )?;
    let log = r.app_resource::<Log>().unwrap();
    assert!(log.held);
    assert_eq!(log.edges.len(), 3);
    assert_eq!(log.edges[2].control(), InputControl::Key(NEW));
    Ok(())
}

#[test]
fn cancelling_capture_swallows_the_matching_release_and_preserves_original_binding() -> LogicResult
{
    let mut config = AppConfig::default();
    config.set_time(TimeConfig::new(STEP, 2)?);
    let mut app = Application::<ActionId>::new(config)?;
    app.bind_key(OLD, ActionId::Dash)?;
    let mut settings = Settings::default();
    settings.begin_capture();
    app.register_app_resource(settings)?;
    app.register_app_resource(Log::default())?;
    app.add_frame_system(
        |mut controls: AppResMut<Settings>,
         input: FrameInput<ActionId>,
         mut log: AppResMut<Log>| {
            log.edges.extend(input.edges());
            if controls.captured().is_some() {
                controls.cancel_capture();
            }
        },
    );
    let camera = ActiveCamera2d::centered(10.)?;
    let id = app.register_world("cancel", move |w| {
        w.spawn(camera)?;
        Ok(())
    })?;
    let mut r = app.build_headless(id)?;
    advance(&mut r, &[key(OLD, ButtonState::Pressed)])?;
    advance(
        &mut r,
        &[
            key(OLD, ButtonState::Pressed),
            key(OLD, ButtonState::Released),
        ],
    )?;
    assert!(r.app_resource::<Log>().unwrap().edges.is_empty());
    advance(&mut r, &[key(OLD, ButtonState::Pressed)])?;
    assert_eq!(r.app_resource::<Log>().unwrap().edges.len(), 1);
    Ok(())
}

#[test]
fn two_holds_can_be_cancelled_at_limit_one_without_blocking_capture_or_releases() -> LogicResult {
    let mut config = AppConfig::default();
    config.set_time(TimeConfig::new(STEP, 2)?);
    config.set_input_event_limit(1)?;
    let mut app = Application::<ActionId>::new(config)?;
    app.bind_key(OLD, ActionId::Dash)?
        .bind_key(NEW, ActionId::Jump)?;
    app.register_app_resource(Settings::default())?;
    app.register_app_resource(Log::default())?;
    app.add_frame_system(
        |input: FrameInput<ActionId>, mut settings: AppResMut<Settings>| {
            if input.held(ActionId::Dash) && input.held(ActionId::Jump) {
                settings.begin_capture();
            }
        },
    );
    app.add_fixed_system(|input: FixedInput<ActionId>, mut log: AppResMut<Log>| {
        log.edges.extend(input.edges());
    });
    let camera = ActiveCamera2d::centered(10.)?;
    let id = app.register_world("two-holds", move |w| {
        w.spawn(camera)?;
        Ok(())
    })?;
    let mut runner = app.build_headless(id)?;
    advance(&mut runner, &[key(OLD, ButtonState::Pressed)])?;
    advance(&mut runner, &[key(NEW, ButtonState::Pressed)])?;
    advance(&mut runner, &[])?;
    advance(&mut runner, &[key(OLD, ButtonState::Released)])?;
    advance(&mut runner, &[key(NEW, ButtonState::Released)])?;
    advance(&mut runner, &[key(NEW, ButtonState::Pressed)])?;
    let edges = &runner.app_resource::<Log>().unwrap().edges;
    assert_eq!(edges.len(), 4);
    assert!(
        edges[2..]
            .iter()
            .all(|e| e.cancellation_reason() == Some(InputCancellationReason::BindingsChanged))
    );
    assert_eq!(
        runner.app_resource::<Settings>().unwrap().captured(),
        Some(InputControl::Key(NEW))
    );
    Ok(())
}

#[test]
fn idle_binding_controls_change_once_and_focus_loss_ends_capture_in_event_order() -> LogicResult {
    let mut app = Application::<ActionId>::new(AppConfig::default())?;
    app.bind_key(OLD, ActionId::Dash)?;
    let mut settings = Settings::default();
    settings.begin_capture();
    app.register_app_resource(settings)?;
    app.register_app_resource(Vec::<(bool, bool)>::new())?;
    app.add_frame_system(
        |input: FrameInput<ActionId>,
         bindings: AppRes<Settings>,
         mut log: AppResMut<Vec<(bool, bool)>>| {
            log.push((bindings.is_changed(), input.held(ActionId::Dash)));
        },
    );
    let camera = ActiveCamera2d::centered(10.)?;
    let id = app.register_world("idle", move |w| {
        w.spawn(camera)?;
        Ok(())
    })?;
    let mut runner = app.build_headless(id)?;
    for _ in 0..4 {
        advance(&mut runner, &[])?;
    }
    advance(
        &mut runner,
        &[InputEvent::FocusLost, key(OLD, ButtonState::Pressed)],
    )?;
    advance(&mut runner, &[])?;
    assert_eq!(
        runner.app_resource::<Vec<(bool, bool)>>().unwrap(),
        &[
            (true, false),
            (false, false),
            (false, false),
            (false, false),
            (true, true),
            (false, true)
        ]
    );
    Ok(())
}

#[test]
fn zero_scale_discards_queued_edges_and_tracks_holds_without_backlog() -> LogicResult {
    let mut config = AppConfig::default();
    config.set_time(TimeConfig::new(STEP, 2)?);
    config.set_input_event_limit(1)?;
    let mut app = Application::<ActionId>::new(config)?;
    app.bind_key(OLD, ActionId::Dash)?;
    app.register_app_resource(Log::default())?;
    app.add_fixed_system(|input: FixedInput<ActionId>, mut log: AppResMut<Log>| {
        log.edges.extend(input.edges());
        log.held = input.held(ActionId::Dash);
    });
    let camera = ActiveCamera2d::centered(10.)?;
    let id = app.register_world("zero-scale", move |w| {
        w.spawn(camera)?;
        Ok(())
    })?;
    let mut runner = app.build_headless(id)?;
    let viewport = LogicalViewport::new(640., 480.)?;
    assert!(
        matches!(runner.advance_frame(FrameRequest::new(STEP/2, &[key(OLD, ButtonState::Pressed)], viewport)),
        FrameOutcome::Advanced(ref report) if report.fixed_ticks_attempted() == 0)
    );
    runner.set_time_scale(0.)?;
    assert!(runner.is_paused());
    for _ in 0..8 {
        advance(&mut runner, &[key(OLD, ButtonState::Released)])?;
        advance(&mut runner, &[key(OLD, ButtonState::Pressed)])?;
    }
    runner.set_paused(true);
    runner.set_time_scale(1.)?;
    assert!(runner.is_paused());
    runner.set_paused(false);
    assert!(!runner.is_paused());
    assert!(
        matches!(runner.advance_frame(FrameRequest::new(STEP/2, &[], viewport)),
        FrameOutcome::Advanced(ref report) if report.fixed_ticks_attempted() == 1)
    );
    let log = runner.app_resource::<Log>().unwrap();
    assert!(log.edges.is_empty());
    assert!(log.held);
    Ok(())
}
