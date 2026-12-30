//! Follow the orbit, then press R to start a manual experiment at rest.
mod game;
mod plot;

use sim_logic::prelude::*;

fn main() -> LogicResult {
    let (app, initial) = game::build_application()?;
    println!("WASD / arrows to accelerate, R to rest, Space for orbit, P to pause, Esc to exit.");
    app.run_desktop_with_pass(
        initial,
        DesktopConfig::new("Motion Vectors", 960., 540.)?,
        plot::draw,
    )?;
    Ok(())
}
