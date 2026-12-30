//! Replay both versions of the Sun Court lesson with simulated input.
#[path = "../examples/rectangle_room/game.rs"]
mod game;

use sim_logic::prelude::*;
use std::time::Duration;

type Runner = HeadlessRunner<game::PlayerAction>;

fn advance(runner: &mut Runner, elapsed: Duration, events: &[InputEvent]) -> LogicResult {
    let view = LogicalViewport::new(960.0, 540.0)?;
    let report = match runner.advance_frame(FrameRequest::new(elapsed, events, view)) {
        FrameOutcome::Advanced(report) => report,
        FrameOutcome::Rejected(reason) => return Err(reason.into()),
    };
    assert!(report.failure().is_none(), "{:?}", report.failure());
    assert!(!report.exit_requested());
    assert!(matches!(report.transition(), FrameTransition::None));
    assert_eq!(
        report.extracted_generation(),
        Some(runner.world_generation())
    );
    Ok(())
}

fn player(runner: &Runner) -> LogicResult<Transform2d> {
    let (id, _) = runner
        .components::<game::Player>()
        .next()
        .ok_or("missing traveler")?;
    Ok(*runner.component::<Transform2d>(id)?)
}

#[test]
fn practice_rejects_the_whole_diagonal_and_accepts_the_next_clear_step() -> LogicResult {
    use PhysicalKeyCode::{KeyD, KeyW};
    let tick = Duration::from_millis(100);
    let (app, practice) = game::build_application_with_time(TimeConfig::new(tick, 1)?)?;
    let mut runner = app.build_headless(practice)?;

    advance(
        &mut runner,
        tick,
        &[InputEvent::key(KeyD, ButtonState::Pressed)],
    )?;
    for _ in 1..8 {
        advance(&mut runner, tick, &[])?;
    }
    let horizontal = player(&runner)?.translation();
    assert!((horizontal.x() - 6.4).abs() < 0.000_01);
    advance(
        &mut runner,
        tick,
        &[InputEvent::key(KeyW, ButtonState::Pressed)],
    )?;
    let diagonal = player(&runner)?.translation();
    assert!(((diagonal - horizontal).length() - 0.8).abs() < 0.000_01);
    assert!(diagonal.y() > 0.0);

    // The second diagonal would put the circle through the right wall.
    advance(&mut runner, tick, &[])?;
    assert_eq!(player(&runner)?.translation(), diagonal);
    assert_eq!(player(&runner)?.previous_translation(), diagonal);
    advance(
        &mut runner,
        tick,
        &[InputEvent::key(KeyD, ButtonState::Released)],
    )?;
    assert_eq!(player(&runner)?.translation().x(), diagonal.x());
    assert!(player(&runner)?.translation().y() > diagonal.y());
    Ok(())
}

#[test]
fn courtyard_blocks_the_shortcut_then_allows_a_win_and_a_clean_restart() -> LogicResult {
    use PhysicalKeyCode::{ArrowDown, ArrowRight, ArrowUp, KeyR};
    let (app, court) = game::build_application()?;
    let mut runner = app.build_headless(court)?;
    let start = player(&runner)?.translation();
    let press = |key| InputEvent::key(key, ButtonState::Pressed);
    let release = |key| InputEvent::key(key, ButtonState::Released);
    let tick = TimeConfig::default().fixed_step();

    // At eight units per second, six default ticks cover about 0.8 units.
    advance(&mut runner, tick * 6, &[press(ArrowRight)])?;
    advance(&mut runner, tick * 6, &[])?;
    let blocked = player(&runner)?.translation();
    assert!(blocked.x() > start.x());
    assert!(blocked.x() < -6.6);
    advance(&mut runner, tick, &[])?;
    assert_eq!(player(&runner)?.translation(), blocked);
    advance(&mut runner, tick, &[release(ArrowRight), press(KeyR)])?;
    assert_eq!(player(&runner)?.translation(), start);
    advance(&mut runner, tick, &[release(KeyR)])?;

    // Cross the upper, lower and upper rosettes in turn.
    for (key, frames) in [
        (ArrowUp, 9),
        (ArrowRight, 6),
        (ArrowDown, 11),
        (ArrowRight, 8),
        (ArrowUp, 11),
        (ArrowRight, 6),
        (ArrowDown, 9),
    ] {
        assert!(!runner.resource::<game::Round>().ok_or("missing round")?.won);
        advance(&mut runner, tick * 6, &[press(key)])?;
        for _ in 1..frames {
            advance(&mut runner, tick * 6, &[])?;
        }
        advance(&mut runner, tick, &[release(key)])?;
    }

    assert!(runner.resource::<game::Round>().ok_or("missing round")?.won);
    let finish = player(&runner)?.translation();
    assert!((finish - Vec2::new(8.0, -3.2)).length() <= 0.65);
    assert!(
        !runner
            .extracted_frame()
            .ok_or("missing frame")?
            .resolved_lines()
            .is_empty()
    );
    advance(&mut runner, tick * 6, &[press(ArrowUp)])?;
    assert_eq!(player(&runner)?.translation(), finish);

    // R is a fixed action. Its press waits for a tick, then snaps both endpoints.
    advance(
        &mut runner,
        Duration::ZERO,
        &[release(ArrowUp), press(KeyR)],
    )?;
    assert_eq!(player(&runner)?.translation(), finish);
    advance(&mut runner, tick, &[release(KeyR)])?;
    assert!(!runner.resource::<game::Round>().ok_or("missing round")?.won);
    assert_eq!(player(&runner)?.translation(), start);
    assert_eq!(player(&runner)?.previous_translation(), start);
    assert!(
        runner
            .extracted_frame()
            .ok_or("missing frame")?
            .resolved_lines()
            .is_empty()
    );
    advance(&mut runner, tick, &[press(ArrowUp)])?;
    assert!(player(&runner)?.translation().y() > start.y());
    Ok(())
}
