//! Same Systems and keys as the desktop lesson. No window or GPU required.
#[path = "../examples/acceleration_vectors/game.rs"]
mod game;

use game::{
    BodyAction, Mode,
    trace::{SAMPLES, Trace},
};
use sim_logic::prelude::*;

fn tick(
    runner: &mut HeadlessRunner<BodyAction>,
    keys: &[(PhysicalKeyCode, ButtonState)],
) -> LogicResult {
    let events: Vec<_> = keys
        .iter()
        .map(|&(key, state)| InputEvent::key(key, state))
        .collect();
    let request = FrameRequest::new(
        TimeConfig::default().fixed_step(),
        &events,
        LogicalViewport::new(960., 540.)?,
    );
    let FrameOutcome::Advanced(report) = runner.advance_frame(request) else {
        return Err("example rejected a frame".into());
    };
    assert!(report.failure().is_none(), "{:?}", report.failure());
    Ok(())
}

fn reading(runner: &HeadlessRunner<BodyAction>) -> LogicResult<game::trace::Sample> {
    let trace = runner.resource::<Trace>().ok_or("trace missing")?;
    Ok(*trace.0.back().ok_or("empty trace")?)
}

#[test]
fn orbit_replays_its_first_step_and_pause_holds_the_readout() -> LogicResult {
    use ButtonState::{Pressed, Released};
    use PhysicalKeyCode::{KeyP, Space};
    let (app, initial) = game::build_application()?;
    let mut runner = app.build_headless(initial)?;
    tick(&mut runner, &[])?;
    let first = reading(&runner)?;
    assert_eq!(first.acceleration, Vec2::new(-8.0, -2.3));
    let history = runner.resource::<Trace>().ok_or("trace missing")?;
    assert_eq!(history.0.len(), SAMPLES);
    let previous = history.0[SAMPLES - 2];
    assert_eq!(first.acceleration, -previous.position);
    assert_eq!(
        runner
            .extracted_frame()
            .ok_or("no frame")?
            .resolved_world_sprites()
            .len(),
        1
    );

    tick(&mut runner, &[(KeyP, Pressed)])?;
    assert!(runner.is_paused());
    let frozen = reading(&runner)?;
    assert_ne!(frozen.position, first.position);
    tick(&mut runner, &[(KeyP, Released)])?;
    assert_eq!(reading(&runner)?.position, frozen.position);
    tick(&mut runner, &[(KeyP, Pressed)])?;
    assert!(!runner.is_paused());
    tick(&mut runner, &[(KeyP, Released), (Space, Pressed)])?;
    let reset = reading(&runner)?;
    assert_eq!(reset.position, first.position);
    assert_eq!(reset.velocity, first.velocity);
    Ok(())
}

#[test]
fn diagonal_thrust_coasting_wrap_and_rest_use_the_same_world() -> LogicResult {
    use ButtonState::{Pressed, Released};
    use PhysicalKeyCode::{KeyD, KeyR, KeyW};
    let (app, initial) = game::build_application()?;
    let mut runner = app.build_headless(initial)?;
    tick(&mut runner, &[])?;
    tick(&mut runner, &[(KeyW, Pressed), (KeyD, Pressed)])?;
    assert!(matches!(runner.resource::<Mode>(), Some(Mode::Manual)));
    let launch = reading(&runner)?;
    assert!((launch.acceleration.length() - 5.).abs() < 1e-5);
    assert_eq!(launch.acceleration.x(), launch.acceleration.y());
    let dt = TimeConfig::default().fixed_step().as_secs_f32();
    assert_eq!(launch.velocity, launch.acceleration * dt);
    assert_eq!(launch.position, launch.velocity * dt);

    for _ in 0..60 {
        tick(&mut runner, &[])?;
    }
    let thrust = reading(&runner)?;
    tick(&mut runner, &[(KeyW, Released), (KeyD, Released)])?;
    let coasting = reading(&runner)?;
    assert_eq!(coasting.acceleration, Vec2::ZERO);
    assert_eq!(coasting.velocity, thrust.velocity);
    assert!(coasting.position.y() > thrust.position.y());
    assert!(
        runner
            .extracted_frame()
            .ok_or("no frame")?
            .resolved_lines()
            .is_empty()
    );
    for _ in 0..40 {
        tick(&mut runner, &[])?;
    }
    let wrapped = reading(&runner)?;
    assert!(wrapped.position.y() < 0.);
    assert_eq!(wrapped.velocity, thrust.velocity);

    tick(&mut runner, &[(KeyR, Pressed)])?;
    let rest = reading(&runner)?;
    assert_eq!(rest.position, Vec2::ZERO);
    assert_eq!(rest.velocity, Vec2::ZERO);
    assert_eq!(
        runner.resource::<Trace>().ok_or("trace missing")?.0.len(),
        1
    );
    Ok(())
}
