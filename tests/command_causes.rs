//! Preserve a rejected enqueue even when a System aborts before the barrier.

use sim_logic::prelude::*;
use std::time::Duration;

#[derive(Component, Clone, Copy)]
struct Item;

fn application() -> LogicResult<(Application<u8>, WorldFactoryId)> {
    let mut config = AppConfig::default();
    config.set_command_limit(1)?;
    let mut app = Application::new(config)?;
    app.approve_component::<Item>()?;
    let camera = ActiveCamera2d::centered(1.0)?;
    let initial = app.register_world("room", move |world| {
        world.spawn(camera)?;
        Ok(())
    })?;
    Ok((app, initial))
}

fn exceed_then_propagate(mut commands: Commands) -> Result<(), CommandEnqueueError> {
    let _ = commands.spawn_copies(Item, 2);
    commands.spawn(Item)
}

fn check_cause(error: &SystemRunFailure, stage: Stage) {
    assert_eq!(error.kind(), SystemFailureKind::ReturnedError);
    assert_eq!(error.location().stage, stage);
    assert_eq!(
        error.first_command_error(),
        Some(CommandEnqueueError::LimitExceeded { limit: 1 })
    );
    assert!(
        error
            .reason()
            .contains(&CommandEnqueueError::StageAlreadyFailed.to_string())
    );
}

#[test]
fn startup_failure_keeps_the_original_command_error() -> LogicResult {
    let (mut app, initial) = application()?;
    app.add_fallible_system(Stage::Startup, exceed_then_propagate);
    let Err(RunnerBuildError::InitialWorld(CandidateFailure::StartupSystem(error))) =
        app.build_headless(initial)
    else {
        return Err("expected a Startup System error".into());
    };
    check_cause(&error, Stage::Startup);
    Ok(())
}

#[test]
fn both_update_stages_report_the_system_and_the_first_queue_error() -> LogicResult {
    for stage in [Stage::FixedUpdate, Stage::FrameUpdate] {
        let (mut app, initial) = application()?;
        app.add_fallible_system(stage, exceed_then_propagate);
        let mut runner = app.build_headless(initial)?;
        let FrameOutcome::Advanced(report) = runner.advance_frame(FrameRequest::new(
            Duration::from_millis(17),
            &[],
            LogicalViewport::new(320., 240.)?,
        )) else {
            return Err("frame rejected".into());
        };
        let Some(FrameFailure::System { error, .. }) = report.failure() else {
            return Err("expected a System error".into());
        };
        check_cause(error, stage);
        assert_eq!(runner.components::<Item>().count(), 0);
    }
    Ok(())
}

#[test]
fn an_earlier_systems_ignored_enqueue_is_recorded_for_one_stage_only() -> LogicResult {
    let (mut app, initial) = application()?;
    let mut overload = true;
    app.add_frame_system(move |mut commands: Commands| {
        if overload {
            let _ = commands.spawn_copies(Item, 2);
            overload = false;
        }
    });
    app.add_fallible_frame_system(|_: EventWriter<u8>| Err("separate failure"));
    let mut runner = app.build_headless(initial)?;
    for expected in [Some(CommandEnqueueError::LimitExceeded { limit: 1 }), None] {
        let FrameOutcome::Advanced(report) = runner.advance_frame(FrameRequest::new(
            Duration::ZERO,
            &[],
            LogicalViewport::new(320., 240.)?,
        )) else {
            return Err("frame rejected".into());
        };
        let Some(FrameFailure::System { error, .. }) = report.failure() else {
            return Err("expected a System error".into());
        };
        assert_eq!(error.kind(), SystemFailureKind::ReturnedError);
        assert_eq!(error.location().index, 1);
        assert_eq!(error.reason(), "returned an error: separate failure");
        assert_eq!(error.first_command_error(), expected);
    }
    Ok(())
}
