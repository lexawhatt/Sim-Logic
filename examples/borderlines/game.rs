//! Fixed pulses grow the coast. Pointer commands still work with the clock paused.
#[path = "campaign.rs"]
pub mod campaign;
#[cfg(feature = "text")]
#[path = "dashboard.rs"]
mod dashboard;
#[path = "map.rs"]
pub mod map;

use campaign::{Campaign, PLAYER, Phase};
use map::{Atlas, HEIGHT, WIDTH, index};
use sim_logic::prelude::*;
use std::time::Duration;

pub const STEP: Duration = Duration::from_millis(50);
pub const CELL: f32 = 5.;
pub const EAST: usize = index(129, 59);
const SLIDER: f32 = 335.;
const TRACK: f32 = 345.;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Action {
    Pick,
    Recall,
    Expand,
    Pause,
    Send(u32),
    Restart,
    Exit,
}

#[derive(Clone, Copy)]
struct Layout {
    scale: f32,
    left: f32,
    top: f32,
}
impl Layout {
    fn new(view: LogicalViewport) -> Self {
        let scale = (view.width() / 1280.).min(view.height() / 720.);
        Self {
            scale,
            left: (view.width() - 1280. * scale) * 0.5,
            top: (view.height() - 720. * scale) * 0.5,
        }
    }

    fn pointer(p: PointerSample) -> (f32, f32) {
        let layout = Self::new(p.viewport());
        let v = p.position().to_vec2();
        (
            (v.x() - layout.left) / layout.scale,
            (v.y() - layout.top) / layout.scale,
        )
    }
}

fn fraction(x: f32) -> u32 {
    (((x - SLIDER) / TRACK * 20.).round().clamp(1., 19.) * 5.) as u32
}

fn controls(
    input: FrameInput<Action>,
    map: Res<Atlas>,
    mut game: ResMut<Campaign>,
    mut commands: Commands,
) -> LogicResult {
    for press in input
        .edges()
        .filter(|edge| edge.state() == ButtonState::Pressed)
    {
        let action = match press.action() {
            Action::Pick => {
                let Some((x, y)) = press.pointer().map(Layout::pointer) else {
                    continue;
                };
                if (647.0..718.).contains(&y) && (1165.0..1270.).contains(&x) {
                    Action::Restart
                } else if (647.0..718.).contains(&y) && (1040.0..1160.).contains(&x) {
                    Action::Pause
                } else if (646.0..718.).contains(&y)
                    && (SLIDER - 18.0..SLIDER + TRACK + 18.).contains(&x)
                {
                    game.dragging = true;
                    Action::Send(fraction(x))
                } else if (0.0..WIDTH as f32 * CELL).contains(&x)
                    && (0.0..HEIGHT as f32 * CELL).contains(&y)
                    && !game.finished()
                {
                    let p = index((x / CELL) as usize, (y / CELL) as usize);
                    let percent = game.percent;
                    game.send(PLAYER, p, percent);
                    continue;
                } else {
                    continue;
                }
            }
            key => key,
        };
        match action {
            Action::Exit => commands.request_exit()?,
            Action::Restart => *game = Campaign::new(&map),
            _ if game.finished() => (),
            Action::Pause => {
                game.phase = if game.phase == Phase::Running {
                    Phase::Paused
                } else {
                    Phase::Running
                }
            }
            Action::Expand => {
                let percent = game.percent;
                if game.phase == Phase::Ready {
                    game.send(PLAYER, EAST, percent);
                }
            }
            Action::Send(p) => game.percent = p,
            Action::Recall => {
                game.recall(PLAYER);
                game.message = "Unused troops returned.";
            }
            Action::Pick => unreachable!(),
        }
    }
    if !input.held(Action::Pick) {
        game.dragging = false;
    }
    if game.dragging
        && !game.finished()
        && let Some((x, _)) = input.pointer().map(Layout::pointer)
    {
        game.percent = fraction(x);
    }
    Ok(())
}
fn simulate(map: Res<Atlas>, mut game: ResMut<Campaign>) {
    if game.phase == Phase::Running {
        game.advance(&map);
    }
}

pub fn build() -> LogicResult<(Application<Action>, WorldFactoryId)> {
    let mut config = AppConfig::default();
    config.set_time(TimeConfig::new(STEP, 8)?);
    #[cfg(feature = "text")]
    dashboard::configure(&mut config);
    let mut app = Application::<Action>::new(config)?;
    for (key, action) in [
        (PhysicalKeyCode::Space, Action::Pause),
        (PhysicalKeyCode::Enter, Action::Expand),
        (PhysicalKeyCode::Digit1, Action::Send(20)),
        (PhysicalKeyCode::Digit2, Action::Send(40)),
        (PhysicalKeyCode::Digit3, Action::Send(60)),
        (PhysicalKeyCode::Digit4, Action::Send(80)),
        (PhysicalKeyCode::KeyR, Action::Restart),
        (PhysicalKeyCode::Escape, Action::Exit),
    ] {
        app.bind_key(key, action)?;
    }
    app.bind_mouse_button(MouseButton::Left, Action::Pick)?;
    app.bind_mouse_button(MouseButton::Right, Action::Recall)?;
    app.add_fixed_system(simulate);
    app.add_fallible_frame_system(controls);
    let camera = ActiveCamera2d::centered(1.)?;
    let map = Atlas::new();
    #[cfg(feature = "text")]
    let display = dashboard::prepare(&mut app, &map)?;
    let coast = app.register_world("Meridian coast", move |world| {
        world.spawn(camera)?;
        world.insert_resource(map.clone())?;
        world.insert_resource(Campaign::new(&map))?;
        #[cfg(feature = "text")]
        display.spawn(world)?;
        Ok(())
    })?;
    Ok((app, coast))
}
