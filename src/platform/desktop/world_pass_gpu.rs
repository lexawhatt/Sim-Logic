//! Use an actual submitted camera and a synthetic pointer sample after a DPI change.

use super::*;
use crate::{desktop::images, prelude::*};
use sim_engine::{FrameBudget, RenderStatus, WgpuRenderer};
use std::time::Duration;

#[derive(Default)]
struct State {
    selection: Option<Vec2>,
    ticks: usize,
}

pub(in crate::desktop) fn paused_pick(renderer: &mut WgpuRenderer) -> LogicResult {
    let mut app = Application::<u8>::new(AppConfig::default())?;
    app.bind_mouse_button(MouseButton::Left, 1)?;
    app.bind_key(PhysicalKeyCode::Enter, 2)?;
    app.register_app_resource(State::default())?;
    let camera = ActiveCamera2d::centered(1.0)?;
    let circle = CircleVisual::new(2.0, Color::WHITE)?;
    let room = move |world: &mut WorldBuilder| {
        world.spawn(camera)?;
        world.spawn(circle)?;
        Ok(())
    };
    let first = app.register_world("play", room)?;
    let second = app.register_world("menu", room)?;
    app.add_fixed_system(|mut state: AppResMut<State>| state.ticks += 1);
    app.add_fallible_frame_system(
        move |input: FrameInput<u8>,
              mut state: AppResMut<State>,
              mut commands: Commands|
              -> LogicResult {
            for edge in input.pressed(1) {
                let camera = edge.presented_camera().ok_or("camera missing")?;
                state.selection = Some(
                    edge.pointer()
                        .ok_or("pointer missing")?
                        .world_position(camera)?,
                );
            }
            if input.has_press_occurrence(2) {
                let intent = commands.new_transition_intent()?;
                commands.replace_world(intent, second)?;
            }
            Ok(())
        },
    );
    let mut runner = app.build_headless(first)?;
    runner.set_paused(true);
    renderer.set_scale_factor(2.0)?;
    let viewport = renderer.logical_viewport()?;
    let old = runner.world_generation();
    let snapshot = runner.extracted_frame().ok_or("snapshot")?;
    let shown = Camera2d::new(Vec2::new(7.0, -2.0), 2.0)?;
    let mut pass = WorldPass::new(snapshot, viewport, None)?;
    pass.set_camera(shown);
    pass.set_target_limit(crate::desktop::three_d::color_target_bytes(renderer)?);
    let region = LogicalViewportRegion::new(
        LogicalScreenPosition::new(0.0, 0.0),
        LogicalViewport::new(viewport.width() * 0.5, viewport.height() * 0.5)?,
    )?;
    for _ in 0..2 {
        pass.add_view(
            snapshot.camera(),
            region,
            Layer::BACKGROUND..=Layer::FOREGROUND,
        )?;
    }
    let mut resources = images::DesktopImages::new();
    resources.pass = Some(pass);
    let report = images::present(
        renderer,
        snapshot,
        runner.image_assets(),
        &mut resources,
        FrameBudget::default(),
        None,
    )
    .map_err(|error| format!("view presentation: {error:?}"))?;
    assert_eq!(report.status(), RenderStatus::Drawn);
    let work = resources.world_report();
    assert_eq!((work.views, work.omitted_views), (1, 1));
    let center = LogicalScreenPosition::new(viewport.width() * 0.5, viewport.height() * 0.5);
    let click = [
        InputEvent::pointer_moved(PointerSample::new(center, viewport)?),
        InputEvent::mouse_button(MouseButton::Left, ButtonState::Pressed),
    ];
    let enter = [InputEvent::key(
        PhysicalKeyCode::Enter,
        ButtonState::Pressed,
    )];
    for events in [&click[..], &enter[..]] {
        let request = FrameRequest::new(Duration::from_millis(50), events, viewport)
            .with_presented_camera(old, shown);
        let FrameOutcome::Advanced(report) = runner.advance_frame(request) else {
            return Err("frame rejected".into());
        };
        assert!(report.failure().is_none());
        assert_eq!(report.fixed_ticks_attempted(), 0);
        let state = runner.app_resource::<State>().ok_or("editor")?;
        assert_eq!(state.selection, Some(shown.center()));
        assert_eq!(state.ticks, 0);
    }
    assert_ne!(runner.world_generation(), old);
    assert_eq!(
        runner.extracted_frame().ok_or("world")?.world_generation(),
        runner.world_generation()
    );
    renderer.set_scale_factor(1.0)?;
    Ok(())
}
