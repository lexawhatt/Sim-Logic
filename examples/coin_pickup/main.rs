//! Firefly Grove. The same game runs under tests/coin_pickup.rs.
mod game;

use sim_logic::prelude::*;

fn main() -> LogicResult {
    let (app, grove) = game::build_application_with_time(TimeConfig::default())?;
    let window = DesktopConfig::new("Firefly Grove", 960., 540.)?;
    println!("Collect all nine coins. WASD or arrows move, R restarts, Escape exits.");
    app.run_desktop_with_pass(grove, window, |snapshot, pass| {
        // Keep the whole 32 by 18 board visible when the window changes size.
        let zoom = (snapshot.viewport.width() / 32.).min(snapshot.viewport.height() / 18.);
        pass.set_camera(Camera2d::new(Vec2::ZERO, zoom)?);
        Ok(())
    })?;
    Ok(())
}
