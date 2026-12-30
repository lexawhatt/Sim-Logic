//! Checks through the public builder, including the first tick after replacement.

use sim_logic::{ComponentApprovalError, prelude::*, world::WorldBuildError};
use std::time::Duration;

#[derive(Resource)]
struct Play(u32);

#[derive(Resource)]
struct Results;

const STEP: Duration = Duration::from_millis(10);

fn application() -> LogicResult<Application<u8>> {
    let mut config = AppConfig::default();
    config.set_time(TimeConfig::new(STEP, 2)?);
    Ok(Application::new(config)?)
}

fn tick(runner: &mut HeadlessRunner<u8>, enter: bool) -> LogicResult<LogicFrameReport> {
    let events = [InputEvent::key(
        PhysicalKeyCode::Enter,
        if enter {
            ButtonState::Pressed
        } else {
            ButtonState::Released
        },
    )];
    match runner.advance_frame(FrameRequest::new(
        STEP,
        &events,
        LogicalViewport::new(320., 240.)?,
    )) {
        FrameOutcome::Advanced(report) => {
            assert!(report.failure().is_none(), "{:?}", report.failure());
            assert_eq!(report.fixed_ticks_attempted(), 1);
            Ok(report)
        }
        FrameOutcome::Rejected(error) => Err(error.into()),
    }
}

fn rooms(app: &mut Application<u8>) -> LogicResult<(WorldFactoryId, WorldFactoryId)> {
    app.bind_key(PhysicalKeyCode::Enter, 1)?;
    let camera = ActiveCamera2d::centered(1.)?;
    let results = app.register_world("results", move |world| {
        world.spawn(camera)?;
        world.insert_resource(Results)?;
        Ok(())
    })?;
    let play = app.register_world("play", move |world| {
        world.spawn(camera)?;
        world.insert_resource(Play(0))?;
        Ok(())
    })?;
    app.add_fallible_fixed_system(
        move |input: FixedInput<u8>,
              room: Option<Res<Play>>,
              mut commands: Commands|
              -> LogicResult {
            for edge in input.pressed(1) {
                commands
                    .replace_world(edge.intent(), if room.is_some() { results } else { play })?;
            }
            Ok(())
        },
    );
    Ok((play, results))
}

#[test]
fn both_directions_preserve_order_and_run_only_their_own_systems() -> LogicResult {
    let mut app = application()?;
    let (play, results) = rooms(&mut app)?;
    app.register_app_resource(Vec::<u32>::new())?;
    app.add_system_for(
        play,
        Stage::Startup,
        |mut local: ResMut<Play>, text: FrameText| {
            assert!(text.events().is_empty());
            assert!(text.ordered().next().is_none());
            local.0 = 10;
        },
    )?;
    app.add_fallible_system_for(
        results,
        Stage::Startup,
        |_: Res<Results>, text: FrameText| -> LogicResult {
            assert!(text.events().is_empty());
            Ok(())
        },
    )?;
    app.add_fixed_system(|mut trace: AppResMut<Vec<u32>>| trace.push(1));
    app.add_fixed_system_for(
        play,
        |mut local: ResMut<Play>, mut trace: AppResMut<Vec<u32>>| {
            local.0 += 1;
            trace.push(local.0);
        },
    )?;
    app.add_fallible_fixed_system_for(
        results,
        |_: Res<Results>, mut trace: AppResMut<Vec<u32>>| -> LogicResult {
            trace.push(20);
            Ok(())
        },
    )?;
    app.add_fixed_system(|mut trace: AppResMut<Vec<u32>>| trace.push(2));
    app.add_frame_system_for(play, |_: Res<Play>, mut trace: AppResMut<Vec<u32>>| {
        trace.push(3)
    })?;
    app.add_fallible_frame_system_for(
        results,
        |_: Res<Results>, mut trace: AppResMut<Vec<u32>>| -> LogicResult {
            trace.push(4);
            Ok(())
        },
    )?;
    let order: Vec<_> = app.schedule(Stage::FixedUpdate).collect();
    assert_eq!(order.len(), 5);
    assert_eq!(order[2].location.world, Some(play));
    assert_eq!(order[3].location.world, Some(results));
    assert_eq!(order[2].parameters[0].kind, ParameterKind::WorldResource);
    assert!(order[2].parameters[0].mutable);
    assert!(order[0].parameters[1].optional);
    let mut runner = app.build_headless(play)?;
    let scheduled = |r: &HeadlessRunner<u8>| {
        r.schedule(Stage::FixedUpdate)
            .map(|entry| entry.location.index)
            .collect::<Vec<_>>()
    };
    assert_eq!(scheduled(&runner), [0, 1, 2, 4]);
    assert!(matches!(
        tick(&mut runner, false)?.transition(),
        FrameTransition::None
    ));
    assert!(
        matches!(tick(&mut runner, true)?.transition(), FrameTransition::Committed { target, .. } if *target == results)
    );
    assert_eq!(scheduled(&runner), [0, 1, 3, 4]);
    assert!(runner.resource::<Play>().is_none());
    let _ = tick(&mut runner, false)?;
    assert!(
        matches!(tick(&mut runner, true)?.transition(), FrameTransition::Committed { target, .. } if *target == play)
    );
    assert_eq!(scheduled(&runner), [0, 1, 2, 4]);
    let _ = tick(&mut runner, false)?;
    assert_eq!(
        runner.app_resource::<Vec<u32>>().ok_or("missing trace")?,
        &[1, 11, 2, 3, 1, 12, 2, 1, 20, 2, 4, 1, 20, 2, 1, 11, 2, 3]
    );
    Ok(())
}

#[test]
fn missing_resource_rejects_candidate_and_source_gets_another_tick() -> LogicResult {
    for stage in [Stage::Startup, Stage::FixedUpdate, Stage::FrameUpdate] {
        let mut app = application()?;
        let (play, target) = rooms(&mut app)?;
        app.add_system(stage, |_: Res<Play>| {});
        app.add_fixed_system_for(play, |mut count: ResMut<Play>| count.0 += 1)?;
        let mut runner = app.build_headless(play)?;
        let old = runner.world_generation();
        let _ = tick(&mut runner, false)?;
        let attempt = tick(&mut runner, true)?;
        let FrameTransition::PreparationFailed {
            target: rejected,
            error:
                CandidateFailure::SystemSetup(SystemSetupError::MissingWorldResource {
                    location,
                    world_name,
                    resource,
                }),
        } = attempt.transition()
        else {
            return Err(format!("unexpected transition: {:?}", attempt.transition()).into());
        };
        assert_eq!(*rejected, target);
        assert_eq!(location.stage, stage);
        assert_eq!(location.world, Some(target));
        assert_eq!(world_name, "results");
        assert_eq!(*resource, std::any::type_name::<Play>());
        assert_eq!(runner.world_generation(), old);
        let _ = tick(&mut runner, false)?;
        assert_eq!(runner.resource::<Play>().ok_or("play was discarded")?.0, 3);
    }
    Ok(())
}

#[test]
fn checked_registration_is_atomic_and_reports_the_conflicting_arguments() -> LogicResult {
    let mut app = application()?;
    let (play, _) = rooms(&mut app)?;
    let (foreign, _) = rooms(&mut application()?)?;
    assert!(matches!(
        app.add_fixed_system_for(foreign, |_: AppRes<String>| {}),
        Err(SystemSetupError::InvalidFactory { .. })
    ));
    let Err(error) = app.try_add_system(Stage::FixedUpdate, |_: FixedInput<i32>| {}) else {
        return Err("mismatched actions were accepted".into());
    };
    assert!(
        matches!(error, SystemSetupError::ActionMismatch { location, expected: "u8", actual: "i32" } if location.index == 1)
    );
    let Err(error) = app.add_fixed_system_for(play, |_: Res<Play>, _: ResMut<Play>| {}) else {
        return Err("resource conflict was accepted".into());
    };
    assert!(
        matches!(error, SystemSetupError::AccessConflict { kind: ParameterKind::WorldResource, location, .. } if location.world == Some(play))
    );
    assert!(error.to_string().contains("single ResMut"));
    assert!(matches!(
        app.add_fixed_system_for(play, |_: AppRes<String>, _: AppResMut<String>| {}),
        Err(SystemSetupError::AccessConflict {
            kind: ParameterKind::ApplicationResource,
            ..
        })
    ));
    assert!(matches!(
        app.add_fixed_system_for(play, |_: EventReader<u8>, _: EventWriter<u8>| {}),
        Err(SystemSetupError::AccessConflict {
            kind: ParameterKind::Event,
            ..
        })
    ));
    assert!(matches!(
        app.add_fixed_system_for(play, |_: Commands, _: Commands| {}),
        Err(SystemSetupError::AccessConflict {
            kind: ParameterKind::Commands,
            ..
        })
    ));
    assert_eq!(app.schedule(Stage::FixedUpdate).len(), 1);
    app.add_fixed_system_for(play, |_: Res<Play>, _: Option<Res<Play>>| {})?;
    let mut runner = app.build_headless(play)?;
    let _ = tick(&mut runner, false)?;
    Ok(())
}

#[test]
fn fluent_registration_rejects_invalid_parameters_before_factory() -> LogicResult {
    for conflict in [false, true] {
        let mut app = application()?;
        let world = app.register_world("never called", |_| panic!("invalid setup ran factory"))?;
        if conflict {
            app.add_frame_system(|_: Option<ResMut<Play>>, _: Res<Play>| {});
        } else {
            app.add_frame_system(|_: FrameInput<i32>| {});
        }
        assert!(matches!(
            app.build_headless(world),
            Err(RunnerBuildError::InitialWorld(
                CandidateFailure::SystemSetup(
                    SystemSetupError::AccessConflict { .. }
                        | SystemSetupError::ActionMismatch { .. }
                )
            ))
        ));
    }
    Ok(())
}

#[test]
fn manually_implemented_resource_without_bevy_storage_is_rejected() -> LogicResult {
    #[derive(Component)]
    struct Manual;
    impl Resource for Manual {}
    let mut app = application()?;
    let camera = ActiveCamera2d::centered(1.)?;
    let world = app.register_world("validation", move |world| {
        world.spawn(camera)?;
        assert!(matches!(
            world.insert_resource(Manual),
            Err(WorldBuildError::Component(
                ComponentApprovalError::MissingResourceMarker { .. }
            ))
        ));
        world.insert_resource(Play(7))?;
        Ok(())
    })?;
    let runner = app.build_headless(world)?;
    assert!(runner.resource::<Manual>().is_none());
    assert_eq!(
        runner
            .resource::<Play>()
            .ok_or("missing derived resource")?
            .0,
        7
    );
    Ok(())
}

#[test]
fn application_resource_errors_identify_the_first_offending_registration() -> LogicResult {
    let mut app = application()?;
    let (play, results) = rooms(&mut app)?;
    app.add_system_for(results, Stage::Startup, || {})?;
    let Err(error) = app.add_system_for(play, Stage::Startup, |_: AppRes<u32>| {}) else {
        return Err("Startup accepted live Application Resources".into());
    };
    let SystemSetupError::StartupApplicationResourceAccess {
        location,
        ref system,
    } = error
    else {
        return Err(error.into());
    };
    assert_eq!(location.stage, Stage::Startup);
    assert_eq!(location.index, 1);
    assert_eq!(location.world, Some(play));
    assert_eq!(location.system, system);
    assert!(error.to_string().contains(&location.to_string()));

    app.add_fixed_system_for(results, |_: AppResMut<u32>| {})?;
    app.add_fixed_system_for(play, |_: AppRes<u32>| {})?;
    let Err(error) = app.build_headless(play) else {
        return Err("missing Application Resource was accepted".into());
    };
    let RunnerBuildError::MissingApplicationResource { location, .. } = error else {
        return Err(error.into());
    };
    assert_eq!(location.stage, Stage::FixedUpdate);
    assert_eq!(location.index, 1);
    assert_eq!(location.world, Some(results));
    assert!(error.to_string().contains(&location.to_string()));
    Ok(())
}

#[test]
fn frame_write_errors_keep_the_original_index_and_actual_candidate() -> LogicResult {
    for camera in [false, true] {
        let mut app = application()?;
        let (play, results) = rooms(&mut app)?;
        app.add_frame_system_for(results, || {})?;
        if camera {
            app.add_frame_system(|_: Query<&mut ActiveCamera2d>| {});
        } else {
            app.add_frame_system(|_: Query<&mut Transform2d>| {});
        }
        let Err(RunnerBuildError::InitialWorld(CandidateFailure::SystemSetup(error))) =
            app.build_headless(play)
        else {
            return Err("expected a FrameUpdate setup error".into());
        };
        let (location, system) = match &error {
            SystemSetupError::FrameTransformWrite { location, system } if !camera => {
                (location, system)
            }
            SystemSetupError::FrameCameraWrite { location, system } if camera => (location, system),
            _ => return Err(error.into()),
        };
        assert_eq!(location.stage, Stage::FrameUpdate);
        assert_eq!(location.index, 1);
        assert_eq!(location.world, Some(play));
        assert_eq!(location.system, system);
        assert!(error.to_string().contains(&location.to_string()));
    }
    Ok(())
}
