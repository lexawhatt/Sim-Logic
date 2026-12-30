//! A three-core salvage job in an industrial harbor. See the Breakshift guide.
mod app;
mod model;

use sim_logic::prelude::*;

fn main() -> LogicResult {
    let (app, site) = app::build()?;
    println!("Breakshift | Drop the three pink cores and return to the mint pad.");
    println!("WASD or arrows drive. Click or Space drills. Right click or E blasts.");
    println!("R restarts. Tab switches between the job and free demolition. Esc exits.");
    app.run_desktop(site, DesktopConfig::new("Breakshift", 960.0, 540.0)?)?;
    Ok(())
}
