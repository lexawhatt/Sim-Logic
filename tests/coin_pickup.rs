//! Exercise the desktop game with exact key events and elapsed time.
use std::time::Duration;

use sim_logic::prelude::*;

#[path = "../examples/coin_pickup/game.rs"]
mod game;

const FIXED_STEP: Duration = Duration::from_millis(100);

fn advance(
    runner: &mut HeadlessRunner<game::PlayerAction>,
    events: &[InputEvent],
) -> LogicResult<LogicFrameReport> {
    let viewport = LogicalViewport::new(960.0, 540.0)?;
    let outcome = runner.advance_frame(FrameRequest::new(FIXED_STEP, events, viewport));
    let FrameOutcome::Advanced(report) = outcome else {
        return Err("bounded pickup frame was rejected".into());
    };
    if let Some(failure) = report.failure() {
        return Err(format!("pickup frame failed: {failure}").into());
    }
    assert_eq!(report.fixed_ticks_attempted(), 1);
    Ok(report)
}

fn player_translation(runner: &HeadlessRunner<game::PlayerAction>) -> LogicResult<Vec2> {
    let (player, _) = runner
        .components::<game::Player>()
        .next()
        .ok_or("the World should contain one player")?;
    Ok(runner.component::<Transform2d>(player)?.translation())
}

#[test]
fn movement_pickup_event_despawn_and_score_form_one_slice() -> LogicResult {
    let time = TimeConfig::new(FIXED_STEP, 1)?;
    let (application, initial_world) = game::build_application_with_time(time)?;
    let mut runner = application.build_headless(initial_world)?;

    let pressed = [InputEvent::key(PhysicalKeyCode::KeyD, ButtonState::Pressed)];
    let first = advance(&mut runner, &pressed)?;
    assert_eq!(first.despawned(), 0);
    assert_eq!(player_translation(&runner)?, Vec2::new(1.0, 0.0));
    assert_eq!(runner.components::<game::Coin>().count(), game::COINS.len());
    let initial_sprites = runner
        .extracted_frame()
        .ok_or("missing initial snapshot")?
        .resolved_world_sprites()
        .len();
    assert_eq!(
        runner.resource::<game::Score>().map(|score| score.points),
        Some(0)
    );

    let second = advance(&mut runner, &[])?;
    assert_eq!(second.despawned(), 1);
    assert_eq!(player_translation(&runner)?, Vec2::new(2.0, 0.0));
    assert_eq!(
        runner.components::<game::Coin>().count(),
        game::COINS.len() - 1
    );
    assert_eq!(
        runner.resource::<game::Score>().map(|score| score.points),
        Some(1)
    );

    let released = [InputEvent::key(
        PhysicalKeyCode::KeyD,
        ButtonState::Released,
    )];
    let third = advance(&mut runner, &released)?;
    assert_eq!(third.despawned(), 0);
    assert_eq!(player_translation(&runner)?, Vec2::new(2.0, 0.0));
    assert_eq!(
        runner.components::<game::Coin>().count(),
        game::COINS.len() - 1
    );
    assert_eq!(
        runner.resource::<game::Score>().map(|score| score.points),
        Some(1),
        "the previous tick's CoinCollected event must not replay"
    );
    let collected_coin = runner
        .resource::<game::Score>()
        .and_then(|score| score.last_coin)
        .ok_or("the score should retain the last collected coin handle")?;
    assert!(matches!(
        runner.component::<game::Coin>(collected_coin),
        Err(QueryEntityError::DoesNotMatch { .. })
    ));
    let sprites = runner
        .extracted_frame()
        .ok_or("missing pickup snapshot")?
        .resolved_world_sprites();
    assert_eq!(sprites.len(), initial_sprites - 1);
    assert!(
        sprites
            .iter()
            .all(|sprite| sprite.source() != collected_coin)
    );
    Ok(())
}

fn panel(runner: &HeadlessRunner<game::PlayerAction>, order: i32) -> LogicResult<ImageRegion> {
    runner
        .extracted_frame()
        .ok_or("missing snapshot")?
        .resolved_world_sprites()
        .iter()
        .find(|sprite| sprite.visual().order() == order)
        .and_then(|sprite| sprite.visual().source_region())
        .ok_or_else(|| "missing panel sprite".into())
}

#[test]
fn collect_all_nine_and_restart_with_one_press() -> LogicResult {
    use ButtonState::{Pressed, Released};
    use PhysicalKeyCode::{ArrowDown, ArrowLeft, ArrowRight, ArrowUp, KeyR};

    let time = TimeConfig::new(FIXED_STEP, 1)?;
    let (app, grove) = game::build_application_with_time(time)?;
    let mut runner = app.build_headless(grove)?;
    let _ = advance(&mut runner, &[])?;
    let empty_counter = panel(&runner, 4)?;
    let hidden_banner = panel(&runner, 5)?;

    // A 100 ms tick moves exactly one unit. Walk first across, then up or down.
    for (index, (x, y)) in game::COINS.into_iter().enumerate() {
        let start = player_translation(&runner)?;
        for (delta, negative, positive) in [
            (x - start.x(), ArrowLeft, ArrowRight),
            (y - start.y(), ArrowDown, ArrowUp),
        ] {
            if delta == 0. {
                continue;
            }
            let key = if delta < 0. { negative } else { positive };
            let _ = advance(&mut runner, &[InputEvent::key(key, Pressed)])?;
            for _ in 1..delta.abs() as usize {
                let _ = advance(&mut runner, &[])?;
            }
            let _ = advance(&mut runner, &[InputEvent::key(key, Released)])?;
        }
        assert_eq!(player_translation(&runner)?, Vec2::new(x, y));
        let score = runner.resource::<game::Score>().ok_or("missing score")?;
        assert_eq!(score.points as usize, index + 1);
        assert_eq!(runner.components::<game::Coin>().count(), 9 - index - 1);
        assert_ne!(panel(&runner, 4)?, empty_counter);
        assert_eq!(panel(&runner, 5)? != hidden_banner, score.complete());
    }

    assert!(
        runner
            .resource::<game::Score>()
            .is_some_and(game::Score::complete)
    );
    let finish = player_translation(&runner)?;
    let _ = advance(&mut runner, &[InputEvent::key(ArrowUp, Pressed)])?;
    assert_eq!(player_translation(&runner)?, finish);
    let restart = advance(
        &mut runner,
        &[
            InputEvent::key(ArrowUp, Released),
            InputEvent::key(KeyR, Pressed),
        ],
    )?;
    assert!(
        matches!(restart.transition(), FrameTransition::Committed { old, new, .. } if old != new)
    );
    let fresh = runner.world_generation();
    let _ = advance(&mut runner, &[])?;
    assert_eq!(
        runner.world_generation(),
        fresh,
        "holding R must not restart twice"
    );
    assert_eq!(player_translation(&runner)?, Vec2::ZERO);
    assert_eq!(runner.components::<game::Coin>().count(), 9);
    assert_eq!(runner.resource::<game::Score>().map(|s| s.points), Some(0));
    assert_eq!(panel(&runner, 4)?, empty_counter);
    assert_eq!(panel(&runner, 5)?, hidden_banner);
    Ok(())
}
