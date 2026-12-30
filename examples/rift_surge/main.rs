//! Rift Surge — an original three-wave first-person arena.
mod app;
mod combat;
#[cfg(feature = "audio")]
#[path = "../shared/feedback.rs"]
mod feedback;
#[cfg(feature = "audio")]
mod sounds;
use sim_logic::prelude::*;

fn main() -> LogicResult {
    let (app, initial) = app::build()?;
    #[cfg(feature = "audio")]
    let (app, _playback) = {
        let mut app = app;
        let playback = sounds::connect(&mut app);
        (app, playback)
    };
    println!("WASD to move and air-strafe. Hold Space to chain jumps. Mouse or arrows to aim.");
    println!("Left mouse or F fires the cannon. Right mouse or G launches rockets. R reloads.");
    println!("P pauses and releases the pointer. Enter restarts. Esc exits.");
    app.run_desktop(initial, DesktopConfig::new("Rift Surge", 960., 540.)?)?;
    Ok(())
}
