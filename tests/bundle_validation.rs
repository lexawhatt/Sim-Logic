use sim_logic::{ComponentApprovalError, commands::CommandBatchError, prelude::*};
use std::time::Duration;

#[test]
fn repeated_explicit_component_is_rejected_before_registration() -> LogicResult {
    let camera = ActiveCamera2d::centered(1.)?;
    let mut app = Application::<u8>::new(AppConfig::default())?;
    let broken = app.register_world("duplicate", move |world| {
        world.spawn((camera, camera))?;
        Ok(())
    })?;
    assert!(matches!(
        app.build_headless(broken),
        Err(RunnerBuildError::InitialWorld(CandidateFailure::Factory(
            WorldBuildError::Component(ComponentApprovalError::DuplicateBundleComponent { .. })
        )))
    ));
    Ok(())
}

#[test]
fn duplicate_in_nested_spawn_rejects_batch_and_allows_retry() -> LogicResult {
    let mut app = Application::<u8>::new(AppConfig::default())?;
    let camera = ActiveCamera2d::centered(1.)?;
    let circle = CircleVisual::new(2., Color::WHITE)?;
    let world = app.register_world("retry", move |world| {
        world.spawn(camera)?;
        Ok(())
    })?;
    app.register_app_resource(true)?;
    app.add_fallible_frame_system(
        move |mut first: AppResMut<bool>, mut commands: Commands| -> LogicResult {
            commands.spawn((circle, Transform2d::default()))?;
            if *first {
                *first = false;
                commands.spawn((circle, (Transform2d::default(), circle)))?;
            }
            Ok(())
        },
    );
    let mut runner = app.build_headless(world)?;
    for i in 0..2 {
        let FrameOutcome::Advanced(report) = runner.advance_frame(FrameRequest::new(
            Duration::ZERO,
            &[],
            LogicalViewport::new(32., 32.)?,
        )) else {
            panic!()
        };
        if i == 0 {
            assert!(matches!(
                report.failure(),
                Some(FrameFailure::Commands {
                    error: CommandBatchError::Component(
                        ComponentApprovalError::DuplicateBundleComponent { .. }
                    ),
                    ..
                })
            ));
        } else {
            assert!(report.failure().is_none());
        }
        assert_eq!(runner.components::<CircleVisual>().count(), i);
    }
    Ok(())
}
