//! Borderlines. Run with `cargo run --locked --features text --example borderlines`.

#[cfg(feature = "audio")]
#[path = "../shared/feedback.rs"]
mod feedback;
mod game;
#[cfg(feature = "audio")]
mod sounds;
use sim_logic::prelude::*;

fn main() -> LogicResult {
    let (app, coast) = game::build()?;
    #[cfg(feature = "audio")]
    let (app, _playback) = {
        let mut app = app;
        let playback = sounds::connect(&mut app);
        (app, playback)
    };
    let window = DesktopConfig::new("Borderlines - The Meridian Coast", 1280., 720.)?;
    println!(
        "Grow your teal territory to 55% of the coast. Click pale land or press Enter. Space pauses, R restarts, Esc exits."
    );
    app.run_desktop(coast, window)?;
    Ok(())
}
