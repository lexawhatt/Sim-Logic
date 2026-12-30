//! Borderlines. Run with `cargo run --locked --features text --example borderlines`.

mod game;
use sim_logic::prelude::*;

fn main() -> LogicResult {
    let (app, coast) = game::build()?;
    let window = DesktopConfig::new("Borderlines - The Meridian Coast", 1280., 720.)?;
    println!("Lead teal Veyra. Click Aster to take its mill. Space pauses, R restarts, Esc exits.");
    app.run_desktop(coast, window)?;
    Ok(())
}
