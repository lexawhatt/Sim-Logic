//! The combat model needs no graphics. With headless-text, also drive the
//! real application, including the camera, model pools and HUD extraction.
#[cfg(feature = "headless-text")]
#[path = "../examples/rift_surge/app.rs"]
mod app;
#[cfg_attr(
    not(feature = "headless-text"),
    allow(
        dead_code,
        reason = "render-only properties are read by the optional presentation modules"
    )
)]
#[path = "../examples/rift_surge/combat.rs"]
mod combat;

use combat::*;
use sim_logic::prelude::*;

const DT: f32 = 1. / 120.;

#[test]
fn a_stationary_player_has_time_to_read_the_controls_then_can_lose() {
    let mut game = Match::default();
    for _ in 0..1800 {
        game.step(Intent::default(), DT);
    }
    assert_eq!(game.hp, 100);
    assert_eq!(game.phase, Phase::Ready);
    assert!(game.orbs.is_empty());
    game.step(
        Intent {
            fire: true,
            ..Default::default()
        },
        DT,
    );
    assert_eq!(game.magazine, MAGAZINE - 1);
    assert!(game.hit > 0.);
    for _ in 0..4800 {
        game.step(Intent::default(), DT);
    }
    assert_eq!(game.hp, 0);
    assert_eq!(game.phase, Phase::Down);
    let p = game.p;
    game.step(
        Intent {
            jump: true,
            ..Default::default()
        },
        DT,
    );
    assert_eq!(game.p, p);
}

#[test]
fn columns_stop_both_shots_and_movement_and_cells_have_a_cooldown() {
    let mut game = Match::default();
    game.p = Vec2::new(PYLONS[3].x(), 8.);
    game.yaw = 0.;
    game.drones.truncate(1);
    game.drones[0].p = Vec2::new(PYLONS[3].x(), 0.);
    assert!(!clear(
        game.p,
        game.eye(),
        game.drones[0].p,
        game.drones[0].y
    ));
    assert!(game.target().is_none());
    for _ in 0..52 {
        game.step(
            Intent {
                fire: true,
                movement: Vec2::Y,
                ..Default::default()
            },
            DT,
        );
    }
    assert_eq!(game.drones[0].hp, game.drones[0].kind.health());
    assert!(game.p.y() > PYLONS[3].y() + HALF);
    assert!(game.p.y() < 8.);
    game.p = CELLS[0];
    game.height = GALLERY;
    game.velocity = Vec2::ZERO;
    game.hp = 50;
    game.step(Intent::default(), DT);
    assert_eq!(game.hp, 80);
    assert_eq!(game.energy, 100.);
    game.step(Intent::default(), DT);
    assert_eq!(game.hp, 80);
    assert!(game.cells[0] > 12.);
}

fn jump_left(game: &mut Match) {
    for i in 0..68 {
        game.step(
            Intent {
                movement: -Vec2::X,
                jump: i == 0,
                ..Default::default()
            },
            DT,
        );
    }
    assert!(game.height > 1.);
}

#[test]
fn air_strafing_adds_lateral_speed_without_losing_forward_momentum() {
    let mut game = Match::default();
    game.yaw = 0.;
    for _ in 0..24 {
        game.step(
            Intent {
                movement: Vec2::Y,
                ..Default::default()
            },
            DT,
        );
    }
    let forward = game.velocity.y();
    for _ in 0..27 {
        game.step(
            Intent {
                jump: true,
                movement: Vec2::X,
                ..Default::default()
            },
            DT,
        );
    }
    assert!(game.height > 1.);
    assert!(game.velocity.x() > 4.);
    assert_eq!(game.velocity.y(), forward);
    assert!(game.velocity.length() > 9.5);
    game.orbs.push(Orb {
        p: game.p,
        y: EYE,
        velocity: Vec2::ZERO,
        vertical: 0.,
    });
    game.step(Intent::default(), DT);
    assert_eq!(game.hp, 100);
    assert_eq!(game.orbs.len(), 1, "the orb passed below the player");
}

#[test]
fn a_gallery_edge_blocks_low_shots_but_can_be_cleared_by_jumping() {
    let side_lane = Vec2::new(8., 0.);
    let pickup = Vec2::new(12., 0.);
    assert!(!clear(side_lane, EYE, pickup, GALLERY + EYE));
    assert!(clear(side_lane, EYE + 2., pickup, GALLERY + EYE));
}

#[test]
fn both_jump_pads_reach_their_gallery_and_walking_off_returns_to_the_deck() {
    for pad in PADS {
        let mut game = Match::default();
        game.p = pad;
        game.phase = Phase::Live;
        game.yaw = 0.;
        let mut peak = 0_f32;
        for _ in 0..152 {
            game.step(Intent::default(), DT);
            peak = peak.max(game.height);
        }
        assert!(peak > 5., "jump pad peak was {peak}");
        assert_eq!(floor(game.p), GALLERY);
        assert_eq!(game.height, GALLERY);
        for _ in 0..102 {
            game.step(
                Intent {
                    movement: Vec2::X * (-pad.x().signum()),
                    ..Default::default()
                },
                DT,
            );
        }
        assert_eq!(game.height, 0.);
    }
}

#[test]
fn rockets_take_time_to_arrive_and_nearby_targets_take_splash_damage() {
    let mut game = Match::default();
    game.drones.truncate(2);
    game.drones[1].p = Vec2::new(1.6, 0.);
    game.step(
        Intent {
            rocket: true,
            ..Default::default()
        },
        DT,
    );
    assert_eq!(game.energy, 100. - ROCKET_COST);
    assert_eq!(game.rockets.len(), 1);
    assert_eq!(game.score, 0);
    for _ in 0..38 {
        game.step(
            Intent {
                rocket: true,
                ..Default::default()
            },
            DT,
        );
    }
    assert!(game.rockets.is_empty());
    assert!(game.rocket_cooldown > 0.);
    assert!(game.blast > 0.);
    assert_eq!(game.score, 300);
}

#[test]
fn a_rocket_against_a_gallery_face_pushes_back_the_shooter() {
    let mut game = Match::default();
    game.p = Vec2::new(6., 2.);
    game.yaw = std::f32::consts::FRAC_PI_2;
    game.step(
        Intent {
            rocket: true,
            ..Default::default()
        },
        DT,
    );
    for _ in 0..13 {
        game.step(Intent::default(), DT);
    }
    assert!(game.rockets.is_empty());
    assert!(game.velocity.x() < 0.);
    assert_eq!(game.hp, 92);
}

#[test]
fn a_floor_rocket_can_lift_the_player_higher_than_a_jump_at_a_health_cost() {
    let mut game = Match::default();
    game.pitch = -1.49;
    game.step(
        Intent {
            rocket: true,
            ..Default::default()
        },
        DT,
    );
    for _ in 0..61 {
        game.step(Intent::default(), DT);
    }
    assert!(game.height > GALLERY);
    assert_eq!(game.hp, 92);
    assert!(game.velocity.dot(game.forward()) < 0.);
}

#[test]
fn crossing_the_fire_refills_the_cannon_and_charged_kills_heal() {
    let mut game = Match::default();
    game.hp = 52;
    game.magazine = 2;
    game.reload = 0.7;
    jump_left(&mut game);
    assert!(game.p.x() < TRENCHES[0] - BANK);
    assert!((2.3..=CHARGE).contains(&game.charge));
    assert_eq!(game.magazine, MAGAZINE);
    assert_eq!(game.reload, 0.);
    assert_eq!(game.hp, 52);

    // A two-hit target across the clear bank falls to one charged shot.
    game.drones.truncate(1);
    game.drones[0].p = game.p + Vec2::X * 3.;
    game.drones[0].hp = 2;
    game.yaw = std::f32::consts::FRAC_PI_2;
    game.pitch = -game.height.atan2(3.);
    game.step(
        Intent {
            fire: true,
            ..Default::default()
        },
        DT,
    );
    assert!(game.drones.is_empty());
    assert_eq!(game.hp, 64);
    assert_eq!(game.magazine, MAGAZINE - 1);
    let remaining = game.charge;
    game.paused = true;
    for _ in 0..320 {
        game.step(Intent::default(), DT);
    }
    assert_eq!(game.charge, remaining);
    game.paused = false;
    for _ in 0..320 {
        game.step(Intent::default(), DT);
    }
    assert_eq!(game.charge, 0.);
}

#[test]
fn walking_burns_and_neither_a_partial_crossing_nor_a_detour_can_charge() {
    let mut walker = Match::default();
    for _ in 0..28 {
        walker.step(
            Intent {
                movement: -Vec2::X,
                ..Default::default()
            },
            DT,
        );
    }
    assert_eq!(walker.hp, 85);
    assert_eq!(walker.charge, 0.);
    jump_left(&mut walker);
    assert_eq!(walker.charge, 0., "jump began inside the trench");

    let mut detour = Match::default();
    detour.p = Vec2::new(-1.92, END + 2.);
    jump_left(&mut detour);
    assert!(detour.p.x() < TRENCHES[0] - BANK);
    assert_eq!(detour.hp, 100);
    assert_eq!(detour.charge, 0.);

    // The jump enters through the short end, crossing just the far bank.
    let mut diagonal = Match::default();
    diagonal.p = Vec2::new(-1.92, END + 0.45);
    jump_left(&mut diagonal);
    assert!(diagonal.p.y() < END);
    assert_eq!(diagonal.charge, 0.);
}

#[test]
fn sustained_fire_can_clear_every_wave_including_the_wardens() {
    let mut game = Match::default();
    let mut reload = false;
    for _ in 0..7200 {
        let target = game
            .drones
            .iter()
            .filter(|d| clear(game.p, game.eye(), d.p, d.y))
            .min_by(|a, b| (a.p - game.p).length().total_cmp(&(b.p - game.p).length()));
        let mut input = Intent::default();
        if let Some(drone) = target {
            let delta = drone.p - game.p;
            input.look = Vec2::new(
                delta.x().atan2(-delta.y()) - game.yaw,
                (drone.y - game.eye()).atan2(delta.length()) - game.pitch,
            );
            input.fire = true;
        } else if !game.drones.is_empty() {
            input.look = Vec2::new(-game.yaw, -game.pitch);
            input.movement = Vec2::Y;
        }
        game.step(input, DT);
        assert!(game.orbs.len() <= MAX_ORBS);
        assert!(game.bursts.len() <= MAX_BURSTS);
        assert!(game.drones.len() <= MAX_DRONES);
        reload |= game.reload > 0.;
        if game.phase == Phase::Cleared {
            break;
        }
    }
    assert!(reload);
    assert_eq!(game.phase, Phase::Cleared);
    assert_eq!(game.wave, WAVES);
    assert_eq!(game.score, 3600);
}

#[cfg(feature = "headless-text")]
#[test]
fn real_systems_fire_pause_and_restart_with_a_published_three_d_frame() -> LogicResult {
    use ButtonState::{Pressed, Released};
    use PhysicalKeyCode::{Enter, KeyA, KeyF, KeyP, Space};
    let (app, world) = app::build()?;
    let mut runner = app.build_headless(world)?;
    let frame = |runner: &mut HeadlessRunner<app::Control>, events: &[InputEvent]| -> LogicResult {
        let request = FrameRequest::new(
            std::time::Duration::from_millis(100),
            events,
            LogicalViewport::new(960., 540.)?,
        );
        let FrameOutcome::Advanced(report) = runner.advance_frame(request) else {
            return Err("frame rejected".into());
        };
        assert!(report.failure().is_none(), "{:?}", report.failure());
        let snapshot = runner.extracted_frame().ok_or("missing frame")?;
        assert!(snapshot.three_d().is_some());
        assert!(snapshot.resolved_meshes().len() >= 10);
        assert!(!snapshot.resolved_screen_images().is_empty());
        Ok(())
    };
    frame(&mut runner, &[InputEvent::key(KeyF, Pressed)])?;
    for _ in 0..3 {
        frame(&mut runner, &[])?;
    }
    assert_eq!(runner.resource::<Match>().ok_or("match")?.score, 200);
    frame(&mut runner, &[InputEvent::key(KeyP, Pressed)])?;
    let before = runner.resource::<Match>().ok_or("match")?.clock;
    frame(&mut runner, &[InputEvent::key(KeyF, Released)])?;
    assert_eq!(runner.resource::<Match>().ok_or("match")?.clock, before);
    frame(&mut runner, &[InputEvent::key(Enter, Pressed)])?;
    let game = runner.resource::<Match>().ok_or("match")?;
    assert_eq!(game.phase, Phase::Ready);
    assert_eq!(game.score, 0);
    assert_eq!(game.magazine, MAGAZINE);
    let capacity = MAGAZINE.to_string();
    let frame_after_restart = runner.extracted_frame().ok_or("restart frame")?;
    assert!(
        frame_after_restart
            .resolved_screen_texts()
            .iter()
            .any(|s| s.text() == capacity)
    );

    frame(
        &mut runner,
        &[
            InputEvent::key(Enter, Released),
            InputEvent::key(KeyP, Released),
            InputEvent::key(KeyA, Pressed),
            InputEvent::key(Space, Pressed),
        ],
    )?;
    for _ in 0..5 {
        frame(&mut runner, &[])?;
    }
    frame(
        &mut runner,
        &[
            InputEvent::key(KeyA, Released),
            InputEvent::key(Space, Released),
        ],
    )?;
    assert!(runner.resource::<Match>().ok_or("match")?.charge > 0.);
    assert!(
        runner
            .extracted_frame()
            .ok_or("charged frame")?
            .resolved_screen_texts()
            .iter()
            .any(|s| s.text() == "Double damage")
    );
    frame(
        &mut runner,
        &[InputEvent::mouse_button(MouseButton::Left, Pressed)],
    )?;
    assert!(
        runner
            .app_resource::<PointerCapture>()
            .ok_or("capture")?
            .requested()
    );
    frame(&mut runner, &[InputEvent::FocusLost])?;
    assert!(
        !runner
            .app_resource::<PointerCapture>()
            .ok_or("capture")?
            .requested()
    );
    assert!(runner.resource::<Match>().ok_or("match")?.paused);
    Ok(())
}
