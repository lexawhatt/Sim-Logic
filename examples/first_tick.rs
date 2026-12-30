use sim_logic::prelude::*;
use std::time::Duration;

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Action {
    Up,
    Down,
    Left,
    Right,
}

const MOVEMENT: DigitalAxis2d<Action> =
    DigitalAxis2d::new(Action::Left, Action::Right, Action::Down, Action::Up);

#[derive(Component)]
struct Ball;

fn main() -> LogicResult {
    let step = Duration::from_millis(10);
    let mut config = AppConfig::default();
    config.set_time(TimeConfig::new(step, 8)?);
    let mut app = Application::<Action>::new(config)?;
    app.approve_component::<Ball>()?;
    app.bind_wasd_and_arrows(MOVEMENT)?;

    let camera = ActiveCamera2d::centered(32.0)?;
    let circle = CircleVisual::new(1.0, Color::rgb8(68, 144, 255))?;
    let movement = DigitalMovement2d::new(MOVEMENT, 8.0)?;
    let initial = app.register_world("main", move |world| {
        world.spawn(camera)?;
        world.spawn((Ball, circle, movement))?;
        Ok(())
    })?;
    app.add_digital_movement2d_system();

    let mut runner = app.build_headless(initial)?;
    let input = [InputEvent::key(PhysicalKeyCode::KeyD, ButtonState::Pressed)];
    let viewport = LogicalViewport::new(800.0, 600.0)?;
    let report = match runner.advance_frame(FrameRequest::new(step, &input, viewport)) {
        FrameOutcome::Advanced(report) => report,
        FrameOutcome::Rejected(error) => return Err(error.into()),
    };
    assert!(report.failure().is_none(), "{:?}", report.failure());
    assert_eq!(report.fixed_ticks_attempted(), 1);

    let (ball, _) = runner
        .components::<Ball>()
        .next()
        .ok_or("ball is missing")?;
    let position = runner.component::<Transform2d>(ball)?.translation();
    assert!((position.x() - 0.08).abs() < 0.000_001);
    assert_eq!(position.y(), 0.0);
    assert_eq!(
        report.extracted_generation(),
        Some(runner.world_generation())
    );
    println!("One tick: x = {:.2}, y = {:.2}", position.x(), position.y());
    Ok(())
}
