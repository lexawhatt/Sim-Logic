//! A three-core salvage job in an industrial harbor. See the Breakshift guide.
mod app;
mod model;

#[cfg(feature = "audio")]
#[path = "../shared/feedback.rs"]
mod feedback;
#[cfg(feature = "audio")]
mod sounds;
use sim_logic::prelude::*;

fn main() -> LogicResult {
    let (app, site) = app::build()?;
    #[cfg(feature = "audio")]
    let (app, _playback) = {
        let mut app = app;
        let playback = sounds::connect(&mut app);
        (app, playback)
    };
    println!("Breakshift | Prepare your route and take three cores back to the mint pad.");
    println!("WASD walks. Space jumps. Click to lock the mouse or use arrows to aim.");
    println!("Click or Q drills. Right click or E blasts. F loads a core and starts the alarm.");
    println!(
        "V surveys. H pauses and releases the pointer. R restarts. Tab toggles sandbox. Esc exits."
    );
    app.run_desktop(site, DesktopConfig::new("Breakshift", 960.0, 540.0)?)?;
    Ok(())
}
