//! Resource integration checks, not pixel or frame-rate claims.
use super::*;
use crate::prelude::*;
use std::sync::Arc;
use winit::{
    application::ApplicationHandler,
    dpi::PhysicalSize,
    event::WindowEvent,
    event_loop::{ActiveEventLoop, EventLoop},
    platform::wayland::EventLoopBuilderExtWayland,
    window::{Window, WindowId},
};

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Action {}
#[path = "path_tests.rs"]
mod paths;
#[derive(Resource, Default)]
struct Step(u8);

fn runner() -> Result<HeadlessRunner<Action>, Box<dyn Error>> {
    let mut app = Application::<Action>::new(AppConfig::default())?;
    app.add_fallible_frame_system(
        |mut step: ResMut<Step>,
         mut rectangles: Query<&mut ScreenRectangleVisual>|
         -> LogicResult {
            for mut rectangle in &mut rectangles {
                match step.0 {
                    0 => rectangle.set_color(Color::BLACK)?,
                    1 => rectangle.set_clip(ScreenClip::Empty),
                    2 => rectangle.set_clip(ScreenClip::Unclipped),
                    3 => rectangle.set_corner_radius(3.0)?,
                    _ => (),
                }
            }
            step.0 += 1;
            Ok(())
        },
    );
    let camera = ActiveCamera2d::centered(1.0)?;
    let rectangle = ScreenRectangleVisual::new(
        LogicalScreenPosition::new(5.0, 5.0),
        LogicalScreenVector::new(12.0, 15.0),
        Color::WHITE,
    )?;
    let world = app.register_world("cache-regression", move |world| {
        world.spawn(camera)?;
        world.spawn(rectangle)?;
        world.insert_resource(Step::default())?;
        Ok(())
    })?;
    Ok(app.build_headless(world)?)
}

fn probe(renderer: &mut WgpuRenderer) -> LogicResult {
    println!(
        "screen fixture: {} / {}",
        renderer.adapter_name(),
        renderer.adapter_backend()
    );
    assert!(renderer.adapter_backend().eq_ignore_ascii_case("vulkan"));
    let mut runner = runner()?;
    let mut cache = DesktopGeometry::default();
    let compact = DesktopScreenMode::Compact;
    cache.prepare(renderer, runner.extracted_frame().unwrap(), compact)?;
    assert_eq!(cache.updates.compact_runs, 1);
    assert!(cache.updates.uploaded_bytes > 0);
    cache.prepare(renderer, runner.extracted_frame().unwrap(), compact)?;
    assert_eq!(cache.updates.reused_runs, 1);
    assert_eq!(cache.updates.uploaded_bytes, 0);
    for step in 0..4 {
        let FrameOutcome::Advanced(report) = runner.advance_frame(FrameRequest::new(
            Duration::ZERO,
            &[],
            LogicalViewport::new(64.0, 64.0)?,
        )) else {
            return Err("frame rejected".into());
        };
        assert!(report.failure().is_none());
        cache.prepare(renderer, runner.extracted_frame().unwrap(), compact)?;
        if step == 1 || step == 2 {
            for mode in [
                DesktopScreenMode::Streaming,
                DesktopScreenMode::Prepared,
                DesktopScreenMode::Compact,
            ] {
                let mut images = crate::desktop::images::DesktopImages::new();
                images.screen_mode = mode;
                let result = crate::desktop::images::present(
                    renderer,
                    runner.extracted_frame().unwrap(),
                    runner.image_assets(),
                    &mut images,
                    sim_engine::FrameBudget::new(1, 100, 4096, 65536, 0, 100),
                    None,
                );
                if step == 1 {
                    assert_eq!(result.unwrap().status(), sim_engine::RenderStatus::Drawn);
                } else {
                    assert!(matches!(
                        result,
                        Err(
                            crate::desktop::images::ScreenPresentationError::Composition(
                                sim_engine::FrameComposerError::BudgetExceeded {
                                    resource: sim_engine::FrameBudgetResource::Passes,
                                    actual: 2,
                                    limit: 1,
                                }
                            )
                        )
                    ));
                }
            }
        }
        match step {
            0 => assert_eq!(cache.updates.updated_runs, 1),
            1 => {
                assert!(cache.entries[0].parts.is_empty());
                assert_eq!(cache.updates.uploaded_bytes, 0);
            }
            2 => assert_eq!(cache.updates.compact_runs, 1),
            3 => assert_eq!(cache.updates.prepared_runs, 1),
            _ => unreachable!(),
        }
    }
    cache.prepare(renderer, runner.extracted_frame().unwrap(), compact)?;
    assert_eq!(cache.updates.reused_runs, 1);
    assert_eq!(cache.updates.uploaded_bytes, 0);
    // Stock desktop recovery drops caches and reconstructs from the complete
    // CPU snapshot on the replacement device, never submits stale GPU handles.
    pollster::block_on(renderer.recover_device_and_surface())?;
    cache.clear();
    cache.prepare(renderer, runner.extracted_frame().unwrap(), compact)?;
    assert_eq!(cache.updates.prepared_runs, 1);
    let other = self::runner()?;
    cache.prepare(renderer, other.extracted_frame().unwrap(), compact)?;
    assert_eq!(cache.updates.compact_runs, 1);
    assert_eq!(cache.updates.reused_runs, 0);
    cache.prepare(
        renderer,
        other.extracted_frame().unwrap(),
        DesktopScreenMode::Streaming,
    )?;
    assert!(!cache.has_runs());
    // A decorative rounded rectangle must not force adjacent simple lines
    // onto the ordinary path. One edit updates only its compact part.
    let mut app = Application::<Action>::new(AppConfig::default())?;
    app.add_fallible_frame_system(|mut lines: Query<&mut ScreenLineVisual>| -> LogicResult {
        if let Some(mut line) = lines.iter_mut().next() {
            line.set_stroke(Stroke::new(2.0, Color::BLACK))?;
        }
        Ok(())
    });
    let camera = ActiveCamera2d::centered(1.0)?;
    let line = ScreenLineVisual::new(
        LogicalScreenPosition::new(2.0, 2.0),
        LogicalScreenPosition::new(20.0, 10.0),
        1.0,
        Color::WHITE,
    )?;
    let panel = ScreenRectangleVisual::rounded(
        LogicalScreenPosition::new(5.0, 5.0),
        LogicalScreenVector::new(12.0, 15.0),
        Color::WHITE,
        3.0,
    )?;
    let initial = app.register_world("mixed", move |world| {
        world.spawn(camera)?;
        world.spawn(line)?;
        world.spawn(panel)?;
        world.spawn(line)?;
        Ok(())
    })?;
    let mut mixed = app.build_headless(initial)?;
    cache.prepare(renderer, mixed.extracted_frame().unwrap(), compact)?;
    assert_eq!(cache.updates.compact_runs, 2);
    assert_eq!(cache.updates.prepared_runs, 1);
    assert!(
        cache.entries[0]
            .parts
            .iter()
            .flat_map(|part| part.records.iter())
            .cloned()
            .eq(mixed
                .extracted_frame()
                .unwrap()
                .screen_primitive_run_records(0)
                .unwrap())
    );
    let FrameOutcome::Advanced(report) = mixed.advance_frame(FrameRequest::new(
        Duration::ZERO,
        &[],
        LogicalViewport::new(64.0, 64.0)?,
    )) else {
        return Err("mixed frame rejected".into());
    };
    assert!(report.failure().is_none());
    cache.prepare(renderer, mixed.extracted_frame().unwrap(), compact)?;
    assert_eq!(cache.updates.updated_runs, 1);
    assert_eq!(cache.updates.reused_runs, 2);
    println!(
        "retained screen: unchanged, update, hide/show, fallback, generation and replacement-device checks passed"
    );
    for (count, radius) in [(2, 3.0), (256, 0.0)] {
        hidden_part(renderer, count, radius)?;
    }
    paths::probe(renderer)?;
    crate::desktop::world_pass::gpu::paused_pick(renderer)?;
    Ok(())
}

fn hidden_part(renderer: &mut WgpuRenderer, count: usize, radius: f32) -> LogicResult {
    let mut config = AppConfig::default();
    // Admission still counts all sources. Only the executable compact run
    // ignores the extra clipped source when choosing its 256-item boundary.
    config.update_render_limits(|limits| {
        limits
            .with_max_screen_rectangles(257)
            .with_screen_scene_budget(SceneBudget::new(
                257,
                65536,
                257 * 12,
                512 << 10,
                1 << 20,
                1 << 20,
                257,
            ))
    });

    let mut app = Application::<Action>::new(config)?;
    let camera = ActiveCamera2d::centered(1.0)?;
    let visible = ScreenRectangleVisual::new(
        LogicalScreenPosition::new(5.0, 5.0),
        LogicalScreenVector::new(12.0, 15.0),
        Color::WHITE,
    )?;
    let mut hidden = visible;
    hidden.set_clip(ScreenClip::Empty);
    hidden.set_corner_radius(radius)?;
    let initial = app.register_world("hidden in a run", move |world| {
        world.spawn(camera)?;
        world.spawn(visible)?;
        world.spawn(hidden)?;
        for _ in 1..count {
            world.spawn(visible)?;
        }
        Ok(())
    })?;
    let runner = app.build_headless(initial)?;
    let frame = runner.extracted_frame().ok_or("snapshot")?;
    let mut images = crate::desktop::images::DesktopImages::new();
    images.screen_mode = DesktopScreenMode::Compact;
    let report = crate::desktop::images::present(
        renderer,
        frame,
        runner.image_assets(),
        &mut images,
        sim_engine::FrameBudget::new(2, 512, 65536, 1 << 20, 0, 512),
        None,
    )
    .map_err(|error| format!("hidden compact separator: {error:?}"))?;
    assert_eq!(report.status(), sim_engine::RenderStatus::Drawn);
    assert_eq!(images.geometry.entries[0].parts.len(), 1);
    assert_eq!(images.geometry.entries[0].parts[0].records.len(), count);
    assert_eq!(images.geometry.updates.compact_runs, 1);
    Ok(())
}

#[derive(Default)]
struct Fixture {
    result: Option<LogicResult>,
}
impl ApplicationHandler for Fixture {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.result.is_some() {
            return;
        }
        self.result = Some((|| {
            let window = Arc::new(event_loop.create_window(
                Window::default_attributes().with_inner_size(PhysicalSize::new(64, 64)),
            )?);
            let mut renderer = pollster::block_on(WgpuRenderer::new(window, 64, 64))?;
            probe(&mut renderer)
        })());
        event_loop.exit();
    }
    fn window_event(&mut self, _: &ActiveEventLoop, _: WindowId, _: WindowEvent) {}
}

#[test]
#[ignore = "requires isolated Wayland display and Vulkan device"]
fn retained_screen_gpu_resources() -> LogicResult {
    let mut builder = EventLoop::builder();
    builder.with_wayland().with_any_thread(true);
    let mut fixture = Fixture::default();
    builder.build()?.run_app(&mut fixture)?;
    fixture.result.ok_or("renderer did not initialize")?
}
