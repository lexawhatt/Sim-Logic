//! Fixed-step first-person mechanics without a GPU. Enable headless-text to
//! exercise the same mouse, keyboard, camera and HUD Systems as the window.
#[cfg(feature = "headless-text")]
#[path = "../examples/breakshift/app.rs"]
mod app;
#[path = "../examples/breakshift/model.rs"]
mod model;

use model::{Job, Phase, Tool, unsupported};
use sim_logic::prelude::*;

const TICK: f32 = 1.0 / 60.0;

fn walk(job: &mut Job, direction: Vec2, ticks: usize) {
    for _ in 0..ticks {
        job.tick(TICK, direction, None);
    }
}

fn aim_at(job: &mut Job, [x, y, z]: model::Cell) {
    let [a, b, c] = job.eye();
    let dx = x as f32 - a;
    let dz = z as f32 - c;
    job.yaw = dx.atan2(-dz);
    job.pitch = (y as f32 + 0.5 - b).atan2(dx.hypot(dz));
}

fn drill(job: &mut Job, cell: model::Cell) {
    aim_at(job, cell);
    assert_eq!(job.aim().map(|(i, _)| job.blocks[i].cell), Some(cell));
    let before = job.removed;
    job.tick(TICK, Vec2::ZERO, Some(Tool::Drill));
    assert!(job.removed > before);
}

#[test]
fn one_pier_holds_the_roof_and_the_second_cut_releases_it() {
    let mut job = Job::new();
    let total = job.blocks.len();
    assert!(unsupported(&job.blocks).is_empty());
    assert_eq!(
        job.aim().map(|(i, _)| job.blocks[i].cell),
        Some([-8, 1, -1])
    );
    job.tick(TICK, Vec2::ZERO, Some(Tool::Drill));
    assert_eq!(job.phase, Phase::Ready);
    assert_eq!(job.removed, 1);
    assert_eq!(job.collapsed, 0);
    assert_eq!(job.cores[0].height, 5.0);
    walk(&mut job, Vec2::ZERO, 15);
    drill(&mut job, [-12, 1, -1]);
    assert_eq!(job.collapsed, 88);
    assert_eq!(job.blocks.len() + job.removed, total);
    assert!(unsupported(&job.blocks).is_empty());
    assert!((4.0..5.0).contains(&job.cores[0].height));
    assert_eq!(job.cores[1].height, 7.0);
    assert!(!job.debris.is_empty());
    assert!(job.debris.iter().all(|d| d.color != 0));
    let mut bounced = false;
    for _ in 0..65 {
        let prev = job.debris[0].velocity[1];
        job.tick(TICK, Vec2::ZERO, None);
        bounced |= prev < 0.0 && job.debris[0].velocity[1] > 0.0;
    }
    assert!(bounced);
    assert_eq!(job.cores[0].height, 0.0);
    assert_eq!(job.collected(), 0);
    walk(&mut job, Vec2::ZERO, 100);
    assert!(job.debris.is_empty());
}

#[test]
fn sightline_respects_range_and_a_nearer_block_shields_a_farther_one() {
    let mut job = Job::new();
    aim_at(&mut job, [12, 1, 0]);
    assert!(job.aim().is_some_and(|(_, d)| d > model::RANGE));
    job.tick(TICK, Vec2::ZERO, Some(Tool::Blast));
    assert_eq!(job.removed, 0);
    // The near crate at eye level hides the support on the same line.
    job.position = Vec2::new(-15.25, -1.0);
    aim_at(&mut job, [-12, 1, -1]);
    assert_eq!(
        job.aim().map(|(i, _)| job.blocks[i].cell),
        Some([-14, 1, -1])
    );
    job.reset(false);
    drill(&mut job, [-14, 0, 0]);
    assert_eq!(job.collateral, 200);
    job.reset(false);
    job.tick(TICK, Vec2::ZERO, Some(Tool::Blast));
    assert_eq!(job.collateral, 200);
    assert!(job.removed > 1);
    assert!(job.debris.len() <= model::MAX_DEBRIS);
}

#[test]
fn stage_the_route_then_carry_three_cores_back_without_losing_cargo() {
    let mut job = Job::new();
    // Reach the near lane without stepping on the red tanks.
    walk(&mut job, Vec2::X, 26);
    walk(&mut job, -Vec2::Y, 31);
    for (center, z) in [(-10, -1), (0, -4), (10, 0)] {
        if center != -10 {
            walk(&mut job, Vec2::X, 30);
            drill(&mut job, [center - 5, 0, 2]);
            walk(&mut job, Vec2::X, 56);
        }
        drill(&mut job, [center - 2, 1, z]);
        walk(&mut job, Vec2::ZERO, 16);
        drill(&mut job, [center + 2, 1, z]);
        walk(&mut job, Vec2::ZERO, 54);
    }
    assert_eq!(job.phase, Phase::Ready);
    assert_eq!(job.collected(), 0);
    assert_eq!(job.seconds_left, model::SHIFT);
    assert!(job.cores.iter().all(|c| c.height == 0.0));
    // Start at the east end, finish near the pad.
    for (index, approach) in [16, 50, 25].into_iter().enumerate() {
        walk(&mut job, -Vec2::Y, approach);
        job.take();
        assert_eq!(job.phase, Phase::Alarm);
        assert_eq!(job.collected(), index + 1);
        walk(&mut job, Vec2::Y, approach);
        if index < 2 {
            walk(&mut job, -Vec2::X, 86);
        }
    }
    walk(&mut job, Vec2::Y, 31);
    walk(&mut job, -Vec2::X, 26);
    assert_eq!(job.phase, Phase::Escaped);
    assert_eq!(job.collateral, 0);
    let finish = job.position;
    walk(&mut job, Vec2::X, 6);
    assert_eq!(job.position, finish);
}

#[test]
fn jump_clears_a_gate_but_the_workshop_ceiling_limits_headroom() {
    let mut job = Job::new();
    job.position = Vec2::new(-7., 2.);
    job.yaw = 0.0;
    let right = job.walk_direction(Vec2::X);
    walk(&mut job, right, 30);
    assert!(job.position.x() <= -5.8);
    job.jump();
    walk(&mut job, right, 12);
    assert!(!job.grounded && job.feet > 1.0);
    job.jump();
    walk(&mut job, right, 35);
    assert!(job.position.x() > -4.0);
    assert!(job.grounded);
    job.position = Vec2::new(-10.0, -1.0);
    job.jump();
    walk(&mut job, Vec2::ZERO, 2);
    assert!(job.feet > 0.0 && job.feet < 0.21);
    walk(&mut job, Vec2::ZERO, 12);
    assert_eq!(job.feet, 0.0);
}

#[test]
fn cutting_the_gate_permanently_opens_a_shortcut_until_reset() {
    let mut job = Job::new();
    job.position = Vec2::new(-7.0, 2.0);
    drill(&mut job, [-5, 0, 2]);
    assert_eq!(job.removed, 5);
    walk(&mut job, Vec2::X, 35);
    assert!(job.position.x() > -4.0);
    assert_eq!(job.phase, Phase::Ready);
    job.reset(false);
    assert_eq!(job.position, model::START);
    assert!(job.blocks.iter().any(|b| b.cell == [-5, 0, 2]));
}

#[test]
fn only_deliberate_pickup_starts_the_clock_and_survey_pauses_it() {
    let mut job = Job::new();
    job.take();
    assert_eq!(job.phase, Phase::Ready);
    drill(&mut job, [-12, 1, -1]);
    walk(&mut job, Vec2::ZERO, 16);
    drill(&mut job, [-8, 1, -1]);
    walk(&mut job, Vec2::X, 26);
    walk(&mut job, -Vec2::Y, 56);
    walk(&mut job, Vec2::ZERO, 13 * 60);
    assert_eq!(job.phase, Phase::Ready);
    assert_eq!(job.collected(), 0);
    job.take();
    assert_eq!(job.collected(), 1);
    job.survey = true;
    walk(&mut job, Vec2::ZERO, 13 * 60);
    assert_eq!(job.seconds_left, model::SHIFT);
    job.survey = false;
    walk(&mut job, Vec2::ZERO, 13 * 60);
    assert_eq!(job.phase, Phase::Late);
    let lost_at = job.position;
    walk(&mut job, Vec2::X, 6);
    assert_eq!(job.position, lost_at);
    job.reset(true);
    job.look(Vec2::ZERO);
    job.tick(TICK, Vec2::ZERO, Some(Tool::Drill));
    walk(&mut job, Vec2::ZERO, 13 * 60);
    assert_eq!(job.phase, Phase::Free);
    assert_eq!(job.removed, 1);
}

#[cfg(feature = "headless-text")]
#[test]
fn keyboard_and_mouse_cut_real_cells_and_the_camera_tracks_the_players_eyes() -> LogicResult {
    use PhysicalKeyCode::{ArrowLeft, KeyH, KeyQ, KeyR, KeyV, KeyW, Space};
    let (app, world) = app::build()?;
    let mut runner = app.build_headless(world)?;
    let viewport = LogicalViewport::new(960., 540.)?;
    let tick = TimeConfig::default().fixed_step();
    let frame =
        |runner: &mut HeadlessRunner<app::Action>, n: u32, events: &[InputEvent]| -> LogicResult {
            let FrameOutcome::Advanced(report) =
                runner.advance_frame(FrameRequest::new(tick * n, events, viewport))
            else {
                return Err("input rejected".into());
            };
            assert!(report.failure().is_none(), "{:?}", report.failure());
            assert_eq!(
                report.extracted_generation(),
                Some(runner.world_generation())
            );
            Ok(())
        };
    let down = |key| InputEvent::key(key, ButtonState::Pressed);
    let up = |key| InputEvent::key(key, ButtonState::Released);
    let geometry = runner
        .extracted_frame()
        .ok_or("no snapshot")?
        .three_d()
        .ok_or("no site")?;
    let initial_meshes = geometry.meshes().len();
    let view = geometry.view();
    assert!(view.orthographic_span().is_none());
    assert_eq!(
        view.position(),
        Vec3::new(model::START.x(), 1.62, model::START.y())?
    );
    frame(&mut runner, 1, &[InputEvent::FocusLost])?;
    assert!(!runner.resource::<Job>().ok_or("no job")?.guide);
    frame(
        &mut runner,
        0,
        &[
            InputEvent::mouse_button(MouseButton::Left, ButtonState::Pressed),
            InputEvent::mouse_button(MouseButton::Left, ButtonState::Released),
        ],
    )?;
    assert!(
        runner
            .app_resource::<PointerCapture>()
            .ok_or("no capture")?
            .requested()
    );
    assert_eq!(runner.resource::<Job>().ok_or("no job")?.removed, 0);
    frame(&mut runner, 1, &[])?;
    let job = runner.resource::<Job>().ok_or("no job")?;
    assert_eq!(job.removed, 1);
    assert!(!job.blocks.iter().any(|b| b.cell == [-8, 1, -1]));
    frame(&mut runner, 8, &[down(ArrowLeft)])?;
    frame(&mut runner, 8, &[])?;
    frame(&mut runner, 3, &[])?;
    frame(&mut runner, 1, &[up(ArrowLeft), down(KeyQ)])?;
    assert_eq!(runner.resource::<Job>().ok_or("no job")?.collapsed, 88);
    assert!(
        runner
            .extracted_frame()
            .ok_or("no frame")?
            .three_d()
            .ok_or("no site")?
            .meshes()
            .len()
            > initial_meshes
    );
    frame(&mut runner, 1, &[up(KeyQ), down(KeyR)])?;
    assert_eq!(runner.resource::<Job>().ok_or("no job")?.removed, 0);
    frame(&mut runner, 4, &[up(KeyR), down(Space), down(KeyW)])?;
    let jumped = runner
        .extracted_frame()
        .ok_or("no frame")?
        .three_d()
        .ok_or("no site")?
        .view();
    assert!(jumped.position().y() > view.position().y());
    assert!(jumped.position().x() > view.position().x());
    assert!(jumped.position().z() < view.position().z());
    frame(&mut runner, 1, &[up(Space), up(KeyW), down(KeyH)])?;
    assert!(
        !runner
            .app_resource::<PointerCapture>()
            .ok_or("no capture")?
            .requested()
    );
    let time = runner.resource::<Job>().ok_or("no job")?.clock;
    frame(&mut runner, 8, &[up(KeyH)])?;
    assert_eq!(runner.resource::<Job>().ok_or("no job")?.clock, time);
    frame(&mut runner, 1, &[down(KeyH)])?;
    frame(&mut runner, 1, &[up(KeyH), down(KeyV)])?;
    let map = runner
        .extracted_frame()
        .ok_or("no frame")?
        .three_d()
        .ok_or("no site")?
        .view();
    assert!(map.orthographic_span().is_some());
    Ok(())
}
