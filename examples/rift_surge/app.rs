//! Fixed input owns combat. Frame input owns pointer capture and window controls.
use crate::combat::{self, Intent, Match, Phase};
use sim_logic::prelude::*;

#[path = "geometry.rs"]
mod geometry;
#[path = "hud.rs"]
mod hud;
#[path = "models.rs"]
mod models;
#[path = "scene.rs"]
mod scene;
#[path = "station.rs"]
mod station;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Control {
    Forward,
    Back,
    Left,
    Right,
    AimLeft,
    AimRight,
    AimUp,
    AimDown,
    Shoot,
    Click,
    Jump,
    Rocket,
    AltClick,
    Reload,
    Pause,
    Restart,
    Exit,
}
use Control::*;
const WALK: DigitalAxis2d<Control> = DigitalAxis2d::new(Left, Right, Back, Forward);
const LOOK: DigitalAxis2d<Control> = DigitalAxis2d::new(AimLeft, AimRight, AimDown, AimUp);

fn update(mut game: ResMut<Match>, input: FixedInput<Control>, time: FixedTime) {
    if input.focus_lost() {
        return;
    }
    let dt = time.seconds_f32();
    let fire = [Click, Shoot]
        .into_iter()
        .any(|a| input.held(a) || input.has_press_occurrence(a));
    let intent = Intent {
        movement: input.normalized_digital_axis(WALK),
        look: input.digital_axis(LOOK) * (dt * 2.15),
        fire,
        jump: input.held(Jump) || input.has_press_occurrence(Jump),
        rocket: [Rocket, AltClick]
            .into_iter()
            .any(|a| input.held(a) || input.has_press_occurrence(a)),
        reload: input.has_press_occurrence(Reload),
    };
    game.step(intent, dt);
}

fn controls(
    mut game: ResMut<Match>,
    mut capture: AppResMut<PointerCapture>,
    input: FrameInput<Control>,
    mut commands: Commands,
) -> LogicResult {
    if input.has_press_occurrence(Exit) {
        capture.release();
        commands.request_exit()?;
        return Ok(());
    }
    if input.has_press_occurrence(Restart) {
        *game = Match::default();
        capture.release();
        return Ok(());
    }
    if input.focus_lost() {
        capture.release();
        if game.phase == Phase::Live {
            game.paused = true;
        }
        return Ok(());
    }
    if matches!(game.phase, Phase::Cleared | Phase::Down) {
        if capture.requested() {
            capture.release();
        }
        return Ok(());
    }
    if input.has_press_occurrence(Pause) {
        game.paused = !game.paused;
        capture.release();
        return Ok(());
    }
    if !game.paused {
        if (input.has_press_occurrence(Click) || input.has_press_occurrence(AltClick))
            && !capture.is_captured()
        {
            capture.request_lock();
        } else if capture.is_captured() {
            let d = input.relative_motion();
            game.look(Vec2::new(d.x() as f32 * 0.0026, -d.y() as f32 * 0.0026));
        }
    }
    Ok(())
}

pub fn build() -> LogicResult<(Application<Control>, WorldFactoryId)> {
    let mut config = AppConfig::default();
    config.set_time(TimeConfig::new(
        std::time::Duration::from_nanos(8_333_333),
        16,
    )?);
    // Set the full frame limits first, then extend them with the mesh budget.
    hud::limits(&mut config);
    config.set_three_d_render_limits(
        ThreeDRenderLimits::new(0, 100_000, 8_388_608).with_mesh_limits(64, 32 << 20),
    );
    let mut app = Application::new(config)?;
    app.register_app_resource(PointerCapture::default())?;
    app.approve_components::<(scene::Part, hud::Bar, hud::Glow, hud::Label, hud::Streak)>()?;
    app.bind_wasd(WALK)?;
    app.bind_arrows(LOOK)?;
    for (key, action) in [
        (PhysicalKeyCode::KeyF, Shoot),
        (PhysicalKeyCode::Space, Jump),
        (PhysicalKeyCode::KeyG, Rocket),
        (PhysicalKeyCode::KeyR, Reload),
        (PhysicalKeyCode::KeyP, Pause),
        (PhysicalKeyCode::Enter, Restart),
        (PhysicalKeyCode::Escape, Exit),
    ] {
        app.bind_key(key, action)?;
    }
    app.bind_mouse_button(MouseButton::Left, Click)?;
    app.bind_mouse_button(MouseButton::Right, AltClick)?;
    let shop = scene::Station::new()?;
    let hud = hud::Hud::new(&mut app)?;
    let initial = app.register_world("Aperture Foundry", move |world| {
        world.insert_resource(Match::default())?;
        shop.spawn(world)?;
        hud.spawn(world)
    })?;
    app.add_fixed_system(update);
    app.add_fallible_frame_system(controls);
    app.add_fallible_frame_system(scene::animate);
    app.add_fallible_frame_system(hud::update);
    Ok((app, initial))
}
