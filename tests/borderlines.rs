//! Replay the map through public inputs, then isolate the strategic rules.
#[path = "../examples/borderlines/game.rs"]
mod game;

use game::{
    Action, STEP, TOP,
    campaign::{CAPITALS, Campaign, DAY, FREE, PLAYER, Phase, TRAVEL},
    map::{Atlas, COUNT, TOWNS},
};
use sim_logic::prelude::*;
use std::sync::OnceLock;

fn map() -> &'static Atlas {
    static ATLAS: OnceLock<Atlas> = OnceLock::new();
    ATLAS.get_or_init(Atlas::new)
}

fn tick(runner: &mut HeadlessRunner<Action>, events: &[InputEvent]) -> LogicResult {
    let viewport = LogicalViewport::new(1280., 720.)?;
    let (outcome, snapshot) =
        runner.advance_frame_with_snapshot(FrameRequest::new(STEP, events, viewport));
    let FrameOutcome::Advanced(report) = outcome else {
        return Err("frame rejected".into());
    };
    assert!(report.failure().is_none(), "{:?}", report.failure());
    let _ = snapshot.ok_or("missing snapshot")?;
    Ok(())
}

#[test]
fn every_named_province_has_a_land_route_and_picks_its_own_counter() {
    let map = map();
    let mut reached = [false; COUNT];
    let mut stack = vec![0];
    while let Some(i) = stack.pop() {
        if reached[i] {
            continue;
        }
        reached[i] = true;
        for j in 0..COUNT {
            assert_eq!(map.borders[i][j], map.borders[j][i]);
            if map.borders[i][j] {
                stack.push(j);
            }
        }
    }
    for (i, &(name, x, y)) in TOWNS.iter().enumerate() {
        assert!(reached[i], "{name} is isolated");
        for offset in [-17, 0, 17] {
            assert_eq!(
                map.province_at((x + offset) as usize, y as usize),
                Some(i),
                "{name}"
            );
        }
    }
    assert_eq!(map.province_at(0, 0), None);
    let game = Campaign::new(map);
    for i in 0..4 {
        assert_eq!(game.linked_count(i), 4);
    }
}

#[test]
fn mouse_orders_pause_speed_and_reset_share_the_actual_game() -> LogicResult {
    let (app, id) = game::build()?;
    let mut runner = app.build_headless(id)?;
    let click = |x, y, button| -> LogicResult<[InputEvent; 3]> {
        let point = PointerSample::new(
            LogicalScreenPosition::new(x, y),
            LogicalViewport::new(1280., 720.)?,
        )?;
        Ok([
            InputEvent::pointer_moved(point),
            InputEvent::mouse_button(button, ButtonState::Pressed),
            InputEvent::mouse_button(button, ButtonState::Released),
        ])
    };
    let tap = |key| {
        [
            InputEvent::key(key, ButtonState::Pressed),
            InputEvent::key(key, ButtonState::Released),
        ]
    };
    let state = |r: &HeadlessRunner<Action>| r.resource::<Campaign>().unwrap().clone();
    let home = state(&runner);
    assert_eq!(home.phase, Phase::Ready);
    assert_eq!(home.income(PLAYER), 7);
    let (_, x, y) = TOWNS[8];
    tick(
        &mut runner,
        &click(x as f32, TOP + y as f32, MouseButton::Left)?,
    )?;
    assert_eq!(state(&runner).tiles[7].troops, 10);
    assert_eq!(state(&runner).army_size(PLAYER), 82);
    tick(&mut runner, &tap(PhysicalKeyCode::Space))?;
    let stopped = state(&runner).tick;
    tick(&mut runner, &tap(PhysicalKeyCode::Digit3))?;
    assert_eq!(state(&runner).tick, stopped);
    tick(&mut runner, &click(866., 34., MouseButton::Left)?)?;
    for _ in 0..10 {
        tick(&mut runner, &[])?;
    }
    let captured = state(&runner);
    assert_eq!(captured.tick, stopped + 40);
    assert_eq!(captured.tiles[8].owner, PLAYER);
    assert_eq!(captured.selected, 8);
    assert_eq!(captured.income(PLAYER), 11);
    tick(&mut runner, &click(1080., 298., MouseButton::Left)?)?;
    assert_eq!(state(&runner).steel[PLAYER], 14);
    tick(&mut runner, &click(224., TOP + 188., MouseButton::Right)?)?;
    assert!(state(&runner).routes[8].is_some());
    tick(&mut runner, &tap(PhysicalKeyCode::KeyR))?;
    let reset = state(&runner);
    assert_eq!(reset.phase, Phase::Ready);
    assert_eq!(reset.tick, 0);
    assert_eq!(reset.tiles[8].owner, FREE);
    assert!(reset.routes.iter().all(Option::is_none));
    Ok(())
}

#[test]
fn broken_supply_stops_industry_and_prevents_remote_attacks() {
    let map = map();
    let mut game = Campaign::new(map);
    assert!(game.march(map, 7, 27, 100).is_err());
    assert_eq!(game.tiles[7].troops, 34);
    game.buy(PLAYER, 6, true).unwrap();
    assert_eq!(game.income(PLAYER), 10);
    game.tiles[27].owner = PLAYER;
    game.reconnect(map);
    assert!(!game.tiles[27].linked);
    assert!(game.buy(PLAYER, 27, false).is_err());
    assert!(game.march(map, 27, 28, 100).is_err());
    let before = game.tiles[27].troops;
    game.phase = Phase::Running;
    game.tick = DAY - 1;
    game.advance(map);
    assert_eq!(game.tiles[27].troops, before - 1);
    assert_eq!(game.steel[PLAYER], 16);
}

#[test]
fn arrivals_face_the_current_garrison_and_a_tie_keeps_the_defender() {
    let map = map();
    let mut game = Campaign::new(map);
    game.march(map, 7, 8, 75).unwrap();
    game.tiles[8].troops = 24;
    game.tick = TRAVEL - 1;
    game.advance(map);
    assert_eq!(game.tiles[8].owner, FREE);
    assert_eq!(game.tiles[8].troops, 1);
    assert!(game.routes[7].is_none());
}

#[test]
fn capital_losses_end_the_campaign_and_freeze_the_clock() {
    let map = map();
    for loser in [PLAYER, 1] {
        let mut game = Campaign::new(map);
        let winner = 1 - loser;
        for &capital in &CAPITALS[2..] {
            game.tiles[capital].owner = FREE;
        }
        let target = CAPITALS[loser];
        let from = map.borders[target].iter().position(|&edge| edge).unwrap();
        game.tiles[from].owner = winner;
        game.tiles[from].linked = true;
        game.tiles[from].troops = 42;
        game.march(map, from, target, 100).unwrap();
        game.tick = TRAVEL - 1;
        game.advance(map);
        assert_eq!(
            game.phase,
            if loser == PLAYER {
                Phase::Defeat
            } else {
                Phase::Victory
            }
        );
        game.advance(map);
        assert_eq!(game.tick, TRAVEL);
    }
}

#[test]
fn all_three_rivals_issue_orders_after_the_grace_period() {
    let map = map();
    let mut game = Campaign::new(map);
    game.phase = Phase::Running;
    for _ in 0..DAY * 2 {
        game.advance(map);
    }
    assert!(game.routes.iter().all(Option::is_none));
    for _ in 0..52 {
        game.advance(map);
    }
    for side in 1..4 {
        assert!(
            game.routes.iter().flatten().any(|army| army.owner == side),
            "idle rival {side}"
        );
    }
}

#[test]
fn linked_victory_is_reachable_from_the_playable_opening() {
    // A high-risk rush. Send every spare soldier and spend only earned steel.
    // No direct edits to ownership, clock, rivals, treasury or supply.
    let map = map();
    let mut game = Campaign::new(map);
    let waves: &[&[(usize, usize, usize)]] = &[
        &[(0, 1, 0), (6, 14, 0), (7, 8, 0), (15, 16, 0)],
        &[(1, 2, 1), (8, 17, 0), (16, 24, 0), (14, 22, 1)],
        &[(17, 25, 0)],
        &[(17, 9, 1), (2, 3, 1)],
        &[(3, 10, 0)],
        &[], // Wait for the second payday.
        &[(25, 26, 1), (9, 18, 2)],
    ];
    for wave in waves {
        for &(from, to, purchases) in *wave {
            assert_eq!(game.tiles[from].owner, PLAYER);
            assert!(game.tiles[from].linked);
            for _ in 0..purchases {
                game.buy(PLAYER, from, false).unwrap();
            }
            game.march(map, from, to, 100).unwrap();
        }
        for _ in 0..TRAVEL {
            game.advance(map);
        }
    }
    assert_eq!(game.linked_count(PLAYER), 18);
    assert_eq!(game.phase, Phase::Victory);
}
