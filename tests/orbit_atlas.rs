//! Replay the game's real Systems without a window or GPU.
#[path = "../examples/orbit_atlas/game.rs"]
mod game;

use ButtonState::{Pressed, Released};
use PhysicalKeyCode::{KeyA, KeyD, KeyF, KeyJ, KeyR, KeyS, KeyW, Space, Tab};
use game::{Control, Flight, JUMP_COST, PER_SYSTEM, SYSTEMS, TOTAL};
use sim_logic::prelude::*;
use std::time::Duration;

const STEP: Duration = Duration::from_millis(40);
type Runner = HeadlessRunner<Control>;

fn expedition() -> LogicResult<Runner> {
    let mut config = AppConfig::default();
    config.set_time(TimeConfig::new(STEP, 1)?);
    let mut app = Application::new(config)?;
    game::install(&mut app)?;
    let camera = ActiveCamera2d::centered(1.)?;
    let start = app.register_world("Orbit Atlas", move |world| {
        world.spawn(camera)?;
        world.insert_resource(Flight::default())?;
        Ok(())
    })?;
    Ok(app.build_headless(start)?)
}

fn tick(runner: &mut Runner, events: &[InputEvent]) -> LogicResult {
    let request = FrameRequest::new(STEP, events, LogicalViewport::new(960., 540.)?);
    let FrameOutcome::Advanced(report) = runner.advance_frame(request) else {
        return Err("Orbit Atlas input rejected".into());
    };
    assert!(report.failure().is_none(), "{:?}", report.failure());
    assert_eq!(report.fixed_ticks_attempted(), 1);
    assert_eq!(
        report.extracted_generation(),
        Some(runner.world_generation())
    );
    Ok(())
}

fn hold(runner: &mut Runner, key: PhysicalKeyCode, ticks: usize) -> LogicResult {
    tick(runner, &[InputEvent::key(key, Pressed)])?;
    for _ in 1..ticks {
        tick(runner, &[])?;
    }
    tick(runner, &[InputEvent::key(key, Released)])
}

fn state(runner: &Runner) -> LogicResult<&Flight> {
    runner
        .resource::<Flight>()
        .ok_or_else(|| "missing flight state".into())
}

#[test]
fn manual_approach_has_inertia_and_a_scan_needs_continuous_contact() -> LogicResult {
    let mut runner = expedition()?;
    hold(&mut runner, KeyJ, 1)?;
    assert_eq!(state(&runner)?.system, 0);
    assert_eq!(state(&runner)?.warp, 0.);
    hold(&mut runner, Space, 40)?;
    assert_eq!(state(&runner)?.count(), 0);
    hold(&mut runner, KeyW, 17)?;
    let speed = state(&runner)?.velocity.length();
    let position = state(&runner)?.position;
    let fuel = state(&runner)?.fuel;
    assert!(speed > 100. && fuel < 100.);
    for _ in 0..8 {
        tick(&mut runner, &[])?;
    }
    let f = state(&runner)?;
    assert!(f.velocity.length() < speed && f.velocity.length() > 0.8 * speed);
    assert!((f.position - position).length() > 35.);
    assert!(f.in_range(f.goal()));
    assert_eq!(f.fuel, fuel);
    tick(&mut runner, &[InputEvent::key(Space, Pressed)])?;
    assert_eq!(state(&runner)?.scan, 0.);
    tick(&mut runner, &[InputEvent::key(Space, Released)])?;
    hold(&mut runner, KeyS, 28)?;
    assert_eq!(state(&runner)?.velocity, Vec2::ZERO);
    hold(&mut runner, Space, 20)?;
    assert_eq!(state(&runner)?.scan, 0.);
    assert_eq!(state(&runner)?.count(), 0);
    hold(&mut runner, Space, 32)?;
    let f = state(&runner)?;
    assert!(f.charted[0] && f.refuelling);
    assert_eq!(f.last_scan, Some(0));
    assert_eq!(f.goal().name, "PELAGO");
    assert_eq!(f.count(), 1);
    assert!(f.fuel > fuel);
    Ok(())
}

#[test]
fn changing_course_cancels_the_pilot_and_reserve_cells_prevent_stranding() -> LogicResult {
    let mut runner = expedition()?;
    hold(&mut runner, Tab, 1)?;
    assert_eq!(state(&runner)?.target, 1);
    hold(&mut runner, KeyF, 1)?;
    assert!(state(&runner)?.autopilot);
    let angle = state(&runner)?.angle;
    hold(&mut runner, KeyA, 3)?;
    assert!(!state(&runner)?.autopilot);
    assert_ne!(state(&runner)?.angle, angle);
    hold(&mut runner, KeyD, 3)?;
    assert!((state(&runner)?.angle - angle).abs() < 0.001);
    hold(&mut runner, KeyW, 295)?;
    assert!(state(&runner)?.fuel < 1.);
    hold(&mut runner, KeyS, 100)?;
    let f = state(&runner)?;
    assert_eq!(f.fuel, 15.);
    assert!(f.position.length() < game::BOUNDARY + 0.01);
    assert!(f.velocity.length() < 1.);
    Ok(())
}

#[test]
fn survey_the_whole_atlas_pay_for_both_jumps_then_restart() -> LogicResult {
    let mut runner = expedition()?;
    for system in 0..SYSTEMS.len() {
        for index in 0..PER_SYSTEM {
            let f = state(&runner)?;
            assert_eq!(f.system, system);
            assert_eq!(f.target, index);
            assert!(!f.charted[f.goal().id]);
            hold(&mut runner, KeyF, 1)?;
            for _ in 0..500 {
                if !state(&runner)?.autopilot {
                    break;
                }
                tick(&mut runner, &[])?;
            }
            let f = state(&runner)?;
            assert!(
                !f.autopilot && f.in_range(f.goal()),
                "failed approach to {}",
                f.goal().name
            );
            assert_eq!(f.velocity, Vec2::ZERO);
            hold(&mut runner, Space, 36)?;
            let f = state(&runner)?;
            assert_eq!(f.count(), system * PER_SYSTEM + index + 1);
            if f.complete() {
                break;
            }
            for _ in 0..100 {
                if state(&runner)?.fuel >= 100. {
                    break;
                }
                tick(&mut runner, &[])?;
            }
            assert_eq!(state(&runner)?.fuel, 100.);
        }
        assert!(state(&runner)?.surveyed());
        if system + 1 < SYSTEMS.len() {
            hold(&mut runner, KeyJ, 1)?;
            assert!(state(&runner)?.warp > 0.);
            assert_eq!(state(&runner)?.fuel, 100. - JUMP_COST);
            hold(&mut runner, KeyW, 23)?;
            assert_eq!(state(&runner)?.velocity, Vec2::ZERO);
            for _ in 0..12 {
                tick(&mut runner, &[])?;
            }
            assert_eq!(state(&runner)?.position, Vec2::ZERO);
        }
    }
    assert!(state(&runner)?.complete());
    assert_eq!(state(&runner)?.count(), TOTAL);
    let finish = state(&runner)?.position;
    hold(&mut runner, KeyW, 10)?;
    hold(&mut runner, KeyJ, 1)?;
    assert_eq!(state(&runner)?.position, finish);
    hold(&mut runner, KeyR, 1)?;
    let f = state(&runner)?;
    assert_eq!(f.count(), 0);
    assert_eq!(f.system, 0);
    assert_eq!(f.position, Vec2::ZERO);
    assert_eq!(f.fuel, 100.);
    assert!(!f.complete());
    Ok(())
}

// With the CPU text feature, exercise the complete desktop World too. This
// catches mismatched atlas regions, presentation budgets and stale labels.
#[cfg(feature = "headless-text")]
#[path = "../examples/orbit_atlas/atlas.rs"]
mod atlas;
#[cfg(feature = "headless-text")]
#[path = "../examples/orbit_atlas/hud.rs"]
mod hud;
#[cfg(feature = "headless-text")]
#[path = "../examples/orbit_atlas/scene.rs"]
mod scene;

#[cfg(feature = "headless-text")]
#[test]
fn desktop_world_displays_the_next_target_after_the_first_survey() -> LogicResult {
    let (app, initial) = scene::build()?;
    let mut runner = app.build_headless(initial)?;
    let viewport = LogicalViewport::new(960., 540.)?;
    let elapsed = TimeConfig::default().fixed_step();
    let mut frame = |events: &[InputEvent]| -> LogicResult {
        let FrameOutcome::Advanced(report) =
            runner.advance_frame(FrameRequest::new(elapsed, events, viewport))
        else {
            return Err("desktop game rejected a normal tick".into());
        };
        assert!(report.failure().is_none(), "{:?}", report.failure());
        assert_eq!(report.fixed_ticks_attempted(), 1);
        Ok(())
    };
    frame(&[InputEvent::key(KeyF, Pressed)])?;
    frame(&[
        InputEvent::key(KeyF, Released),
        InputEvent::key(Space, Pressed),
    ])?;
    for _ in 0..Duration::from_secs(5).as_nanos() / elapsed.as_nanos() {
        frame(&[])?;
    }
    frame(&[InputEvent::key(Space, Released)])?;
    assert_eq!(state(&runner)?.count(), 1);
    let snapshot = runner
        .extracted_frame()
        .ok_or("missing desktop game snapshot")?;
    let labels = snapshot.resolved_screen_texts();
    assert!(labels.iter().any(|s| s.text().contains("PELAGO")));
    assert!(labels.iter().any(|s| s.text().contains("1  /  9")));
    assert!(snapshot.resolved_world_sprites().iter().any(|s| {
        s.visual()
            .source_region()
            .is_some_and(|r| r.width() == atlas::HULL.2 as u32)
    }));
    Ok(())
}
