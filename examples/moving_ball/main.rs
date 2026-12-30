//! Orbital Crossing. Run with `cargo run --locked --example moving_ball`.

mod game;

use sim_logic::prelude::*;

fn main() -> LogicResult {
    let (app, blue) = game::build()?;
    let window = DesktopConfig::new("Orbital Crossing", 960.0, 540.0)?;
    println!("WASD or arrows move. Space pauses or resumes. Enter switches Worlds. Esc exits.");
    let report = app.run_desktop_with_pass(blue, window, |snapshot, pass| {
        // Resizing changes the view while movement stays in world units.
        let zoom = (snapshot.viewport.width() / game::SIZE.x())
            .min(snapshot.viewport.height() / game::SIZE.y());
        pass.set_camera(Camera2d::new(Vec2::ZERO, zoom)?);
        Ok(())
    })?;
    println!("World switches: {}", report.committed_transitions());
    Ok(())
}
