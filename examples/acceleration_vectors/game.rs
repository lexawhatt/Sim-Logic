//! One body, one fixed time step. The desktop plot only reads the result.
use sim_logic::prelude::*;

#[path = "paper.rs"]
pub mod paper;
#[path = "trace.rs"]
pub mod trace;

const THRUST: f32 = 5.0;
const START: Vec2 = Vec2::new(8.0, 2.3);
const LAUNCH: Vec2 = Vec2::new(-3.5, 4.8);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BodyAction {
    Up,
    Down,
    Left,
    Right,
    Rest,
    Orbit,
    Pause,
    Exit,
}

const AXIS: DigitalAxis2d<BodyAction> = DigitalAxis2d::new(
    BodyAction::Left,
    BodyAction::Right,
    BodyAction::Down,
    BodyAction::Up,
);

#[derive(Component)]
pub struct Body;

#[derive(Resource, PartialEq, Eq)]
pub enum Mode {
    Ready,
    Orbit,
    Manual,
}

// A first steering input takes over from rest. The demo applies a restoring
// acceleration of -1 / s^2 times displacement from the origin.
fn sample_acceleration(
    input: FixedInput<BodyAction>,
    mut mode: ResMut<Mode>,
    body: Single<
        (
            &mut Transform2d,
            &mut LinearVelocity2d,
            &mut LinearAcceleration2d,
        ),
        With<Body>,
    >,
    mut trace: ResMut<trace::Trace>,
    step: FixedTime,
) -> LogicResult {
    let (mut position, mut velocity, mut acceleration) = body.into_inner();
    let direction = input.normalized_digital_axis(AXIS);
    let stop = input.has_press_occurrence(BodyAction::Rest);
    if stop || (*mode != Mode::Manual && direction != Vec2::ZERO) {
        *mode = Mode::Manual;
        position.teleport(Vec2::ZERO)?;
        velocity.set_velocity(Vec2::ZERO)?;
        trace.clear();
    } else if *mode == Mode::Ready || input.has_press_occurrence(BodyAction::Orbit) {
        *mode = Mode::Orbit;
        position.teleport(START)?;
        velocity.set_velocity(LAUNCH)?;
        trace.prime(START, LAUNCH, step.seconds_f32());
    }
    let applied = match *mode {
        Mode::Orbit => -position.translation(),
        _ if stop => Vec2::ZERO,
        _ => direction * THRUST,
    };
    acceleration.set_acceleration(applied)?;
    Ok(())
}

fn record_motion(
    mode: Res<Mode>,
    body: Single<
        (
            &mut Transform2d,
            &LinearVelocity2d,
            &LinearAcceleration2d,
            &mut LineVisual,
        ),
        With<Body>,
    >,
    mut trace: ResMut<trace::Trace>,
) -> LogicResult {
    let (mut position, velocity, acceleration, mut line) = body.into_inner();
    // The manual flight area leaves space for a five-unit thrust arrow.
    // Wrap without changing velocity or interpolating across the entire page.
    let p = position.translation();
    if *mode == Mode::Manual && (p.x().abs() > 10.0 || p.y().abs() > 3.5) {
        position.teleport(Vec2::new(
            (p.x() + 10.0).rem_euclid(20.0) - 10.0,
            (p.y() + 3.5).rem_euclid(7.0) - 3.5,
        ))?;
    }
    let a = acceleration.acceleration();
    line.set_vector(a)?;
    trace.record(position.translation(), velocity.velocity(), a);
    Ok(())
}

// FrameUpdate still receives the key that resumes a paused simulation.
fn controls(input: FrameInput<BodyAction>, time: FrameTime, mut commands: Commands) -> LogicResult {
    if input.has_press_occurrence(BodyAction::Exit) {
        commands.request_exit()?;
    } else if input.has_press_occurrence(BodyAction::Pause) {
        commands.set_paused(!time.is_paused())?;
    }
    Ok(())
}

#[cfg_attr(
    test,
    allow(dead_code, reason = "the line test supplies its own time step")
)]
pub fn build_application() -> LogicResult<(Application<BodyAction>, WorldFactoryId)> {
    build_application_with_time(TimeConfig::default())
}

pub fn build_application_with_time(
    time: TimeConfig,
) -> LogicResult<(Application<BodyAction>, WorldFactoryId)> {
    let mut config = AppConfig::default();
    config.set_time(time);
    config.set_render_limits(paper::limits());
    let mut app = Application::new(config)?;
    app.approve_component::<Body>()?;
    app.bind_wasd_and_arrows(AXIS)?;
    for (key, action) in [
        (PhysicalKeyCode::KeyR, BodyAction::Rest),
        (PhysicalKeyCode::Space, BodyAction::Orbit),
        (PhysicalKeyCode::KeyP, BodyAction::Pause),
        (PhysicalKeyCode::Escape, BodyAction::Exit),
    ] {
        app.bind_key(key, action)?;
    }

    // Each tick uses the new velocity to update position (semi-implicit Euler).
    app.add_fallible_fixed_system(sample_acceleration);
    app.add_linear_acceleration2d_system();
    app.add_linear_velocity2d_system();
    app.add_fallible_fixed_system(record_motion);
    app.add_fallible_frame_system(controls);

    let camera = ActiveCamera2d::new(Camera2d::new(paper::CENTER, paper::ZOOM)?);
    let paper = paper::prepare(&mut app)?;
    let background = WorldBackground::new(Color::rgb8(249, 248, 241))?;
    let body = CircleVisual::new(0.5, Color::rgb8(22, 45, 60))?;
    let arrow = LineVisual::new(Vec2::ZERO, 3.5, paper::acceleration_ink())?;
    let initial = app.register_world("motion-vectors", move |world| {
        world.insert_resource(background)?;
        world.insert_resource(Mode::Ready)?;
        world.insert_resource(trace::Trace::default())?;
        world.spawn(camera)?;
        world.spawn(paper)?;
        world.spawn((Body, LinearAcceleration2d::default(), body, arrow))?;
        Ok(())
    })?;
    Ok((app, initial))
}
