//! Fixed-step rule tests need no platform. The final test adds the real HUD
//! and input stack with --features headless-text.
#[cfg(feature = "headless-text")]
#[path = "../examples/breakshift/app.rs"]
mod app;
#[path = "../examples/breakshift/model.rs"]
mod model;

use model::{Job, Phase, Tool, unsupported};
use sim_logic::prelude::*;

const TICK: f32 = 1.0 / 60.0;

fn drive(job: &mut Job, direction: Vec2, ticks: usize) {
    for _ in 0..ticks {
        job.tick(TICK, direction, None);
    }
}

fn drill(job: &mut Job) {
    let target = job.nearest();
    assert!(target.is_some());
    job.tick(TICK, Vec2::ZERO, Some((Tool::Drill, target)));
}

#[test]
fn one_pier_holds_the_roof_and_the_second_cut_releases_it() {
    let mut job = Job::new();
    let total = job.blocks.len();
    assert!(unsupported(&job.blocks).is_empty());
    drive(&mut job, Vec2::ZERO, 90);
    assert_eq!(job.seconds_left, model::SHIFT);
    drill(&mut job);
    assert_eq!(job.phase, Phase::Alarm);
    assert_eq!(job.removed, 1);
    assert_eq!(job.collapsed, 0);
    assert_eq!(job.cores[0].height, 5.0);
    drive(&mut job, Vec2::ZERO, 15);
    drill(&mut job);
    assert_eq!(job.collapsed, 67);
    assert_eq!(job.blocks.len() + job.removed, total);
    assert!(unsupported(&job.blocks).is_empty());
    assert!(job.cores[0].height < 5.0);
    assert!(job.cores[0].height > 4.0);
    assert_eq!(job.cores[1].height, 6.0);
    assert!(!job.debris.is_empty());
    assert!(job.debris.iter().all(|d| d.color != 0));
    let mut bounced = false;
    for _ in 0..65 {
        let previous = job.debris[0].velocity[1];
        job.tick(TICK, Vec2::ZERO, None);
        bounced |= previous < 0.0 && job.debris[0].velocity[1] > 0.0;
    }
    assert!(bounced);
    assert_eq!(job.cores[0].height, 0.0);
    assert!(!job.cores[0].taken);
    drive(&mut job, Vec2::ZERO, 100);
    assert!(job.debris.is_empty());
}

#[test]
fn fuel_and_blast_cost_cargo_but_out_of_range_hits_do_nothing() {
    let mut job = Job::new();
    let far = job.blocks.iter().position(|b| b.cell == [12, 0, -1]);
    assert!(far.is_some());
    job.tick(TICK, Vec2::ZERO, Some((Tool::Blast, far)));
    assert_eq!(job.phase, Phase::Ready);
    assert_eq!(job.removed, 0);

    // A single-cell drill on a red tank also removes the two nearby crates.
    let fuel = job.blocks.iter().position(|b| b.cell == [-14, 0, 0]);
    job.tick(TICK, Vec2::ZERO, Some((Tool::Drill, fuel)));
    assert_eq!(job.collateral, 200);
    job.reset(false);
    let target = job.nearest();
    job.tick(TICK, Vec2::ZERO, Some((Tool::Blast, target)));
    assert_eq!(job.collateral, 200);
    assert!(job.removed > 1);
    assert!(job.debris.len() <= model::MAX_DEBRIS);
}

#[test]
fn safe_route_returns_three_cores_without_damaging_any_cargo() {
    let mut job = Job::new();
    // Use the front road to avoid the drums between halls. Six hits suffice.
    for (hall, approach) in [43, 42, 25].into_iter().enumerate() {
        if hall > 0 {
            drive(&mut job, Vec2::X, 86);
        }
        drill(&mut job);
        drive(&mut job, Vec2::ZERO, 16);
        drill(&mut job);
        drive(&mut job, Vec2::ZERO, 54);
        drive(&mut job, -Vec2::Y, approach);
        assert_eq!(job.collected(), hall + 1);
        drive(&mut job, Vec2::Y, if hall == 1 { 42 } else { 25 });
    }
    assert_eq!(job.phase, Phase::Alarm);
    drive(&mut job, -Vec2::X, 172);
    drive(&mut job, Vec2::Y, 20);
    assert_eq!(job.phase, Phase::Escaped);
    assert_eq!(job.collateral, 0);
    let finish = job.rover;
    drive(&mut job, Vec2::X, 6);
    assert_eq!(job.rover, finish);
}

#[test]
fn timeout_stops_the_rover_and_free_demolition_has_no_deadline() {
    let mut job = Job::new();
    drill(&mut job);
    drive(&mut job, Vec2::ZERO, 36 * 60);
    assert_eq!(job.phase, Phase::Late);
    let lost_at = job.rover;
    drive(&mut job, Vec2::X, 6);
    assert_eq!(job.rover, lost_at);
    job.reset(true);
    assert_eq!(job.rover, model::START);
    assert_eq!(job.removed, 0);
    drill(&mut job);
    drive(&mut job, Vec2::ZERO, 36 * 60);
    assert_eq!(job.phase, Phase::Free);
    assert_eq!(job.removed, 1);
    job.reset(false);
    assert_eq!(job.phase, Phase::Ready);
}

#[cfg(feature = "headless-text")]
#[test]
fn a_delayed_click_uses_its_own_viewport_and_reset_restores_the_mesh() -> LogicResult {
    let (app, world) = app::build()?;
    let mut runner = app.build_headless(world)?;
    let initial = runner.extracted_frame().ok_or("missing initial frame")?;
    let geometry = initial.three_d().ok_or("missing harbor")?;
    let initial_meshes = geometry.meshes().len();
    let viewport = LogicalViewport::new(960.0, 540.0)?;
    let smaller = LogicalViewport::new(650.0, 530.0)?;
    let top = Vec3::new(-10.0, 5.0, -1.0)?;
    let p = geometry
        .view()
        .camera(viewport)?
        .project_world(top, viewport)?;
    let click = PointerSample::new(p.logical_position(), viewport)?;
    let events = [
        InputEvent::pointer_moved(click),
        InputEvent::mouse_button(MouseButton::Left, ButtonState::Pressed),
        InputEvent::mouse_button(MouseButton::Left, ButtonState::Released),
        InputEvent::pointer_moved(PointerSample::new(
            LogicalScreenPosition::new(1.0, 1.0),
            smaller,
        )?),
    ];
    let frame =
        |runner: &mut HeadlessRunner<app::Action>, dt, events: &[InputEvent]| -> LogicResult {
            let result = runner.advance_frame(FrameRequest::new(dt, events, smaller));
            let FrameOutcome::Advanced(report) = result else {
                return Err("rejected viewport or input".into());
            };
            assert!(report.failure().is_none(), "{:?}", report.failure());
            assert_eq!(
                report.extracted_generation(),
                Some(runner.world_generation())
            );
            Ok(())
        };
    let tick = TimeConfig::default().fixed_step();
    frame(&mut runner, std::time::Duration::ZERO, &events)?;
    assert_eq!(
        runner.resource::<Job>().ok_or("no job")?.phase,
        Phase::Ready
    );
    frame(&mut runner, tick, &[])?;
    let job = runner.resource::<Job>().ok_or("no job")?;
    assert_eq!(job.removed, 1);
    assert!(!job.blocks.iter().any(|b| b.cell == [-10, 4, -1]));
    let after = runner
        .extracted_frame()
        .ok_or("no frame")?
        .three_d()
        .ok_or("no site")?;
    assert!(after.meshes().len() > initial_meshes);
    frame(
        &mut runner,
        tick,
        &[InputEvent::key(PhysicalKeyCode::KeyR, ButtonState::Pressed)],
    )?;
    assert_eq!(runner.resource::<Job>().ok_or("no job")?.removed, 0);
    let reset = runner
        .extracted_frame()
        .ok_or("no frame")?
        .three_d()
        .ok_or("no site")?;
    assert_eq!(reset.meshes().len(), initial_meshes);
    frame(
        &mut runner,
        tick,
        &[InputEvent::key(
            PhysicalKeyCode::Space,
            ButtonState::Pressed,
        )],
    )?;
    frame(&mut runner, tick * 8, &[])?;
    frame(&mut runner, tick * 8, &[])?;
    assert_eq!(runner.resource::<Job>().ok_or("no job")?.collapsed, 67);
    // A held keyboard drill must stop when the nearby foundations are gone.
    for _ in 0..8 {
        frame(&mut runner, tick * 8, &[])?;
    }
    let job = runner.resource::<Job>().ok_or("no job")?;
    assert_eq!(job.collateral, 0);
    assert_eq!(job.removed, 69);
    Ok(())
}
