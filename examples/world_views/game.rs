//! Shared headless and desktop systems. No renderer, clock or window handle.
use sim_logic::prelude::*;
use std::time::Duration;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Control {
    Pause,
    Next,
    Exit,
    Left,
    Right,
    Up,
    Down,
    ZoomIn,
    ZoomOut,
    Pick,
}

#[derive(Default)]
pub struct Editor {
    pub camera: Option<Camera2d>,
    pub selection: Option<Vec2>,
    pub frames: u64,
    pub ticks: u64,
}

pub const STEP: Duration = Duration::from_nanos(8_333_333);

pub fn build(smoke: bool) -> LogicResult<(Application<Control>, WorldFactoryId)> {
    let mut cfg = AppConfig::default();
    cfg.set_time(TimeConfig::new(STEP, 8)?);
    cfg.set_render_limits(
        RenderLimits::default()
            .with_max_screen_images(1)
            .with_max_world_sprites(32)
            .with_frame_limits(FrameLimits::new(
                32,
                4096,
                1_000_000,
                32 << 20,
                96 << 20,
                4096,
            )),
    );
    let mut app = Application::new(cfg)?;
    app.register_app_resource(Editor::default())?;
    let mut pixels = Vec::new();
    for y in 0..8 {
        for x in 0..16 {
            let u = x % 8;
            let rgb = if u == 1 || y == 1 || (u == 5 && y >= 4) {
                [255, 255, 255]
            } else if x < 8 {
                [251, 147, 53]
            } else {
                [49, 203, 185]
            };
            pixels.extend_from_slice(&[rgb[0], rgb[1], rgb[2], 255]);
        }
    }
    let atlas = app.register_image_rgba8(16, 8, &pixels)?;
    let mut sprite = WorldSpriteVisual::new(atlas, Vec2::splat(40.))?;
    sprite.set_source_region(Some(ImageRegion::new(0, 0, 8, 8)?))?;
    sprite.set_pivot(Vec2::new(0.25, 0.5))?;
    let mut hud = ScreenImageVisual::new(
        atlas,
        LogicalScreenPosition::new(18., 18.),
        LogicalScreenVector::new(80., 40.),
    )?;
    hud.set_layer(Layer::FOREGROUND);
    let plate = ScreenRectangleVisual::new(
        LogicalScreenPosition::new(10., 10.),
        LogicalScreenVector::new(96., 56.),
        Color::rgb8(52, 76, 102),
    )?;
    let camera = ActiveCamera2d::centered(1.)?;
    let grid = RectangleVisual::new(Vec2::new(12., 90.), Color::rgb8(69, 92, 120))?;
    let mut marker = CircleVisual::new(9., Color::rgb8(255, 95, 110))?;
    marker.set_layer(Layer::FOREGROUND);
    let mut row = Vec::new();
    for i in -5..=5 {
        let mut placement = sprite;
        placement.set_flips(i % 2 == 0, false);
        placement.set_rotation(i as f32 * 0.15)?;
        row.push((Transform2d::from_xy(i as f32 * 80., 0.)?, placement));
    }
    let mut register = |name: &str, background: Color| -> LogicResult<WorldFactoryId> {
        let background = WorldBackground::new(background)?;
        let row = row.clone();
        Ok(app.register_world(name, move |w| {
            w.insert_resource(background)?;
            w.spawn(camera)?;
            w.spawn(plate)?;
            w.spawn(hud)?;
            for &(transform, sprite) in &row {
                w.spawn((transform, grid, sprite, marker))?;
            }
            Ok(())
        })?)
    };
    let first = register("indigo", Color::rgb8(19, 29, 48))?;
    let second = register("pine", Color::rgb8(12, 48, 47))?;
    let axis = DigitalAxis2d::new(Control::Left, Control::Right, Control::Down, Control::Up);
    app.bind_arrows(axis)?;
    for (key, action) in [
        (PhysicalKeyCode::Space, Control::Pause),
        (PhysicalKeyCode::Enter, Control::Next),
        (PhysicalKeyCode::Escape, Control::Exit),
        (PhysicalKeyCode::KeyQ, Control::ZoomOut),
        (PhysicalKeyCode::KeyE, Control::ZoomIn),
    ] {
        app.bind_key(key, action)?;
    }
    app.bind_mouse_button(MouseButton::Left, Control::Pick)?;
    app.add_fallible_fixed_system(
        |mut sprites: Query<(&mut Transform2d, &mut WorldSpriteVisual)>,
         mut state: AppResMut<Editor>|
         -> LogicResult {
            state.ticks += 1;
            for (mut transform, mut sprite) in &mut sprites {
                let x = transform.translation().x();
                transform.set_translation(Vec2::new(
                    x,
                    25. * (state.ticks as f32 * 0.025 + x * 0.012).sin(),
                ))?;
                sprite.set_source_region(Some(ImageRegion::new(
                    ((state.ticks / 36) % 2) as u32 * 8,
                    0,
                    8,
                    8,
                )?))?;
            }
            Ok(())
        },
    );
    app.add_fallible_frame_system(
        move |input: FrameInput<Control>,
              time: FrameTime,
              mut state: AppResMut<Editor>,
              mut commands: Commands|
              -> LogicResult {
            state.frames += 1;
            if input.has_press_occurrence(Control::Exit) || (smoke && state.frames >= 300) {
                commands.request_exit()?;
            }
            if input.has_press_occurrence(Control::Next) || (smoke && state.frames == 32) {
                let intent = commands.new_transition_intent()?;
                commands.replace_world(intent, second)?;
            }
            if input.has_press_occurrence(Control::Pause) {
                let pause = !time.is_paused();
                commands.set_paused(pause)?;
                state.camera = pause.then_some(camera.camera());
                state.selection = None;
            }
            if let Some(view) = &mut state.camera {
                view.pan_by(input.digital_axis(axis) * 4.)?;
                let factor = match (input.held(Control::ZoomIn), input.held(Control::ZoomOut)) {
                    (true, false) => 1.02,
                    (false, true) => 1. / 1.02,
                    _ => 1.,
                };
                view.set_zoom((view.zoom() * factor).clamp(0.25, 4.))?;
                for edge in input.pressed(Control::Pick) {
                    if let (Some(pointer), Some(shown)) = (edge.pointer(), edge.presented_camera())
                    {
                        state.selection = Some(pointer.world_position(shown)?);
                    }
                }
            }
            Ok(())
        },
    );
    Ok((app, first))
}
