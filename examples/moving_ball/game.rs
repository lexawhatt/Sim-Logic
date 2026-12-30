//! The desktop lesson and its headless test share these rules.

#[path = "scenery.rs"]
mod scenery;

use scenery::Sky;
use sim_logic::prelude::*;
use std::time::Duration;

pub const SIZE: Vec2 = Vec2::new(30.0, 16.875);
pub const STEP: Duration = Duration::from_millis(10);
const SPEED: f32 = 8.0;

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub enum Control {
    Left,
    Right,
    Down,
    Up,
    Switch,
    Pause,
    Exit,
}

#[derive(Component)]
pub struct Ball;

pub fn build() -> LogicResult<(Application<Control>, WorldFactoryId)> {
    let mut config = AppConfig::default();
    config.set_time(TimeConfig::new(STEP, 8)?);
    config.set_render_limits(scenery::limits());
    let mut app = Application::new(config)?;
    app.approve_component::<Ball>()?;

    let arrows = DigitalAxis2d::new(Control::Left, Control::Right, Control::Down, Control::Up);
    app.bind_wasd_and_arrows(arrows)?;
    app.bind_key(PhysicalKeyCode::Space, Control::Pause)?;
    app.bind_key(PhysicalKeyCode::Enter, Control::Switch)?;
    app.bind_key(PhysicalKeyCode::Escape, Control::Exit)?;

    let movement = DigitalMovement2d::new(arrows, SPEED)?;
    let blue = add_world(&mut app, "blue", Sky::Dusk, 0.0, movement)?;
    let orange = add_world(&mut app, "orange", Sky::Afterglow, 3.0, movement)?;

    app.add_digital_movement2d_system();
    app.add_fallible_fixed_system(stay_on_screen);
    // Only the route out of the active World runs on each fixed tick.
    for (from, to) in [(blue, orange), (orange, blue)] {
        app.add_fallible_fixed_system_for(
            from,
            move |input: FixedInput<Control>, mut commands: Commands| -> LogicResult {
                for press in input.pressed(Control::Switch) {
                    commands.replace_world(press.intent(), to)?;
                }
                Ok(())
            },
        )?;
    }
    app.add_fallible_frame_system(pause_and_exit);
    Ok((app, blue))
}

fn add_world(
    app: &mut Application<Control>,
    name: &str,
    sky: Sky,
    start_x: f32,
    movement: DigitalMovement2d<Control>,
) -> LogicResult<WorldFactoryId> {
    let camera = ActiveCamera2d::centered(32.0)?;
    let start = Transform2d::from_xy(start_x, 0.0)?;
    let (landscape, orb) = scenery::sprites(app, sky)?;
    Ok(app.register_world(name, move |world| {
        world.spawn(camera)?;
        world.spawn((Transform2d::default(), landscape))?;
        world.spawn((Ball, start, orb, movement))?;
        Ok(())
    })?)
}

fn stay_on_screen(mut ball: Single<&mut Transform2d, With<Ball>>) -> LogicResult {
    let p = ball.translation();
    let inside = Vec2::new(p.x().clamp(-14.0, 14.0), p.y().clamp(-7.5, 7.5));
    if inside != p {
        ball.set_translation(inside)?;
    }
    Ok(())
}

// FrameUpdate still runs when fixed movement is paused.
fn pause_and_exit(
    input: FrameInput<Control>,
    time: FrameTime,
    mut ball: Single<&mut WorldSpriteVisual, With<Ball>>,
    mut commands: Commands,
) -> LogicResult {
    if input.has_press_occurrence(Control::Pause) {
        let paused = !time.is_paused();
        commands.set_paused(paused)?;
        scenery::show_pause(&mut ball, paused)?;
    }
    if input.has_press_occurrence(Control::Exit) {
        commands.request_exit()?;
    }
    Ok(())
}
