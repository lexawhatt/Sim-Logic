//! Rift Surge — an original three-wave first-person arena.
mod app;
mod combat;
use sim_logic::prelude::*;

fn main() -> LogicResult {
    let (app, initial) = app::build()?;
    println!("WASD move, click to capture and fire, arrows aim, F fires, Space dashes, R reloads.");
    println!("P pauses and releases the pointer. Enter restarts. Esc exits.");
    app.run_desktop(initial, DesktopConfig::new("Rift Surge", 960., 540.)?)?;
    Ok(())
}
