//! Application assembly and the boundary between frame input and fixed simulation.

#[path = "campaign.rs"]
pub mod campaign;
#[cfg(feature = "text")]
#[path = "dashboard.rs"]
mod dashboard;
#[path = "map.rs"]
pub mod map;

use campaign::{CAPITALS, Campaign, PLAYER, Phase};
use map::{Atlas, HEIGHT, TOWNS, WIDTH};
use sim_logic::prelude::*;
use std::time::Duration;

pub const STEP: Duration = Duration::from_millis(50);
pub const TOP: f32 = 72.0;
pub const ASTER: usize = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Action {
    Pick,
    Move,
    Opening,
    Pause,
    Speed(u8),
    Send(u32),
    Recruit,
    Mill,
    Restart,
    Exit,
}

#[derive(Clone, Copy)]
struct Button {
    action: Action,
    x: f32,
    y: f32,
    width: f32,
    height: f32,
}

impl Button {
    const fn new(action: Action, x: f32, y: f32, width: f32, height: f32) -> Self {
        Self {
            action,
            x,
            y,
            width,
            height,
        }
    }

    fn contains(self, x: f32, y: f32) -> bool {
        (self.x..self.x + self.width).contains(&x) && (self.y..self.y + self.height).contains(&y)
    }
}

const BUTTONS: [Button; 10] = [
    Button::new(Action::Pause, 827., 16., 116., 40.),
    Button::new(Action::Speed(1), 974., 16., 48., 40.),
    Button::new(Action::Speed(2), 1028., 16., 48., 40.),
    Button::new(Action::Speed(4), 1082., 16., 48., 40.),
    Button::new(Action::Restart, 1147., 16., 110., 40.),
    Button::new(Action::Send(50), 984., 231., 84., 36.),
    Button::new(Action::Send(75), 1078., 231., 84., 36.),
    Button::new(Action::Send(100), 1172., 231., 84., 36.),
    Button::new(Action::Recruit, 984., 281., 272., 43.),
    Button::new(Action::Mill, 984., 333., 272., 43.),
];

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

    fn hit(pointer: PointerSample, map: &Atlas) -> Option<Target> {
        let layout = Self::new(pointer.viewport());
        let p = pointer.position().to_vec2();
        let x = (p.x() - layout.left) / layout.scale;
        let y = (p.y() - layout.top) / layout.scale;
        if let Some(button) = BUTTONS.iter().find(|b| b.contains(x, y)) {
            return Some(Target::Button(button.action));
        }
        if (0.0..WIDTH as f32).contains(&x) && (TOP..TOP + HEIGHT as f32).contains(&y) {
            return map
                .province_at(x as usize, (y - TOP) as usize)
                .map(Target::Land);
        }
        None
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Target {
    Land(usize),
    Button(Action),
}

fn order(game: &mut Campaign, map: &Atlas, to: usize) {
    let from = game.selected;
    let troops = game.column(from, game.percent);
    game.message = match game.march(map, from, to, game.percent) {
        Ok(()) => format!(
            "{troops} marching from {} to {}.",
            TOWNS[from].0, TOWNS[to].0
        ),
        Err(message) => message.into(),
    };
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
            Action::Pick | Action::Move => {
                match press.pointer().and_then(|p| Layout::hit(p, &map)) {
                    Some(Target::Button(action)) if press.action() == Action::Pick => action,
                    Some(Target::Land(to)) if !game.finished() => {
                        if press.action() == Action::Pick && game.tiles[to].owner == PLAYER {
                            game.selected = to;
                            game.message = format!(
                                "{} selected. Click a neighbor to attack or right-click to transfer.",
                                TOWNS[to].0
                            );
                        } else {
                            order(&mut game, &map, to);
                        }
                        continue;
                    }
                    _ => continue,
                }
            }
            key => key,
        };
        match action {
            Action::Exit => commands.request_exit()?,
            Action::Restart => *game = Campaign::new(&map),
            _ if game.finished() => (),
            Action::Opening => {
                if game.phase == Phase::Ready {
                    game.selected = CAPITALS[PLAYER];
                    order(&mut game, &map, ASTER);
                }
            }
            Action::Pause => {
                game.phase = if game.phase == Phase::Running {
                    Phase::Paused
                } else {
                    Phase::Running
                }
            }
            Action::Speed(rate) => game.speed = rate,
            Action::Send(percent) => game.percent = percent,
            Action::Recruit | Action::Mill => {
                let at = game.selected;
                let mill = action == Action::Mill;
                game.message = match game.buy(PLAYER, at, mill) {
                    Ok(()) if mill => format!(
                        "Mill built in {}. It produces while connected.",
                        TOWNS[at].0
                    ),
                    Ok(()) => format!("Reinforcements joined {}.", TOWNS[at].0),
                    Err(message) => message.into(),
                };
            }
            Action::Pick | Action::Move => unreachable!(),
        }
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
        (PhysicalKeyCode::Enter, Action::Opening),
        (PhysicalKeyCode::Digit1, Action::Speed(1)),
        (PhysicalKeyCode::Digit2, Action::Speed(2)),
        (PhysicalKeyCode::Digit3, Action::Speed(4)),
        (PhysicalKeyCode::KeyQ, Action::Recruit),
        (PhysicalKeyCode::KeyF, Action::Mill),
        (PhysicalKeyCode::KeyR, Action::Restart),
        (PhysicalKeyCode::Escape, Action::Exit),
    ] {
        app.bind_key(key, action)?;
    }
    app.bind_mouse_button(MouseButton::Left, Action::Pick)?;
    app.bind_mouse_button(MouseButton::Right, Action::Move)?;
    app.add_fixed_system(simulate);
    app.add_fallible_frame_system(controls);
    let camera = ActiveCamera2d::centered(1.0)?;
    let map = Atlas::new();
    #[cfg(feature = "text")]
    let display = dashboard::prepare(&mut app, &map)?;
    let world = app.register_world("Meridian coast", move |world| {
        world.spawn(camera)?;
        world.insert_resource(map.clone())?;
        world.insert_resource(Campaign::new(&map))?;
        #[cfg(feature = "text")]
        display.spawn(world)?;
        Ok(())
    })?;
    Ok((app, world))
}
