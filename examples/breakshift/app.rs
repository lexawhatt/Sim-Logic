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
    Survey,
    Help,
    Jump,
    AimLeft,
    AimRight,
    AimUp,
    AimDown,
    Take,
    Pulse,
    Reset,
    Mode,
    Exit,
}

const DRIVE: DigitalAxis2d<Action> =
    DigitalAxis2d::new(Action::Left, Action::Right, Action::Near, Action::Away);

const LOOK: DigitalAxis2d<Action> = DigitalAxis2d::new(
    Action::AimLeft,
    Action::AimRight,
    Action::AimDown,
    Action::AimUp,
);

fn simulate(input: FixedInput<Action>, time: FixedTime, mut job: ResMut<Job>) {
    use self::Action::*;
    if input.focus_lost() {
        return;
    }
    if input.has_press_occurrence(Mode) || input.has_press_occurrence(Reset) {
        let free = (job.phase == Phase::Free) != input.has_press_occurrence(Mode);
        job.reset(free);
        return;
    }
    if input.has_press_occurrence(Help) {
        job.guide = !job.guide;
        return;
    }
    if job.guide || job.finished() {
        return;
    }
    if input.has_press_occurrence(Survey) {
        job.survey = !job.survey;
        return;
    }
    if job.survey {
        return;
    }
    if input.has_press_occurrence(Take) {
        job.take();
    }
    if input.has_press_occurrence(Jump) {
        job.jump();
    }
    let dt = time.seconds_f32();
    job.look(input.digital_axis(LOOK) * (1.6 * dt));
    let direction = job.walk_direction(input.normalized_digital_axis(DRIVE));
    let pressed = |a| input.has_press_occurrence(a) || input.held(a);
    let action = if pressed(Pulse) || pressed(Blast) {
        Some(Tool::Blast)
    } else if pressed(Click) || pressed(Drill) {
        Some(Tool::Drill)
    } else {
        None
    };
    job.tick(dt, direction, action);
}

fn controls(
    input: FrameInput<Action>,
    mut job: ResMut<Job>,
    mut capture: AppResMut<PointerCapture>,
    mut commands: Commands,
) -> LogicResult {
    if input.has_press_occurrence(Action::Exit) {
        capture.release();
        commands.request_exit()?;
        return Ok(());
    }
    if input.focus_lost() {
        // Some desktops deliver an inactive event during window creation.
        // Only the timed escape needs an automatic pause.
        capture.release();
        if job.phase == Phase::Alarm && !job.survey {
            job.guide = true;
        }
        return Ok(());
    }
    if job.guide || job.survey || job.finished() {
        if capture.requested() {
            capture.release();
        }
        return Ok(());
    }
    if capture.is_captured() {
        let delta = input.relative_motion();
        job.look(Vec2::new(
            delta.x() as f32 * 0.0025,
            -delta.y() as f32 * 0.0025,
        ));
    } else if input.has_press_occurrence(Action::Click) || input.has_press_occurrence(Action::Pulse)
    {
        capture.request_lock();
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
        ThreeDRenderLimits::new(0, 110_000, 8_388_608).with_mesh_limits(256, 32 * 1024 * 1024),
    );
    config.set_text_limits(TextLimits::new(3, hud::FONT.len() * 3));
    let mut app = Application::new(config)?;
    app.approve_components::<(view::Part, hud::Panel, hud::Label)>()?;
    app.register_app_resource(PointerCapture::default())?;
    app.bind_wasd(DRIVE)?;
    app.bind_arrows(LOOK)?;
    for (key, action) in [
        (PhysicalKeyCode::Space, Action::Jump),
        (PhysicalKeyCode::KeyQ, Action::Drill),
        (PhysicalKeyCode::KeyE, Action::Blast),
        (PhysicalKeyCode::KeyV, Action::Survey),
        (PhysicalKeyCode::KeyH, Action::Help),
        (PhysicalKeyCode::KeyF, Action::Take),
        (PhysicalKeyCode::KeyR, Action::Reset),
        (PhysicalKeyCode::Tab, Action::Mode),
        (PhysicalKeyCode::Escape, Action::Exit),
    ] {
        app.bind_key(key, action)?;
    }
    app.bind_mouse_button(MouseButton::Left, Action::Click)?;
    app.bind_mouse_button(MouseButton::Right, Action::Pulse)?;
    app.add_fixed_system(simulate);
    app.add_fallible_frame_system(controls);
    app.add_fallible_frame_system(view::project);
    app.add_fallible_frame_system(hud::refresh);

    let job = Job::new();
    let display = hud::Display::new(&mut app)?;
    let meshes = view::prepare(&job)?;
    let camera = ActiveCamera2d::centered(1.0)?;
    let view = view::camera(LogicalViewport::new(960.0, 540.0)?, &job)?;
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
