//! Public runtime contracts across different presentation cadences.
use sim_logic::prelude::*;
use std::time::Duration;

const STEP: Duration = Duration::from_nanos(8_333_333);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Control {
    Charge,
    Fire,
    Next,
}

#[derive(Default)]
struct History {
    ticks: Vec<Vec<ActionEdge<Control>>>,
    values: Vec<i64>,
    paused_releases: usize,
    settings: u32,
}

fn application() -> LogicResult<Application<Control>> {
    let mut config = AppConfig::default();
    config.set_time(TimeConfig::new(STEP, 4)?);
    let mut app = Application::new(config)?;
    app.register_app_resource(History {
        settings: 37,
        ..Default::default()
    })?;
    app.bind_mouse_button(MouseButton::Left, Control::Charge)?;
    app.bind_mouse_button(MouseButton::Right, Control::Fire)?;
    app.bind_key(PhysicalKeyCode::Enter, Control::Next)?;
    app.add_fixed_system(
        |input: FixedInput<Control>, time: FixedTime, mut history: AppResMut<History>| {
            let command = if time.tick_index().is_multiple_of(5) {
                -3
            } else {
                2
            };
            let next = history.values.last().copied().unwrap_or(0) + command;
            history.values.push(next);
            history.ticks.push(input.edges().collect());
        },
    );
    app.add_frame_system(
        |input: FrameInput<Control>, time: FrameTime, mut history: AppResMut<History>| {
            if time.is_paused() {
                history.paused_releases += input.released(Control::Charge).count();
            }
        },
    );
    Ok(app)
}

fn world(app: &mut Application<Control>, name: &str) -> LogicResult<WorldFactoryId> {
    let camera = ActiveCamera2d::centered(10.0)?;
    let circle = CircleVisual::new(1., Color::WHITE)?;
    let other = Transform2d::from_xy(0., 5.)?;
    Ok(app.register_world(name, move |w| {
        w.spawn(camera)?;
        w.spawn((Transform2d::default(), circle))?;
        w.spawn((other, circle))?;
        Ok(())
    })?)
}

fn runner() -> LogicResult<HeadlessRunner<Control>> {
    let mut app = application()?;
    let id = world(&mut app, "fixed")?;
    Ok(app.build_headless(id)?)
}

fn advance(
    r: &mut HeadlessRunner<Control>,
    elapsed: Duration,
    events: &[InputEvent],
    view: Option<(WorldGeneration, Camera2d)>,
) -> LogicResult<LogicFrameReport> {
    let mut request = FrameRequest::new(elapsed, events, LogicalViewport::new(800., 600.)?);
    if let Some((id, camera)) = view {
        request = request.with_presented_camera(id, camera);
    }
    let FrameOutcome::Advanced(report) = r.advance_frame(request) else {
        panic!("frame rejected")
    };
    assert!(report.failure().is_none(), "{:?}", report.failure());
    Ok(report)
}

#[test]
fn equal_tick_commands_survive_different_frame_intervals_and_long_frame_is_bounded() -> LogicResult
{
    let mut slow = runner()?;
    let mut fast = runner()?;
    for _ in 0..60 {
        let _ = advance(&mut slow, STEP * 2, &[], None)?;
        for delta in [STEP / 2, STEP - STEP / 2, STEP / 2, STEP - STEP / 2] {
            let _ = advance(&mut fast, delta, &[], None)?;
        }
        assert_eq!(
            slow.app_resource::<History>().unwrap().values,
            fast.app_resource::<History>().unwrap().values
        );
    }
    assert_eq!(fast.app_resource::<History>().unwrap().values.len(), 120);
    let spike = advance(&mut fast, STEP * 17 + STEP / 2, &[], None)?;
    assert_eq!(spike.fixed_ticks_attempted(), 4);
    assert_eq!(spike.timing().dropped_ticks(), 13);
    assert_eq!(spike.timing().dropped_time(), STEP * 13);
    assert_eq!(
        advance(&mut fast, STEP - STEP / 2, &[], None)?.fixed_ticks_attempted(),
        1
    );
    Ok(())
}

fn moved(x: f32) -> InputEvent {
    InputEvent::pointer_moved(
        PointerSample::new(
            LogicalScreenPosition::new(x, 300.),
            LogicalViewport::new(800., 600.).unwrap(),
        )
        .unwrap(),
    )
}
fn press(button: MouseButton) -> InputEvent {
    InputEvent::mouse_button(button, ButtonState::Pressed)
}
fn release(button: MouseButton) -> InputEvent {
    InputEvent::mouse_button(button, ButtonState::Released)
}

#[test]
fn delayed_edges_retain_cross_action_order_original_camera_and_cancellation() -> LogicResult {
    let mut r = runner()?;
    let id = r.world_generation();
    let a = Camera2d::new(Vec2::new(10., 0.), 10.)?;
    let b = Camera2d::new(Vec2::new(500., 0.), 10.)?;
    let _ = advance(
        &mut r,
        Duration::ZERO,
        &[moved(410.), press(MouseButton::Left)],
        Some((id, a)),
    )?;
    let _ = advance(
        &mut r,
        Duration::ZERO,
        &[
            moved(420.),
            press(MouseButton::Right),
            moved(430.),
            release(MouseButton::Left),
            moved(740.),
        ],
        Some((id, b)),
    )?;
    let _ = advance(&mut r, STEP * 3, &[], None)?;
    let ticks = &r.app_resource::<History>().unwrap().ticks;
    let samples = ticks[0]
        .iter()
        .map(|e| {
            (
                e.action(),
                e.state(),
                e.pointer()
                    .unwrap()
                    .world_position(e.presented_camera().unwrap())
                    .unwrap()
                    .x(),
            )
        })
        .collect::<Vec<_>>();
    assert_eq!(
        samples,
        [
            (Control::Charge, ButtonState::Pressed, 11.),
            (Control::Fire, ButtonState::Pressed, 502.),
            (Control::Charge, ButtonState::Released, 503.)
        ]
    );
    assert!(ticks[1..].iter().all(Vec::is_empty));
    let _ = advance(
        &mut r,
        Duration::ZERO,
        &[press(MouseButton::Left), InputEvent::FocusLost],
        Some((id, b)),
    )?;
    let _ = advance(&mut r, STEP, &[], None)?;
    let edges = &r.app_resource::<History>().unwrap().ticks[3];
    assert_eq!(edges.len(), 3);
    assert!(
        edges[1..]
            .iter()
            .all(|e| e.is_cancelled() && e.presented_camera().is_none())
    );
    assert_eq!(edges[1].action(), Control::Charge);
    Ok(())
}

#[test]
fn teleport_resets_only_selected_histories_then_interpolation_resumes() -> LogicResult {
    for jump_camera in [false, true] {
        let mut app = application()?;
        let id = world(&mut app, "jump")?;
        app.add_fallible_fixed_system(
            move |time: FixedTime,
                  mut transforms: Query<&mut Transform2d>,
                  mut cameras: Query<&mut ActiveCamera2d>|
                  -> LogicResult {
                for mut t in &mut transforms {
                    if time.tick_index() == 0 && t.translation().y() == 0. {
                        t.teleport(Vec2::new(500., 0.))?;
                    } else {
                        t.translate_by(Vec2::new(8., 0.))?;
                    }
                }
                for mut c in &mut cameras {
                    if time.tick_index() == 0 && jump_camera {
                        c.teleport_center(Vec2::new(500., 0.))?;
                    } else {
                        c.pan_by(Vec2::new(8., 0.))?;
                    }
                }
                Ok(())
            },
        );
        let mut r = app.build_headless(id)?;
        for (dt, alpha) in [(STEP, 0.), (STEP / 4, 0.25), (STEP / 2, 0.75)] {
            let _ = advance(&mut r, dt, &[], None)?;
            let frame = r.extracted_frame().unwrap();
            for circle in frame.resolved_circles() {
                let expected = if circle.position().y() == 0. {
                    500.
                } else {
                    8. * alpha
                };
                assert!((circle.position().x() - expected).abs() < 0.001);
            }
            let expected = if jump_camera { 500. } else { 8. * alpha };
            assert!((frame.camera().center().x() - expected).abs() < 0.001);
        }
        let _ = advance(&mut r, STEP - STEP / 4, &[], None)?;
        let frame = r.extracted_frame().unwrap();
        assert!(
            frame
                .resolved_circles()
                .iter()
                .any(|c| (c.position().x() - 504.).abs() < 0.001)
        );
        assert!((frame.camera().center().x() - if jump_camera { 504. } else { 12. }).abs() < 0.001);
    }
    Ok(())
}

#[test]
fn paused_release_and_round_trip_retire_handles_edges_and_camera_but_keep_settings() -> LogicResult
{
    let mut app = application()?;
    let first = world(&mut app, "first")?;
    let second = world(&mut app, "second")?;
    app.add_fallible_frame_system(
        move |input: FrameInput<Control>, mut commands: Commands| -> LogicResult {
            for edge in input.pressed(Control::Next) {
                commands.replace_world(edge.intent(), second)?;
            }
            for edge in input.released(Control::Next) {
                commands.replace_world(edge.intent(), first)?;
            }
            Ok(())
        },
    );
    let mut r = app.build_headless(first)?;
    let old = r.components::<Transform2d>().next().unwrap().0;
    let view = (r.world_generation(), Camera2d::new(Vec2::ZERO, 1.)?);
    let _ = advance(&mut r, STEP, &[press(MouseButton::Left)], None)?;
    r.set_paused(true);
    let _ = advance(&mut r, STEP, &[release(MouseButton::Left)], None)?;
    for state in [ButtonState::Pressed, ButtonState::Released] {
        let _ = advance(
            &mut r,
            STEP,
            &[InputEvent::key(PhysicalKeyCode::Enter, state)],
            None,
        )?;
        assert!(r.component::<Transform2d>(old).is_err());
        assert_eq!(
            r.extracted_frame().unwrap().world_generation(),
            r.world_generation()
        );
    }
    assert_eq!(r.active_world_name(), "first");
    r.set_paused(false);
    let _ = advance(
        &mut r,
        STEP,
        &[moved(450.), press(MouseButton::Right)],
        Some(view),
    )?;
    let h = r.app_resource::<History>().unwrap();
    assert_eq!((h.settings, h.paused_releases, h.ticks.len()), (37, 1, 2));
    assert_eq!(h.ticks[1].len(), 1);
    assert_eq!(h.ticks[1][0].action(), Control::Fire);
    assert!(h.ticks[1][0].presented_camera().is_none());
    Ok(())
}

// Effect policy belongs to the host. This bounded queue bridges stage invocations
// without extending the lifetime of typed ECS events or replaying a fixed tick.
#[test]
fn one_shot_per_press_crosses_catch_up_once_and_overflow_is_reported() -> LogicResult {
    #[derive(Default)]
    struct Effects {
        pending: std::collections::VecDeque<u64>,
        delivered: Vec<u64>,
        dropped: usize,
    }
    let mut app = application()?;
    app.register_app_resource(Effects::default())?;
    app.add_fixed_system(
        |input: FixedInput<Control>, time: FixedTime, mut effects: AppResMut<Effects>| {
            for _ in input.pressed(Control::Fire) {
                if effects.pending.len() == 2 {
                    effects.dropped += 1;
                } else {
                    effects.pending.push_back(time.tick_index());
                }
            }
        },
    );
    app.add_frame_system(|mut effects: AppResMut<Effects>| {
        while let Some(tick) = effects.pending.pop_front() {
            effects.delivered.push(tick);
        }
    });
    let id = world(&mut app, "events")?;
    let mut r = app.build_headless(id)?;
    let tap = [press(MouseButton::Right), release(MouseButton::Right)];
    let _ = advance(&mut r, Duration::ZERO, &tap, None)?;
    let _ = advance(&mut r, STEP * 4, &[], None)?;
    let _ = advance(&mut r, STEP, &tap.repeat(3), None)?;
    let _ = advance(&mut r, STEP * 2, &[], None)?;
    let effects = r.app_resource::<Effects>().unwrap();
    assert_eq!(effects.delivered, [0, 4, 4]);
    assert_eq!(effects.dropped, 1);
    assert!(effects.pending.is_empty());
    Ok(())
}
