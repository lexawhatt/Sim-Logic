//! The native example's simulation runs identically without a window.
#[path = "../examples/world_views/game.rs"]
mod game;
use game::{Control, Editor, STEP};
use sim_logic::prelude::*;
use std::time::Duration;

fn advance(
    r: &mut HeadlessRunner<Control>,
    dt: Duration,
    events: &[InputEvent],
    shown: Option<Camera2d>,
) -> LogicResult<LogicFrameReport> {
    let mut req = FrameRequest::new(dt, events, LogicalViewport::new(960., 540.)?);
    if let Some(view) = shown {
        req = req.with_presented_camera(r.world_generation(), view);
    }
    let FrameOutcome::Advanced(report) = r.advance_frame(req) else {
        panic!("unexpected frame rejection")
    };
    assert!(report.failure().is_none(), "{:?}", report.failure());
    Ok(report)
}

#[test]
fn paused_editor_picks_through_displayed_view_and_resumes_without_mutating_gameplay() -> LogicResult
{
    let (app, initial) = game::build(false)?;
    let mut r = app.build_headless(initial)?;
    let _ = advance(&mut r, STEP * 2, &[], None)?;
    let before = r.extracted_frame().unwrap().resolved_world_sprites()[5].source();
    let body = r.component::<Transform2d>(before)?.translation();
    let hud = r.extracted_frame().unwrap().resolved_screen_images()[0].position();
    let key = |k| InputEvent::key(k, ButtonState::Pressed);
    let _ = advance(&mut r, Duration::ZERO, &[key(PhysicalKeyCode::Space)], None)?;
    assert!(r.is_paused());
    let paused = advance(
        &mut r,
        STEP * 7,
        &[key(PhysicalKeyCode::ArrowRight), key(PhysicalKeyCode::KeyE)],
        None,
    )?;
    assert_eq!(paused.fixed_ticks_attempted(), 0);
    let shown = r.app_resource::<Editor>().unwrap().camera.unwrap();
    assert!(shown.zoom() > 1. && shown.center().x() > 0.);
    let viewport = LogicalViewport::new(960., 540.)?;
    let point = LogicalScreenPosition::new(
        480. + (body.x() - shown.center().x()) * shown.zoom(),
        270. - body.y() * shown.zoom(),
    );
    let _ = advance(
        &mut r,
        STEP * 2,
        &[
            InputEvent::pointer_moved(PointerSample::new(point, viewport)?),
            InputEvent::mouse_button(MouseButton::Left, ButtonState::Pressed),
        ],
        Some(shown),
    )?;
    let state = r.app_resource::<Editor>().unwrap();
    assert_eq!(state.ticks, 2);
    let picked = state.selection.unwrap();
    assert!((picked.x() - body.x()).abs() < 0.001 && (picked.y() - body.y()).abs() < 0.001);
    assert_ne!(state.camera.unwrap(), shown);
    let _ = advance(
        &mut r,
        STEP,
        &[
            InputEvent::key(PhysicalKeyCode::Space, ButtonState::Released),
            key(PhysicalKeyCode::Space),
        ],
        None,
    )?;
    assert!(!r.is_paused());
    assert!(r.app_resource::<Editor>().unwrap().camera.is_none());
    assert_eq!(r.component::<Transform2d>(before)?.translation(), body);
    assert_eq!(
        r.extracted_frame().unwrap().resolved_screen_images()[0].position(),
        hud
    );
    Ok(())
}

#[test]
fn atlas_frame_changes_keep_identity_across_replacement_and_hud_stays_fixed() -> LogicResult {
    let (app, id) = game::build(false)?;
    let mut r = app.build_headless(id)?;
    let _ = advance(&mut r, STEP / 2, &[], None)?;
    let frame = r.extracted_frame().unwrap();
    assert!((frame.interpolation_alpha() - 0.5).abs() < 0.0001);
    let first = frame.resolved_world_sprites()[0];
    let hud = frame.resolved_screen_images()[0];
    assert_eq!(first.visual().image(), hud.image());
    for _ in 0..6 {
        let _ = advance(&mut r, STEP * 6, &[], None)?;
    }
    let after = r.extracted_frame().unwrap().resolved_world_sprites()[0];
    assert_ne!(
        first.visual().source_region(),
        after.visual().source_region()
    );
    assert_eq!(first.visual().image(), after.visual().image());
    let before = r.world_generation();
    let _ = advance(
        &mut r,
        Duration::ZERO,
        &[InputEvent::key(
            PhysicalKeyCode::Enter,
            ButtonState::Pressed,
        )],
        None,
    )?;
    let frame = r.extracted_frame().unwrap();
    assert_ne!(r.world_generation(), before);
    assert_eq!(r.world_generation(), frame.world_generation());
    assert_eq!(frame.resolved_screen_images()[0].position(), hud.position());
    assert_eq!(frame.resolved_world_sprites().len(), 11);
    for sprite in frame.resolved_world_sprites() {
        assert_eq!(sprite.source().world_generation(), r.world_generation());
        assert_eq!(sprite.visual().image(), hud.image());
    }
    assert_eq!(r.image_asset_count(), 1);
    Ok(())
}

#[test]
fn invalid_sprite_edits_are_atomic_and_the_placement_limit_is_enforced() -> LogicResult {
    let mut app = Application::<Control>::new(AppConfig::default())?;
    let atlas = app.register_image_rgba8(1, 1, &[255; 4])?;
    let mut sprite = WorldSpriteVisual::new(atlas, Vec2::splat(1.))?;
    let original = sprite;
    assert_eq!(sprite.set_pivot(Vec2::new(2., 0.)), Err(SpriteError::Pivot));
    assert_eq!(
        sprite.set_source_region(Some(ImageRegion::new(1, 0, 1, 1)?)),
        Err(SpriteError::Region)
    );
    assert_eq!(sprite.set_rotation(f32::NAN), Err(SpriteError::Rotation));
    assert_eq!(sprite, original);
    let camera = ActiveCamera2d::centered(10.)?;
    let id = app.register_world("capped", move |w| {
        w.spawn(camera)?;
        w.spawn((Transform2d::default(), sprite))?;
        Ok(())
    })?;
    assert!(matches!(
        app.build_headless(id),
        Err(RunnerBuildError::InitialWorld(
            CandidateFailure::Extraction(sim_logic::ExtractionError::SpriteLimitExceeded {
                limit: 0
            })
        ))
    ));
    Ok(())
}
