//! Sim;Logic glue. Actions belong to fixed ticks, appearance belongs to frames.
#[path = "geometry.rs"]
mod geometry;
#[path = "hud.rs"]
mod hud;
#[path = "site.rs"]
mod site;
#[path = "view.rs"]
pub mod view;

use crate::model::{Job, Phase, Tool};
use sim_logic::prelude::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Action {
    Left,
    Right,
    Away,
    Near,
    Drill,
    Blast,
    Click,
    Pulse,
    Reset,
    Mode,
    Exit,
}

const DRIVE: DigitalAxis2d<Action> =
    DigitalAxis2d::new(Action::Left, Action::Right, Action::Near, Action::Away);

fn simulate(input: FixedInput<Action>, time: FixedTime, mut job: ResMut<Job>) {
    use self::Action::*;
    if input.has_press_occurrence(Mode) {
        let free = job.phase != Phase::Free;
        job.reset(free);
        return;
    }
    if input.has_press_occurrence(Reset) {
        let free = job.phase == Phase::Free;
        job.reset(free);
        return;
    }
    let movement = input.normalized_digital_axis(DRIVE);
    // A click carries the position it had when pressed. A held drill follows
    // the latest pointer after that first tick. Key controls never need a mouse.
    let pressed = |a| input.has_press_occurrence(a) || input.held(a);
    let action = if input.focus_lost() {
        None
    } else if pressed(Pulse) || pressed(Click) {
        let (button, tool) = if pressed(Pulse) {
            (Pulse, Tool::Blast)
        } else {
            (Click, Tool::Drill)
        };
        let cursor = match input.pressed(button).next() {
            Some(edge) => edge.pointer(),
            None => input.pointer(),
        };
        cursor.map(|p| (tool, view::pick(&job.blocks, p)))
    } else if pressed(Blast) || pressed(Drill) {
        let tool = if pressed(Blast) {
            Tool::Blast
        } else {
            Tool::Drill
        };
        job.nearest().map(|index| (tool, Some(index)))
    } else {
        None
    };
    job.tick(
        time.seconds_f32(),
        Vec2::new(movement.x(), -movement.y()),
        action,
    );
}

fn exit(input: FrameInput<Action>, mut commands: Commands) -> LogicResult {
    if input.has_press_occurrence(Action::Exit) {
        commands.request_exit()?;
    }
    Ok(())
}

pub fn build() -> LogicResult<(Application<Action>, WorldFactoryId)> {
    let mut config = AppConfig::default();
    config.set_render_limits(
        RenderLimits::default()
            .with_max_screen_texts(16)
            .with_max_screen_text_bytes(2048)
            .with_max_screen_text_glyphs(1024)
            .with_frame_limits(FrameLimits::new(
                128,
                512,
                60_000,
                16 * 1024 * 1024,
                128 * 1024 * 1024,
                512,
            )),
    );
    config.set_three_d_render_limits(
        ThreeDRenderLimits::new(0, 65_536, 8_388_608).with_mesh_limits(256, 32 * 1024 * 1024),
    );
    config.set_text_limits(TextLimits::new(3, hud::FONT.len() * 3));
    let mut app = Application::new(config)?;
    app.approve_components::<(view::Part, hud::Panel, hud::Label)>()?;
    app.bind_wasd_and_arrows(DRIVE)?;
    for (key, action) in [
        (PhysicalKeyCode::Space, Action::Drill),
        (PhysicalKeyCode::KeyE, Action::Blast),
        (PhysicalKeyCode::KeyR, Action::Reset),
        (PhysicalKeyCode::Tab, Action::Mode),
        (PhysicalKeyCode::Escape, Action::Exit),
    ] {
        app.bind_key(key, action)?;
    }
    app.bind_mouse_button(MouseButton::Left, Action::Click)?;
    app.bind_mouse_button(MouseButton::Right, Action::Pulse)?;
    app.add_fixed_system(simulate);
    app.add_fallible_frame_system(exit);
    app.add_fallible_frame_system(view::project);
    app.add_fallible_frame_system(hud::refresh);

    let job = Job::new();
    let display = hud::Display::new(&mut app)?;
    let meshes = view::prepare(&job)?;
    let camera = ActiveCamera2d::centered(1.0)?;
    let view = view::camera(LogicalViewport::new(960.0, 540.0)?)?;
    let yard = app.register_world("breakshift", move |world| {
        world.insert_resource(job.clone())?;
        world.insert_resource(view)?;
        world.spawn(camera)?;
        for (part, mesh) in &meshes {
            world.spawn((*part, mesh.clone()))?;
        }
        display.spawn(world)
    })?;
    Ok((app, yard))
}
