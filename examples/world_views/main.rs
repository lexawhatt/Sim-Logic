//! Two secondary views, one primary camera and one screen HUD.
mod game;
use game::Editor;
use sim_logic::{
    desktop::{ImageVertex2d, LogicalViewportRegion},
    prelude::*,
};

fn main() -> LogicResult {
    let smoke = std::env::args().any(|a| a == "--smoke");
    let (app, initial) = game::build(smoke)?;
    let mut last = None;
    let report = app.run_desktop_with_pass(
        initial,
        DesktopConfig::new("Logic world views", 960., 540.)?,
        move |snapshot, pass| {
            let state = snapshot
                .runner
                .app_resource::<Editor>()
                .ok_or("missing editor")?;
            let view = state.camera.unwrap_or(snapshot.frame.camera());
            pass.set_camera(view);
            let size = snapshot.physical_size;
            let generation = snapshot.frame.world_generation();
            if snapshot.runner.world_generation() != generation {
                return Err("stale generation".into());
            }
            if last != Some((size, generation)) {
                println!(
                    "snapshot size={size:?} scale={} world={} ticks={} generation={generation:?}",
                    snapshot.scale_factor,
                    snapshot.runner.active_world_name(),
                    state.ticks
                );
                last = Some((size, generation));
            }
            let (w, h) = (snapshot.viewport.width(), snapshot.viewport.height());
            let line = Color::rgb8(255, 211, 98);
            pass.geometry()
                .try_line(Vec2::new(-440., -70.), Vec2::new(440., -70.), 3., line)?;
            if let Some(pos) = state.selection {
                pass.geometry().try_line(
                    pos - Vec2::new(0., 12.),
                    pos + Vec2::new(0., 12.),
                    3.,
                    line,
                )?;
                pass.geometry().try_line(
                    pos - Vec2::new(12., 0.),
                    pos + Vec2::new(12., 0.),
                    3.,
                    line,
                )?;
            }
            let region = LogicalViewportRegion::new(
                LogicalScreenPosition::new(w * 0.05, h * 0.68),
                LogicalViewport::new(w * 0.4, h * 0.26)?,
            )?;
            pass.add_view(
                Camera2d::new(Vec2::new(-160., 0.), 1.4)?,
                region,
                Layer::BACKGROUND..=Layer::DEFAULT,
            )?;
            let vertex = |x, y, u, v| {
                ImageVertex2d::new(LogicalScreenPosition::new(w * x, h * y), Vec2::new(u, v))
            };
            let vertices = [
                vertex(0.56, 0.73, 0.3, 0.37)?,
                vertex(0.94, 0.65, 0.7, 0.37)?,
                vertex(0.97, 0.91, 0.7, 0.63)?,
                vertex(0.59, 0.99, 0.3, 0.63)?,
            ];
            pass.add_mapped_view(
                Camera2d::new(Vec2::new(160., 0.), 1.4)?,
                Layer::BACKGROUND..=Layer::FOREGROUND,
                &vertices,
            )?;
            if smoke && state.frames < 8 {
                pass.set_target_limit(0);
            }
            Ok(())
        },
    )?;
    println!(
        "drawn={} skipped={} replacements={} world={:?} adapter={:?}",
        report.drawn_frames(),
        report.skipped_frames(),
        report.committed_transitions(),
        report.world_pass(),
        report.renderer_description()
    );
    if smoke {
        let work = report.world_pass();
        println!(
            "atlas_uploads={} secondary={} omitted={}",
            report.image_uploads(),
            report.additional_views(),
            report.omitted_views()
        );
        if report.image_uploads() != 1
            || report.omitted_views() == 0
            || report.additional_views() == 0
        {
            return Err("atlas reuse or optional-view budget failed".into());
        }
        if report.committed_transitions() != 1
            || work.views != 2
            || work.sprite_batches != 1
            || report.drawn_frames() == 0
            || report
                .last_render_frame()
                .is_none_or(|frame| frame.surface_present_count() != 1)
        {
            return Err("world view smoke contract failed".into());
        }
    }
    Ok(())
}
