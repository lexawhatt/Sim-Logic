mod game;

use sim_logic::prelude::*;

fn main() -> LogicResult {
    let (app, world) = if std::env::args().any(|arg| arg == "--practice") {
        println!("Practice room. Try a diagonal step into a wall.");
        game::build_application_with_time(TimeConfig::default())?
    } else {
        println!("Sun Court. Guide the blue traveler to the golden sun.");
        game::build_application()?
    };
    println!("WASD or arrows to move. R to restart. Escape to exit.");
    let window = DesktopConfig::new("Sun Court", 960.0, 540.0)?;
    app.run_desktop_with_pass(world, window, |snapshot, pass| {
        // Fit the whole courtyard while leaving the collision map unchanged.
        let scale = (snapshot.viewport.width() / 960.0).min(snapshot.viewport.height() / 540.0);
        let camera = snapshot.frame.camera();
        pass.set_camera(Camera2d::new(camera.center(), camera.zoom() * scale)?);
        Ok(())
    })?;
    Ok(())
}
