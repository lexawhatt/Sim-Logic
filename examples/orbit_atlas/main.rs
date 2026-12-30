//! Orbit Atlas. An original, self-contained space survey game.
mod atlas;
mod game;
mod hud;
mod scene;
use sim_logic::prelude::*;

fn main() -> LogicResult {
    let (app, start) = scene::build()?;
    println!(
        "Orbit Atlas | Chart nine worlds. A/D turn, W thrust, S brake, Tab target, F autopilot."
    );
    println!("Hold Space to survey at low speed, J jumps, R restarts, Esc exits.");
    app.run_desktop_with_pass(
        start,
        DesktopConfig::new("Orbit Atlas", 960., 540.)?,
        |snapshot, pass| {
            pass.set_camera(Camera2d::new(Vec2::ZERO, hud::scale(snapshot.viewport))?);
            Ok(())
        },
    )?;
    Ok(())
}
