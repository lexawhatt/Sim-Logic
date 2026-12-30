//! An image loader and a label loader configure the same HUD independently.
#![cfg(feature = "headless-text")]
use sim_logic::prelude::*;

const FONT: &[u8] = include_bytes!("assets/text/DejaVuSans.ttf");

fn panel() -> AppConfig {
    let mut config = AppConfig::default();
    config.set_image_asset_limits(ImageAssetLimits::new(1, 1, 1, 4));
    config.update_render_limits(|limits| limits.with_max_screen_images(1));
    config.set_text_limits(TextLimits::new(1, FONT.len()));
    config.update_render_limits(|limits| {
        limits
            .with_max_screen_texts(2)
            .with_max_screen_text_bytes(4)
            .with_max_screen_text_glyphs(3)
    });
    config.update_render_limits(|limits| {
        limits.with_frame_limits(FrameLimits::new(8, 64, 50_000, 8 << 20, 8 << 20, 64))
    });
    config
}

fn build(config: AppConfig) -> LogicResult<HeadlessRunner<u8>> {
    let mut app = Application::<u8>::new(config)?;
    let id = app.register_image_rgba8(1, 1, &[255; 4])?;
    let font = app.register_font(FONT.to_vec(), TextSettings::new(22.)?)?;
    let camera = ActiveCamera2d::centered(1.)?;
    let image = ScreenImageVisual::new(
        id,
        LogicalScreenPosition::new(0., 0.),
        LogicalScreenVector::new(64., 64.),
    )?;
    let name = ScreenTextVisual::new(font.clone(), "AB", LogicalScreenPosition::new(80., 30.))?;
    let score = ScreenTextVisual::new(font, "Я", LogicalScreenPosition::new(80., 60.))?;
    let world = app.register_world("hud", move |w| {
        w.spawn(camera)?;
        w.spawn(image)?;
        w.spawn(name.clone())?;
        w.spawn(score.clone())?;
        Ok(())
    })?;
    Ok(app.build_headless(world)?)
}

#[test]
fn separate_configuration_preserves_every_limit() -> LogicResult {
    let config = panel();
    assert_eq!(config.render_limits().max_screen_images(), 1);
    let runner = build(config)?;
    let frame = runner.extracted_frame().ok_or("missing HUD")?;
    assert_eq!(frame.resolved_screen_images().len(), 1);
    assert_eq!(frame.resolved_screen_texts().len(), 2);
    Ok(())
}

#[test]
fn reducing_each_source_budget_reports_the_exact_stage_and_limit() {
    for case in 0..8 {
        let mut config = panel();
        match case {
            0 => config.set_image_asset_limits(ImageAssetLimits::new(0, 1, 1, 4)),
            1 => config.set_image_asset_limits(ImageAssetLimits::new(1, 1, 1, 3)),
            2 => config.set_text_limits(TextLimits::new(0, FONT.len())),
            3 => config.set_text_limits(TextLimits::new(1, FONT.len() - 1)),
            4 => config.update_render_limits(|l| l.with_max_screen_images(0)),
            5 => config.update_render_limits(|l| l.with_max_screen_texts(1)),
            6 => config.update_render_limits(|l| l.with_max_screen_text_bytes(3)),
            _ => config.update_render_limits(|l| l.with_max_screen_text_glyphs(2)),
        };
        let Err(error) = build(config) else {
            panic!("reduced budget {case} was accepted")
        };
        let correct = match case {
            0 => matches!(
                error.downcast_ref::<ImageAssetError>(),
                Some(ImageAssetError::ImageLimitExceeded { limit: 0 })
            ),
            1 => matches!(
                error.downcast_ref::<ImageAssetError>(),
                Some(ImageAssetError::PixelByteLimitExceeded { limit: 3, .. })
            ),
            2 => matches!(
                error.downcast_ref::<TextError>(),
                Some(TextError::FontLimitExceeded { limit: 0 })
            ),
            3 => {
                matches!(error.downcast_ref::<TextError>(), Some(TextError::FontByteLimitExceeded {limit, ..}) if *limit == FONT.len()-1)
            }
            _ => {
                let Some(RunnerBuildError::InitialWorld(CandidateFailure::Extraction(problem))) =
                    error.downcast_ref::<RunnerBuildError>()
                else {
                    panic!("{error}")
                };
                matches!(
                    (case, problem),
                    (4, ExtractionError::ScreenImageLimitExceeded { limit: 0 })
                        | (5, ExtractionError::ScreenTextLimitExceeded { limit: 1 })
                        | (
                            6,
                            ExtractionError::ScreenTextBytesLimitExceeded {
                                limit: 3,
                                requested: 4
                            }
                        )
                        | (
                            7,
                            ExtractionError::ScreenTextGlyphLimitExceeded {
                                limit: 2,
                                requested: 3
                            }
                        )
                )
            }
        };
        assert!(correct, "case {case}: {error:?}");
    }
}

#[test]
fn reducing_either_image_dimension_rejects_registration() {
    for (max_width, max_height) in [(0, 1), (1, 0)] {
        let mut config = panel();
        config.set_image_asset_limits(ImageAssetLimits::new(1, max_width, max_height, 4));
        let Err(error) = build(config) else {
            panic!("an unavailable image dimension was accepted")
        };
        assert!(matches!(
            error.downcast_ref::<ImageAssetError>(),
            Some(ImageAssetError::DimensionsExceeded {
                width: 1,
                height: 1,
                max_width: w,
                max_height: h,
            }) if (*w, *h) == (max_width, max_height)
        ));
    }
}
