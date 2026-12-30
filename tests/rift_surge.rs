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
            dash: true,
            ..Default::default()
        },
        DT,
    );
    assert_eq!(game.p, p);
}

#[test]
fn columns_stop_both_shots_and_dashes_and_cells_have_a_cooldown() {
    let mut game = Match::default();
    game.p = Vec2::new(7., 8.);
    game.drones.truncate(1);
    game.drones[0].p = Vec2::new(7., 0.);
    assert!(!clear(game.p, game.drones[0].p));
    assert!(game.target().is_none());
    game.orbs.push(Orb {
        p: game.p - Vec2::Y * 0.35,
        velocity: Vec2::Y * 7.,
    });
    game.step(
        Intent {
            fire: true,
            dash: true,
            ..Default::default()
        },
        DT,
    );
    assert_eq!(game.energy, 60.);
    assert!(game.orbs.is_empty());
    assert_eq!(game.hp, 100, "dash should absorb the incoming orb");
    assert_eq!(game.drones[0].hp, game.drones[0].kind.health());
    for _ in 0..20 {
        game.step(Intent::default(), DT);
    }
    assert!(game.p.y() > PYLONS[3].y() + HALF);
    assert!(game.p.y() < 8.);
    game.p = CELLS[0];
    game.hp = 50;
    game.step(Intent::default(), DT);
    assert_eq!(game.hp, 80);
    assert_eq!(game.energy, 100.);
    game.step(Intent::default(), DT);
    assert_eq!(game.hp, 80);
    assert!(game.cells[0] > 12.);
}

#[test]
fn sustained_fire_can_clear_every_wave_including_the_wardens() {
    let mut game = Match::default();
    let mut reload = false;
    for _ in 0..7200 {
        let target = game
            .drones
            .iter()
            .filter(|d| clear(game.p, d.p))
            .min_by(|a, b| (a.p - game.p).length().total_cmp(&(b.p - game.p).length()));
        let mut input = Intent::default();
        if let Some(drone) = target {
            let delta = drone.p - game.p;
            input.look = Vec2::new(delta.x().atan2(-delta.y()) - game.yaw, -game.pitch);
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
    use PhysicalKeyCode::{Enter, KeyF, KeyP};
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
    let capacity = format!("ARC  /  {MAGAZINE}");
    let frame_after_restart = runner.extracted_frame().ok_or("restart frame")?;
    assert!(
        frame_after_restart
            .resolved_screen_texts()
            .iter()
            .any(|s| s.text() == capacity)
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
