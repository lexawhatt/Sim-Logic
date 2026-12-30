//! Replay the real input flow and check the border rules independently.
#[path = "../examples/borderlines/game.rs"]
mod game;
use game::{
    Action, EAST, STEP,
    campaign::{Campaign, GOAL, PLAYER, Phase, SECOND},
    map::{Atlas, FREE, SEA, SIDES, STARTS, index, neighbors},
};
use sim_logic::prelude::*;

fn frame(runner: &mut HeadlessRunner<Action>, events: &[InputEvent]) -> LogicResult {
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

fn tap(key: PhysicalKeyCode) -> [InputEvent; 2] {
    [
        InputEvent::key(key, ButtonState::Pressed),
        InputEvent::key(key, ButtonState::Released),
    ]
}
fn pointer(x: f32, y: f32) -> LogicResult<InputEvent> {
    Ok(InputEvent::pointer_moved(PointerSample::new(
        LogicalScreenPosition::new(x, y),
        LogicalViewport::new(1280., 720.)?,
    )?))
}

#[test]
fn click_drag_recall_pause_and_restart_use_the_real_application() -> LogicResult {
    let (app, id) = game::build()?;
    let mut runner = app.build_headless(id)?;
    let state = |r: &HeadlessRunner<Action>| r.resource::<Campaign>().unwrap().clone();
    let initial = state(&runner);
    let down = InputEvent::mouse_button(MouseButton::Left, ButtonState::Pressed);
    let up = InputEvent::mouse_button(MouseButton::Left, ButtonState::Released);
    frame(&mut runner, &[pointer(645., 295.)?, down, up])?;
    let wave = state(&runner);
    assert_eq!(wave.phase, Phase::Running);
    assert_eq!(wave.reserve[PLAYER], 624);
    assert_eq!(wave.waves[PLAYER].unwrap().strength, 416);
    assert_eq!(wave.orders, 1);
    frame(&mut runner, &tap(PhysicalKeyCode::Space))?;
    let paused = state(&runner);
    assert!(paused.area[PLAYER] > initial.area[PLAYER]);
    frame(&mut runner, &[pointer(404., 690.)?, down])?;
    assert_eq!(state(&runner).percent, 20);
    frame(&mut runner, &[pointer(611., 690.)?])?;
    assert_eq!(state(&runner).percent, 80);
    frame(
        &mut runner,
        &[
            up,
            InputEvent::mouse_button(MouseButton::Right, ButtonState::Pressed),
        ],
    )?;
    let recalled = state(&runner);
    assert_eq!(recalled.tick, paused.tick);
    assert!(recalled.waves[PLAYER].is_none());
    assert_eq!(
        recalled.reserve[PLAYER],
        1040 - (recalled.area[PLAYER] - initial.area[PLAYER]) as u32
    );
    frame(&mut runner, &tap(PhysicalKeyCode::KeyR))?;
    assert_eq!(state(&runner).owner, initial.owner);
    assert_eq!(state(&runner).percent, 40);
    frame(&mut runner, &tap(PhysicalKeyCode::Enter))?;
    assert_eq!(state(&runner).waves[PLAYER].unwrap().focus, EAST);
    Ok(())
}

#[test]
fn all_twelve_homes_are_land_and_the_eastern_opening_is_free() {
    let coast = Atlas::new();
    let game = Campaign::new(&coast);
    assert_eq!(game.owner[EAST], FREE);
    assert_eq!(game.owner[0], SEA);
    assert_eq!(coast.size, game.owner.iter().filter(|&&s| s != SEA).count());
    for (side, &(x, y)) in STARTS.iter().enumerate() {
        assert_eq!(game.owner[index(x, y)], side);
        assert_eq!(game.area[side], 276);
    }
}

#[test]
fn each_pulse_takes_only_adjacent_land_and_refunds_unused_troops() {
    let coast = Atlas::new();
    let mut game = Campaign::new(&coast);
    let start = game.area[PLAYER];
    assert!(game.send(PLAYER, EAST, 40));
    for _ in 0..SECOND - 1 {
        let old = game.owner.clone();
        game.advance(&coast);
        for (p, &owner) in game.owner.iter().enumerate() {
            if old[p] != owner {
                assert_eq!(old[p], FREE);
                assert_eq!(owner, PLAYER);
                assert!(neighbors(p).iter().any(|&q| old[q] == PLAYER));
            }
        }
    }
    assert!(game.waves[PLAYER].is_none());
    assert_eq!(game.area[PLAYER], start + 416);
    let expected = game.income(PLAYER);
    game.advance(&coast);
    assert_eq!(game.reserve[PLAYER], 624 + expected);
}

#[test]
fn distant_attacks_are_rejected_and_redirects_preserve_the_unspent_wave() {
    let coast = Atlas::new();
    let mut game = Campaign::new(&coast);
    assert!(!game.send(PLAYER, 0, 40));
    assert!(!game.send(PLAYER, index(37, 51), 40));
    assert_eq!(game.phase, Phase::Ready);
    assert!(game.send(PLAYER, EAST, 40));
    game.advance(&coast);
    let paid = game.waves[PLAYER].unwrap().strength;
    assert!(game.send(PLAYER, index(107, 41), 50));
    assert_eq!(game.waves[PLAYER].unwrap().strength, paid + 312);
    assert_eq!(game.reserve[PLAYER], 312);
}

#[test]
fn densely_defended_cells_cost_more_than_open_land() {
    let coast = Atlas::new();
    let mut game = Campaign::new(&coast);
    let frontier = game
        .owner
        .iter()
        .enumerate()
        .find_map(|(p, &owner)| {
            (owner == FREE && neighbors(p).iter().any(|&q| game.owner[q] == PLAYER)).then_some(p)
        })
        .unwrap();
    game.owner[frontier] = 1;
    game.area[1] += 1;
    game.reserve[1] = game.area[1] as u32 * 3;
    let balance = game.reserve[1];
    assert!(game.send(PLAYER, frontier, 40));
    game.advance(&coast);
    assert_eq!(game.owner[frontier], PLAYER);
    assert_eq!(game.reserve[1], balance - 4);
    game.advance(&coast);
    assert!(game.waves[PLAYER].is_none());
    assert_eq!(game.reserve[PLAYER], 1035);
}

#[test]
fn all_rivals_expand_and_the_cell_totals_stay_consistent() {
    let coast = Atlas::new();
    let mut game = Campaign::new(&coast);
    let start = game.area;
    game.phase = Phase::Running;
    for _ in 0..SECOND * 6 {
        game.advance(&coast);
    }
    assert_eq!(game.eliminated, 0);
    for (side, &area) in start.iter().enumerate().skip(1) {
        assert!(game.area[side] > area);
        assert_eq!(
            game.area[side],
            game.owner.iter().filter(|&&s| s == side).count()
        );
    }
    assert_eq!(SIDES, 12);
}

#[test]
fn a_majority_ends_the_game_for_either_side_and_freezes_the_clock() {
    let coast = Atlas::new();
    for winner in [PLAYER, 1] {
        let mut game = Campaign::new(&coast);
        let goal = (coast.size * GOAL).div_ceil(100);
        for p in 0..game.owner.len() {
            if game.area[winner] >= goal {
                break;
            }
            if game.owner[p] == FREE {
                game.owner[p] = winner;
                game.area[winner] += 1;
            }
        }
        game.phase = Phase::Running;
        game.advance(&coast);
        assert_eq!(
            game.phase,
            if winner == PLAYER {
                Phase::Victory
            } else {
                Phase::Defeat
            }
        );
        game.advance(&coast);
        assert_eq!(game.tick, 1);
    }
}

#[test]
fn a_legal_opening_can_win_without_changing_the_map_or_the_ledger() {
    // One click per second at most. Grow into open land, then compare the
    // visible balances of neighbors before attacking a weakened front.
    let coast = Atlas::new();
    let mut game = Campaign::new(&coast);
    assert!(game.send(PLAYER, EAST, 80));
    for _ in 0..150 {
        for _ in 0..SECOND {
            game.advance(&coast);
        }
        if game.finished() {
            break;
        }
        let mut choice = None;
        for (p, &owner) in game.owner.iter().enumerate() {
            if owner != PLAYER {
                continue;
            }
            for q in neighbors(p) {
                let foe = game.owner[q];
                if foe == SEA || foe == PLAYER {
                    continue;
                }
                let cost = if foe == FREE {
                    0
                } else {
                    game.reserve[foe] + 1
                };
                choice = Some(choice.map_or((cost, q), |old| std::cmp::min(old, (cost, q))));
            }
        }
        if let Some((cost, focus)) = choice {
            game.send(PLAYER, focus, if cost == 0 { 80 } else { 40 });
        }
    }
    assert_eq!(
        game.phase,
        Phase::Victory,
        "area {:?}, time {}",
        game.area,
        game.tick
    );
}
