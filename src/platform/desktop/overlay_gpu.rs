//! Ignored native lifecycle gate. Run only in an owned KWin/Wayland session
//! with the documented overlay rules. Healthy replacement is not driver loss.
use super::*;
use crate::prelude::*;
use std::time::Duration;
use winit::platform::wayland::EventLoopBuilderExtWayland;

struct Probe {
    host: DesktopHost<u8>,
    sender: DesktopCommandSender,
    phase: u8,
    after_draw: u64,
    started: Instant,
}

impl ApplicationHandler<external_commands::Wake> for Probe {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        self.host.resumed(event_loop);
    }
    fn window_event(&mut self, event_loop: &ActiveEventLoop, id: WindowId, event: WindowEvent) {
        self.host.window_event(event_loop, id, event);
    }
    fn user_event(&mut self, event_loop: &ActiveEventLoop, event: external_commands::Wake) {
        assert_eq!(self.phase, 4);
        assert!(self.host.window_occluded);
        self.host.user_event(event_loop, event);
        assert_eq!(
            self.host.report.overlay.status,
            OverlayRequestStatus::Submitted(OverlayInteraction::Menu)
        );
        assert_eq!(self.host.report.drawn_frames, self.after_draw);
        println!("OVERLAY_LIFECYCLE wake applied at callback boundary with presentation occluded");
        self.host.window_occluded = false;
        self.phase = 5;
        self.after_draw += 2;
    }
    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        assert!(
            self.started.elapsed() < Duration::from_secs(20),
            "native lifecycle timeout: phase={} drawn={} size={:?}",
            self.phase,
            self.host.report.drawn_frames,
            self.host.renderer.as_ref().map(|renderer| renderer.size())
        );
        assert!(self.host.fatal.is_none(), "{:?}", self.host.fatal);
        if self.host.report.drawn_frames >= self.after_draw {
            match self.phase {
                0 => {
                    let applied = self
                        .host
                        .window
                        .as_ref()
                        .unwrap()
                        .request_inner_size(PhysicalSize::new(701, 301));
                    // Winit returns Some when applied synchronously; no Resized
                    // event follows. Forward that real native result through
                    // the same stock host resize path as an asynchronous event.
                    if let Some(size) = applied {
                        let id = self.host.window.as_ref().unwrap().id();
                        self.host
                            .window_event(event_loop, id, WindowEvent::Resized(size));
                    }
                    self.phase = 1;
                    self.after_draw = self.host.report.drawn_frames + 2;
                }
                1 if self.host.renderer.as_ref().unwrap().size() == (701, 301) => {
                    let renderer = self.host.renderer.as_mut().unwrap();
                    assert_eq!(
                        self.host.window.as_ref().unwrap().inner_size(),
                        PhysicalSize::new(701, 301)
                    );
                    let before = (
                        renderer.size(),
                        renderer.scale_factor(),
                        renderer.surface_alpha_allocation_bytes(),
                    );
                    assert!(matches!(
                        renderer.resize_with_scale_factor(8192, 8192, 1.25),
                        Err(RendererConfigurationError::SurfaceAlphaStorage(_))
                    ));
                    assert_eq!(
                        before,
                        (
                            renderer.size(),
                            renderer.scale_factor(),
                            renderer.surface_alpha_allocation_bytes()
                        )
                    );
                    println!(
                        "OVERLAY_LIFECYCLE real resize drawn; rejected resize preserved extent/scale/alpha bytes={}",
                        before.2
                    );
                    self.phase = 2;
                    self.after_draw = self.host.report.drawn_frames + 2;
                }
                2 => {
                    let window = self.host.window.as_ref().unwrap().id();
                    let before = self.host.report.surface_alpha.unwrap();
                    self.host.recover_renderer(true).unwrap();
                    assert_eq!(self.host.window.as_ref().unwrap().id(), window);
                    assert_eq!(self.host.report.surface_alpha, Some(before));
                    assert_eq!(
                        self.host.overlay_interaction,
                        Some(OverlayInteraction::Display)
                    );
                    assert_eq!(self.host.report.device_recoveries, 1);
                    self.phase = 3;
                    self.after_draw = self.host.report.drawn_frames + 2;
                }
                3 => {
                    println!(
                        "OVERLAY_LIFECYCLE healthy device replacement restored geometry/image/text and drew again"
                    );
                    self.host.window_occluded = true;
                    self.host.surface_waiting = true;
                    self.sender
                        .request_overlay_interaction(OverlayInteraction::Menu)
                        .unwrap();
                    assert_eq!(
                        self.sender
                            .request_overlay_interaction(OverlayInteraction::Display),
                        Err(DesktopCommandSendError::Full)
                    );
                    self.phase = 4;
                    self.after_draw = self.host.report.drawn_frames;
                }
                5 => {
                    println!(
                        "OVERLAY_LIFECYCLE_PASS drawn={} skipped={} alpha={:?} adapter={:?}",
                        self.host.report.drawn_frames,
                        self.host.report.skipped_frames,
                        self.host.report.surface_alpha,
                        self.host.renderer.as_ref().unwrap().diagnostics()
                    );
                    self.phase = 6;
                    event_loop.exit();
                }
                _ => {}
            }
        }
        self.host.about_to_wait(event_loop);
    }
}

#[test]
#[ignore = "requires isolated KWin Wayland, Vulkan and installed overlay rules"]
fn transparent_overlay_resize_recovery_and_external_wake() -> LogicResult {
    let output = std::env::var("LOGIC_OVERLAY_OUTPUT")?;
    let limits = FrameLimits::new(16, 64, 50_000, 8 * 1024 * 1024, 8 * 1024 * 1024, 64);
    let mut config = AppConfig::default();
    config.set_render_limits(
        RenderLimits::default()
            .with_frame_limits(limits)
            .with_max_screen_images(1)
            .with_max_screen_texts(1)
            .with_max_screen_text_bytes(1024)
            .with_max_screen_text_glyphs(512),
    );
    let mut app = Application::<u8>::new(config)?;
    app.register_app_resource(WindowControls::default())?;
    let image = app.register_image_rgba8(1, 1, &[255, 255, 255, 128])?;
    let font = app.register_font(
        include_bytes!("../../../tests/assets/text/DejaVuSans.ttf").to_vec(),
        TextSettings::new(18.0)?,
    )?;
    let text = ScreenTextVisual::new(font, "Lifecycle", LogicalScreenPosition::new(20.0, 50.0))?;
    let camera = ActiveCamera2d::centered(1.0)?;
    let background = WorldBackground::new(Color::rgba(0.0, 0.0, 0.0, 0.0))?;
    let panel = ScreenRectangleVisual::new(
        LogicalScreenPosition::new(10.0, 10.0),
        LogicalScreenVector::new(180.0, 80.0),
        Color::rgba(0.2, 0.4, 0.6, 0.5),
    )?;
    let icon = ScreenImageVisual::new(
        image,
        LogicalScreenPosition::new(220.0, 10.0),
        LogicalScreenVector::new(30.0, 30.0),
    )?;
    let initial = app.register_world("overlay lifecycle", move |world| {
        world.spawn(camera)?;
        world.insert_resource(background)?;
        world.spawn(panel)?;
        world.spawn(icon)?;
        world.spawn(text.clone())?;
        Ok(())
    })?;
    let mut desktop = DesktopConfig::new("Sim Logic lifecycle", 640.0, 240.0)?;
    desktop.set_overlay(Some(DesktopOverlayConfig::kwin_rules(
        "org.simlogic.overlay_probe",
        output,
    )?));
    let sender = desktop.command_sender();
    let event_loop = EventLoop::<external_commands::Wake>::with_user_event()
        .with_wayland()
        .with_any_thread(true)
        .build()?;
    sender.attach(event_loop.create_proxy())?;
    let host = DesktopHost::new(
        app.build_headless(initial)?,
        desktop,
        64,
        frame_budget(limits),
        ThreeDRenderLimits::default(),
    );
    let mut probe = Probe {
        host,
        sender: sender.clone(),
        phase: 0,
        after_draw: 2,
        started: Instant::now(),
    };
    event_loop.run_app(&mut probe)?;
    assert_eq!(probe.phase, 6);
    assert!(probe.host.fatal.is_none(), "{:?}", probe.host.fatal);
    drop(probe);
    assert_eq!(
        sender.request_overlay_interaction(OverlayInteraction::Menu),
        Err(DesktopCommandSendError::Closed)
    );
    Ok(())
}
