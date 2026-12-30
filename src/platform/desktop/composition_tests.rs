//! Headless admission at the desktop boundary, before GPU allocation.

use super::*;
use crate::prelude::*;

#[test]
fn empty_geometry_run_costs_no_pass_in_any_screen_mode() -> LogicResult {
    let mut app = Application::<u8>::new(AppConfig::default())?;
    let camera = ActiveCamera2d::centered(1.0)?;
    let circle = CircleVisual::new(1.0, Color::WHITE)?;
    let mut panel = ScreenRectangleVisual::new(
        LogicalScreenPosition::new(3.0, 5.0),
        LogicalScreenVector::new(10.0, 15.0),
        Color::WHITE,
    )?;
    panel.set_clip(ScreenClip::Empty);
    let initial = app.register_world("panel", move |world| {
        world.spawn(camera)?;
        world.spawn(circle)?;
        world.spawn(panel)?;
        Ok(())
    })?;
    app.add_frame_system(|mut panels: Query<&mut ScreenRectangleVisual>| {
        for mut panel in &mut panels {
            panel.set_clip(ScreenClip::Unclipped);
        }
    });
    let mut runner = app.build_headless(initial)?;
    for visible in [false, true] {
        if visible {
            let FrameOutcome::Advanced(report) = runner.advance_frame(FrameRequest::new(
                std::time::Duration::ZERO,
                &[],
                LogicalViewport::new(64.0, 64.0)?,
            )) else {
                return Err("frame rejected".into());
            };
            assert!(report.failure().is_none());
        }
        let frame = runner.extracted_frame().ok_or("missing snapshot")?;
        assert_eq!(frame.screen_draws().len(), 1);
        assert_eq!(draw_plan::draws(frame, true).count(), usize::from(visible));
        for mode in [
            DesktopScreenMode::Prepared,
            DesktopScreenMode::Streaming,
            DesktopScreenMode::Compact,
        ] {
            let check = |passes| {
                preflight_with_target(
                    frame,
                    runner.image_assets(),
                    &mut ScreenReferences::default(),
                    FrameBudget::new(passes, 512, 65_536, 1 << 22, 0, 512),
                    (None, false),
                    mode,
                    true,
                )
            };
            if visible {
                assert!(matches!(
                    check(1),
                    Err(ScreenPresentationError::Composition(
                        FrameComposerError::BudgetExceeded {
                            resource: FrameBudgetResource::Passes,
                            actual: 2,
                            limit: 1,
                        }
                    ))
                ));
                check(2).unwrap();
            } else {
                check(1).unwrap();
            }
        }
    }
    Ok(())
}

#[cfg(feature = "headless-text")]
#[test]
fn mixed_plan_omits_hidden_run_and_requires_gpu_text_for_visible_label() -> LogicResult {
    let mut config = AppConfig::default();
    config.set_render_limits(
        RenderLimits::default()
            .with_max_screen_images(1)
            .with_max_screen_texts(1)
            .with_max_screen_text_bytes(8)
            .with_max_screen_text_glyphs(8),
    );
    let mut app = Application::<u8>::new(config)?;
    let font = app.register_font(
        include_bytes!("../../../tests/assets/text/DejaVuSans.ttf").to_vec(),
        TextSettings::new(18.0)?,
    )?;
    let image = app.register_image_rgba8(1, 1, &[255; 4])?;
    let camera = ActiveCamera2d::centered(1.0)?;
    let origin = LogicalScreenPosition::new(2.0, 6.0);
    let size = LogicalScreenVector::new(10.0, 12.0);
    let rectangle = ScreenRectangleVisual::new(origin, size, Color::WHITE)?;
    let mut label = ScreenTextVisual::new(font, "X", origin)?;
    label.set_draw_order_depth(3.0)?;
    let mut hidden = rectangle;
    hidden.set_draw_order_depth(1.0)?;
    hidden.set_clip(ScreenClip::Empty);
    let mut image = ScreenImageVisual::new(image, origin, size)?;
    image.set_draw_order_depth(2.0)?;
    let world = app.register_world("mixed", move |world| {
        world.spawn(camera)?;
        world.spawn(label.clone())?;
        world.spawn(image)?;
        world.spawn(hidden)?;
        world.spawn(rectangle)?;
        Ok(())
    })?;
    let runner = app.build_headless(world)?;
    let frame = runner.extracted_frame().ok_or("missing snapshot")?;
    let mut plan = draw_plan::draws(frame, false);
    assert!(matches!(
        plan.next(),
        Some(Ok(DesktopDraw::Single(ScreenDraw::Rectangles { .. })))
    ));
    assert!(matches!(
        plan.next(),
        Some(Ok(DesktopDraw::Single(ScreenDraw::Image { .. })))
    ));
    assert!(matches!(
        plan.next(),
        Some(Ok(DesktopDraw::Single(ScreenDraw::Text { .. })))
    ));
    assert!(plan.next().is_none());
    let result = preflight(
        frame,
        runner.image_assets(),
        &mut ScreenReferences::default(),
        FrameBudget::new(4, 512, 65_536, 1 << 22, 1 << 28, 512),
    );
    #[cfg(feature = "text")]
    result.unwrap();
    #[cfg(not(feature = "text"))]
    assert!(matches!(
        result,
        Err(ScreenPresentationError::Images(
            DesktopImageError::TextFeatureRequired
        ))
    ));
    Ok(())
}

// The public mixed HUD example plus a single square-corner background.
// Keep painter order explicit so both labels can share one text batch.
#[cfg(feature = "text")]
fn combined_panel(limits: RenderLimits) -> LogicResult<HeadlessRunner<u8>> {
    let mut config = AppConfig::default();
    config.set_render_limits(
        limits
            .with_max_screen_images(1)
            .with_max_screen_texts(2)
            .with_max_screen_text_bytes(4)
            .with_max_screen_text_glyphs(3),
    );
    let mut app = Application::<u8>::new(config)?;
    let font = app.register_font(
        include_bytes!("../../../tests/assets/text/DejaVuSans.ttf").to_vec(),
        TextSettings::new(22.0)?,
    )?;
    let camera = ActiveCamera2d::centered(1.0)?;
    let origin = LogicalScreenPosition::new(0.0, 0.0);
    let panel =
        ScreenRectangleVisual::new(origin, LogicalScreenVector::new(140.0, 72.0), Color::BLACK)?;
    let image = app.register_image_rgba8(1, 1, &[255; 4])?;
    let mut icon = ScreenImageVisual::new(image, origin, LogicalScreenVector::new(64.0, 64.0))?;
    icon.set_draw_order_depth(1.0)?;
    let mut name =
        ScreenTextVisual::new(font.clone(), "AB", LogicalScreenPosition::new(80.0, 30.0))?;
    let mut score = ScreenTextVisual::new(font, "Я", LogicalScreenPosition::new(80.0, 60.0))?;
    name.set_draw_order_depth(2.0)?;
    score.set_draw_order_depth(3.0)?;
    let initial = app.register_world("combined panel", move |world| {
        world.spawn(camera)?;
        world.spawn(panel)?;
        world.spawn(icon)?;
        world.spawn(name.clone())?;
        world.spawn(score.clone())?;
        Ok(())
    })?;
    Ok(app.build_headless(initial)?)
}

#[cfg(feature = "text")]
#[test]
fn combined_hud_distinguishes_geometry_and_composition_limits() -> LogicResult {
    let limits = RenderLimits::default().with_max_screen_rectangles(1);
    let short = limits.with_screen_scene_budget(SceneBudget::new(1, 0, 11, 4096, 4096, 960, 1));
    let Err(error) = combined_panel(short) else {
        panic!("an eleven-vertex scene admitted a twelve-vertex panel")
    };
    assert!(matches!(
        error.downcast_ref::<RunnerBuildError>(),
        Some(RunnerBuildError::InitialWorld(
            CandidateFailure::Extraction(ExtractionError::ScreenScene(
                SceneError::BudgetExceeded {
                    resource: SceneBudgetResource::TessellatedVertices,
                    requested: 12,
                    limit: 11,
                }
            ))
        ))
    ));
    let runner = combined_panel(
        limits.with_screen_scene_budget(SceneBudget::new(1, 0, 12, 4096, 4096, 960, 1)),
    )?;
    let frame = runner.extracted_frame().ok_or("missing combined panel")?;
    let check = |[passes, commands, vertices, uploads, textures, draws]: [usize; 6]| {
        preflight_with_target(
            frame,
            runner.image_assets(),
            &mut ScreenReferences::default(),
            FrameBudget::new(passes, commands, vertices, uploads, textures, draws),
            (None, false),
            DesktopScreenMode::Streaming,
            true,
        )
    };
    // Empty World + panel + icon + two labels sharing one atlas, clip and pass.
    // Only the panel uploads streaming vertices at this admission step.
    let exact = [4, 3, 12 + 6 + 3 * 6, 12 * 80, 1024 * 1024 * 4 + 4, 3];
    check(exact).unwrap();
    for (i, expected) in [
        FrameBudgetResource::Passes,
        FrameBudgetResource::Commands,
        FrameBudgetResource::Vertices,
        FrameBudgetResource::UploadBytes,
        FrameBudgetResource::TextureBytes,
        FrameBudgetResource::DrawCalls,
    ]
    .into_iter()
    .enumerate()
    {
        let mut short = exact;
        short[i] -= 1;
        let result = check(short);
        assert!(
            matches!(
                result,
                Err(ScreenPresentationError::Composition(FrameComposerError::BudgetExceeded {
                    resource, actual, limit,
                })) if (resource, actual, limit) == (expected, exact[i], short[i])
            ),
            "wrong rejection for {expected:?}: {result:?}"
        );
    }
    Ok(())
}
