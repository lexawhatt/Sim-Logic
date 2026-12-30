//! Orbit Atlas. Free flight through a fictional stellar catalogue.
mod atlas;
#[cfg(feature = "audio")]
#[path = "../shared/feedback.rs"]
mod feedback;
mod game;
mod hud;
mod scene;
#[cfg(feature = "audio")]
mod sounds;
use sim_logic::prelude::*;

fn main() -> LogicResult {
    let (app, start) = scene::build()?;
    #[cfg(feature = "audio")]
    let (app, _playback) = {
        let mut app = app;
        let playback = sounds::connect(&mut app);
        (app, playback)
    };
    println!(
        "Orbit Atlas | WASD fly, Q/E down/up, right drag or arrows look. Click or Tab selects."
    );
    println!(
        "G approaches, O orbits, C centers, 1/2/3 select stars. Wheel or +/- speed, Z/X zoom."
    );
    println!("H hides the instruments. R resets the observer. Esc exits.");
    app.run_desktop(start, DesktopConfig::new("Orbit Atlas", 960., 540.)?)?;
    Ok(())
}
