//! Desktop systems can read the same attempt as the host on their next update.
use sim_logic::prelude::*;
use std::time::Duration;

#[test]
fn feedback_survives_rejection_commit_and_an_idle_frame() -> LogicResult {
    let mut app = Application::<u8>::new(AppConfig::default())?;
    let camera = ActiveCamera2d::centered(1.)?;
    let start = app.register_world("start", move |w| {
        w.spawn(camera)?;
        Ok(())
    })?;
    let denied = app.register_world("denied", |_| Err(WorldBuildError::user("room locked")))?;
    let end = app.register_world("end", move |w| {
        w.spawn(camera)?;
        Ok(())
    })?;
    app.add_fallible_frame_system(move |last: Res<LastTransition>, mut commands: Commands| -> LogicResult {
        let target = match last.latest() {
            None => denied,
            Some(record) if record.frame_index == 0 => {
                assert_eq!(record.target, Some(denied));
                assert!(matches!(&record.outcome, TransitionStatus::PreparationFailed(message) if message.contains("room locked")));
                end
            }
            Some(record) => {
                assert_eq!(record.frame_index, 1);
                assert_eq!(record.target, Some(end));
                return Ok(());
            }
        };
        let intent = commands.new_transition_intent()?;
        commands.replace_world(intent, target)?;
        Ok(())
    });
    let mut runner = app.build_headless(start)?;
    let original = runner.world_generation();
    for i in 0..4 {
        let FrameOutcome::Advanced(report) = runner.advance_frame(FrameRequest::new(
            Duration::from_millis(20),
            &[],
            LogicalViewport::new(256., 192.)?,
        )) else {
            return Err("frame not accepted".into());
        };
        assert!(report.failure().is_none());
        let record = runner
            .resource::<LastTransition>()
            .and_then(LastTransition::latest)
            .ok_or("missing feedback")?;
        assert_eq!(record.source, original);
        assert_eq!(record.frame_index, i.min(1));
        if i == 0 {
            assert_eq!(runner.world_generation(), original);
        } else {
            assert_ne!(runner.world_generation(), original);
            assert_eq!(
                record.outcome,
                TransitionStatus::Committed(runner.world_generation())
            );
        }
    }
    Ok(())
}

#[test]
fn only_completed_attempts_replace_transition_feedback() -> LogicResult {
    let mut foreign = Application::<u8>::new(AppConfig::default())?;
    let wrong_id = foreign.register_world("foreign", |_| Ok(()))?;
    let mut app = Application::<u8>::new(AppConfig::default())?;
    let camera = ActiveCamera2d::centered(1.)?;
    let first = app.register_world("first", move |w| {
        w.spawn(camera)?;
        Ok(())
    })?;
    let other = app.register_world("other", move |w| {
        w.spawn(camera)?;
        Ok(())
    })?;
    app.add_system(Stage::Startup, |last: Res<LastTransition>| {
        assert!(last.latest().is_none());
    });
    app.register_app_resource(0_u8)?;
    app.add_fallible_frame_system(
        move |mut step: AppResMut<u8>, mut commands: Commands| -> LogicResult {
            let intent = commands.new_transition_intent()?;
            *step += 1;
            match *step {
                1 => commands.replace_world(intent, wrong_id)?,
                2 => {
                    commands.replace_world(intent, other)?;
                    commands.replace_world(intent, first)?;
                }
                3 => {
                    commands.replace_world(intent, other)?;
                    return Err("discard this System's batch".into());
                }
                4 => {
                    commands.replace_world(intent, other)?;
                    commands.request_exit()?;
                }
                _ => unreachable!(),
            }
            Ok(())
        },
    );
    let mut runner = app.build_headless(first)?;
    let original = runner.world_generation();
    for frame in 0..4 {
        let FrameOutcome::Advanced(report) = runner.advance_frame(FrameRequest::new(
            Duration::ZERO,
            &[],
            LogicalViewport::new(128., 96.)?,
        )) else {
            return Err("frame not accepted".into());
        };
        let last = runner
            .resource::<LastTransition>()
            .and_then(LastTransition::latest)
            .ok_or("attempt missing")?;
        assert_eq!(report.failure().is_some(), frame == 2);
        assert_eq!(report.exit_requested(), frame == 3);
        assert_eq!(runner.world_generation(), original);
        assert_eq!(last.frame_index, frame.min(1));
        assert_eq!(last.source, original);
        assert_eq!(last.target, None);
        if frame == 0 {
            assert_eq!(
                last.outcome,
                TransitionStatus::Invalid(TransitionRequestFailure::InvalidFactory)
            );
        } else {
            assert_eq!(
                last.outcome,
                TransitionStatus::Rejected(TransitionRejection::MalformedIntent)
            );
        }
    }
    Ok(())
}
