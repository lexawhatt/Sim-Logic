//! Transfer a score between two Worlds, then inspect the next frame.
//! Run with `cargo run --locked --no-default-features --example two_worlds`.

use sim_logic::prelude::*;
use std::time::Duration;

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Action {
    Point,
    Finish,
}

#[derive(Resource)]
struct Play;

#[derive(Resource, Default)]
struct Results {
    shown: Option<u32>,
}

#[derive(Default)]
struct Score(u32);

#[derive(Clone, Copy)]
struct Point;

fn collect(input: FixedInput<Action>, mut out: EventWriter<Point>) -> LogicResult {
    for _ in input.pressed(Action::Point) {
        out.send(Point)?;
    }
    Ok(())
}

fn count(events: EventReader<Point>, mut score: AppResMut<Score>) {
    for _ in &events {
        score.0 += 1;
    }
}

fn show(score: AppRes<Score>, mut results: ResMut<Results>) {
    results.shown = Some(score.0);
}

fn main() -> LogicResult {
    let step = Duration::from_millis(10);
    let mut config = AppConfig::default();
    config.set_time(TimeConfig::new(step, 4)?);
    let mut app = Application::<Action>::new(config)?;
    app.register_app_resource(Score::default())?;
    app.bind_key(PhysicalKeyCode::Space, Action::Point)?;
    app.bind_key(PhysicalKeyCode::Enter, Action::Finish)?;
    let camera = ActiveCamera2d::centered(12.)?;
    let end = app.register_world("results", move |world| {
        world.spawn(camera)?;
        world.insert_resource(Results::default())?;
        Ok(())
    })?;
    let start = app.register_world("play", move |world| {
        world.spawn(camera)?;
        world.insert_resource(Play)?;
        world.insert_resource(WorldReplacementOnPress::new(Action::Finish, end))?;
        Ok(())
    })?;
    // Event readers see what earlier systems wrote in this stage.
    app.add_fallible_fixed_system_for(start, collect)?;
    app.add_fixed_system_for(start, count)?;
    app.add_world_replacement_on_press_system();
    // Only this World has a Results resource.
    app.add_frame_system_for(end, show)?;

    let mut runner = app.build_headless(start)?;
    let generation = runner.world_generation();
    let viewport = LogicalViewport::new(800., 600.)?;
    let frames: [&[InputEvent]; 3] = [
        &[InputEvent::key(
            PhysicalKeyCode::Space,
            ButtonState::Pressed,
        )],
        &[
            InputEvent::key(PhysicalKeyCode::Space, ButtonState::Released),
            InputEvent::key(PhysicalKeyCode::Enter, ButtonState::Pressed),
        ],
        &[InputEvent::key(
            PhysicalKeyCode::Enter,
            ButtonState::Released,
        )],
    ];
    for (index, keys) in frames.into_iter().enumerate() {
        let (outcome, snapshot) =
            runner.advance_frame_with_snapshot(FrameRequest::new(step, keys, viewport));
        let report = match outcome {
            FrameOutcome::Rejected(err) => return Err(err.into()),
            FrameOutcome::Advanced(report) => report,
        };
        assert!(report.failure().is_none(), "{:?}", report.failure());
        assert_eq!(report.fixed_ticks_attempted(), 1);
        assert!(snapshot.is_some());
        assert_eq!(
            report.extracted_generation(),
            Some(runner.world_generation())
        );
        match (index, report.transition()) {
            (1, FrameTransition::Committed { target, .. }) if *target == end => (),
            (0 | 2, FrameTransition::None) => (),
            _ => panic!("unexpected transition: {:?}", report.transition()),
        }
        let points = runner.app_resource::<Score>().ok_or("missing score")?.0;
        let play = runner.resource::<Play>().is_some();
        let shown = runner.resource::<Results>().and_then(|r| r.shown);
        assert_eq!(points, 1);
        assert_eq!(play, index == 0);
        assert_eq!(runner.world_generation() == generation, play);
        assert_eq!(runner.resource::<Results>().is_some(), !play);
        // The transition from FixedUpdate skips FrameUpdate on frame 2.
        assert_eq!(shown, (index == 2).then_some(1));
        println!(
            "frame={} play={play} score={points} shown={shown:?}",
            index + 1
        );
    }
    Ok(())
}
