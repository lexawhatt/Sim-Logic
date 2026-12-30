use sim_logic::prelude::*;

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Action {
    Left,
    Right,
    Down,
    Up,
}

const AXIS: DigitalAxis2d<Action> =
    DigitalAxis2d::new(Action::Left, Action::Right, Action::Down, Action::Up);
const SPEED: f32 = 4.0;

fn main() -> LogicResult {
    let mut app = Application::new(AppConfig::default())?;
    app.bind_wasd_and_arrows(AXIS)?;
    app.add_digital_movement2d_system();

    let ink = Color::rgb8(19, 17, 34);
    let sky = WorldBackground::new(ink)?;
    let camera = ActiveCamera2d::centered(48.0)?;
    let goal = Transform2d::from_xy(4.0, 0.0)?;
    let mut rim = CircleVisual::new(1.15, Color::rgb8(250, 199, 95))?;
    let hole = CircleVisual::new(1.05, ink)?;
    let mut orb = CircleVisual::new(0.85, Color::rgb8(179, 152, 255))?;
    rim.set_layer(Layer::new(-1));
    orb.set_layer(Layer::new(1));
    let movement = DigitalMovement2d::new(AXIS, SPEED)?;

    let room = app.register_world("practice", move |world| {
        world.insert_resource(sky)?;
        world.spawn(camera)?;
        world.spawn((goal, rim))?;
        world.spawn((goal, hole))?;
        world.spawn((orb, movement))?;
        Ok(())
    })?;

    app.run_desktop(room, DesktopConfig::new("First light", 960.0, 540.0)?)?;
    Ok(())
}
