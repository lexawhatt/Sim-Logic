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
