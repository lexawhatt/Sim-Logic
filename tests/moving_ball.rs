//! Replay the first lesson with an exact clock and no desktop features.

#[path = "../examples/moving_ball/game.rs"]
mod game;

use game::{Ball, Control, STEP};
use sim_logic::prelude::*;

fn step(
    runner: &mut HeadlessRunner<Control>,
    input: &[InputEvent],
) -> LogicResult<LogicFrameReport> {
    let viewport = LogicalViewport::new(960.0, 540.0)?;
    let request = FrameRequest::new(STEP, input, viewport);
    let (outcome, frame) = runner.advance_frame_with_snapshot(request);
    let report = match outcome {
        FrameOutcome::Advanced(report) => report,
        FrameOutcome::Rejected(error) => return Err(error.into()),
    };
    assert!(report.failure().is_none(), "{:?}", report.failure());
    if !report.exit_requested() {
        assert_eq!(
            frame
                .ok_or("missing sprite snapshot")?
                .resolved_world_sprites()
                .len(),
            2
        );
        assert_eq!(
            report.extracted_generation(),
            Some(runner.world_generation())
        );
    }
    Ok(report)
}

fn position(runner: &HeadlessRunner<Control>) -> LogicResult<Vec2> {
    let (ball, _) = runner.components::<Ball>().next().ok_or("missing ball")?;
    Ok(runner.component::<Transform2d>(ball)?.translation())
}

#[test]
fn move_pause_change_world_and_move_again() -> LogicResult {
    use PhysicalKeyCode::{ArrowUp, Enter, Escape, KeyD, Space};
    let (app, blue) = game::build()?;
    let mut runner = app.build_headless(blue)?;
    let first = runner.world_generation();
    let down = |key| InputEvent::key(key, ButtonState::Pressed);
    let up = |key| InputEvent::key(key, ButtonState::Released);

    assert_eq!(position(&runner)?, Vec2::ZERO);
    let moved = step(&mut runner, &[down(KeyD)])?;
    assert_eq!(moved.fixed_ticks_attempted(), 1);
    assert!((position(&runner)?.x() - 0.08).abs() < 0.000_001);

    let _ = step(&mut runner, &[up(KeyD), down(Space)])?;
    let paused = step(&mut runner, &[up(Space), down(Enter), down(KeyD)])?;
    assert_eq!(paused.fixed_ticks_attempted(), 0);
    assert!((position(&runner)?.x() - 0.08).abs() < 0.000_001);
    let _ = step(&mut runner, &[up(Enter), up(KeyD), down(Space)])?;
    let resumed = step(&mut runner, &[up(Space)])?;
    assert_eq!(resumed.fixed_ticks_attempted(), 1);
    assert_eq!(runner.world_generation(), first);

    let switched = step(&mut runner, &[down(Enter)])?;
    assert!(matches!(
        switched.transition(),
        FrameTransition::Committed { .. }
    ));
    assert_ne!(runner.world_generation(), first);
    assert_eq!(runner.active_world_name(), "orange");
    assert_eq!(position(&runner)?, Vec2::new(3.0, 0.0));
    let next = step(&mut runner, &[up(Enter), down(ArrowUp)])?;
    assert_eq!(next.fixed_ticks_attempted(), 1);
    assert!((position(&runner)?.y() - 0.08).abs() < 0.000_001);

    let back = step(&mut runner, &[up(ArrowUp), down(Enter)])?;
    assert!(matches!(
        back.transition(),
        FrameTransition::Committed { .. }
    ));
    assert_eq!(runner.active_world_name(), "blue");
    assert_ne!(runner.world_generation(), first);
    assert_eq!(position(&runner)?, Vec2::ZERO);
    let _ = step(&mut runner, &[up(Enter), down(Space)])?;
    assert!(runner.is_paused());
    assert!(step(&mut runner, &[down(Escape)])?.exit_requested());
    Ok(())
}
