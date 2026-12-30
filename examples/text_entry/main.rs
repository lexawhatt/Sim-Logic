//! Native text-entry probe. Document contents are never printed.
mod display;
use sim_logic::{input::EditorEvent, prelude::*};

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Action {}
#[derive(Resource, Default)]
struct Editor {
    note: String,
    preedit: String,
    caret: Option<usize>,
    preedit_updates: usize,
    cancellations: usize,
    focus_losses: usize,
    focus_losses_during_preedit: usize,
    preedit_deletions: usize,
    acceptance: bool,
}
fn update(
    input: FrameText,
    mut editor: ResMut<Editor>,
    mut controls: AppResMut<WindowControls>,
    mut labels: Query<&mut ScreenTextVisual>,
    mut commands: Commands,
) -> LogicResult {
    if input.delivery_interrupted() {
        editor.preedit.clear();
        editor.caret = None;
    }
    for event in input.ordered() {
        match event {
            EditorEvent::Physical(InputEvent::FocusLost) => {
                editor.focus_losses += 1;
                if !editor.preedit.is_empty() {
                    editor.focus_losses_during_preedit += 1;
                }
            }
            EditorEvent::Physical(InputEvent::Key {
                key: PhysicalKeyCode::F8,
                state: ButtonState::Pressed,
            }) => {
                // Explicit known fixture data, not an implicit OS clipboard read.
                controls.paste_text(" paste".into())?;
            }
            EditorEvent::Physical(InputEvent::Key {
                key: PhysicalKeyCode::F12,
                state: ButtonState::Pressed,
            }) => {
                if editor.acceptance {
                    if editor.note != "a\u{0431}\u{0448}c paste"
                        || !editor.preedit.is_empty()
                        || editor.preedit_updates < 2
                        || editor.focus_losses == 0
                        || editor.focus_losses_during_preedit == 0
                        || editor.preedit_deletions == 0
                        || editor.cancellations == 0
                    {
                        return Err(format!("native IME acceptance failed: bytes={}, preedits={}, cancellations={}, focus_losses={}", editor.note.len(), editor.preedit_updates, editor.cancellations, editor.focus_losses).into());
                    }
                    println!(
                        "NATIVE_IME_PASS preedit/edit/commit/cancel/focus/paste; no duplicate commits"
                    );
                }
                commands.request_exit()?;
            }
            EditorEvent::Text(TextEvent::Commit(text) | TextEvent::Paste(text)) => {
                if editor.note.len() + text.len() <= 4096 {
                    editor.note.push_str(text);
                }
                editor.preedit.clear();
                editor.caret = None;
            }
            EditorEvent::Text(TextEvent::Preedit { text, selection }) => {
                editor.caret = selection.map(|(_, end)| end);
                if !text.is_empty() && text.len() < editor.preedit.len() {
                    editor.preedit_deletions += 1;
                }
                editor.preedit.clone_from(text);
                if !text.is_empty() {
                    editor.preedit_updates += 1;
                }
                if editor.acceptance {
                    println!("IME_PREEDIT bytes={}", text.len());
                }
            }
            EditorEvent::Text(TextEvent::Cancel) => {
                editor.preedit.clear();
                editor.caret = None;
                editor.cancellations += 1;
            }
            EditorEvent::Text(TextEvent::Edit {
                command: EditCommand::Backspace,
                ..
            }) => {
                // This probe appends/deletes scalar values; it is not a grapheme editor.
                editor.note.pop();
            }
            _ => {}
        }
    }
    if input.delivery_interrupted() || !input.events().is_empty() {
        let preview = display::preview(&editor.note, &editor.preedit, editor.caret);
        for mut label in &mut labels {
            display::display(&mut label, &preview)?;
        }
    }
    Ok(())
}
fn main() -> LogicResult {
    let acceptance = std::env::args().any(|arg| arg == "--acceptance");
    let layered = std::env::args().any(|arg| arg == "--layered");
    let mut config = AppConfig::default();
    config.set_render_limits(
        RenderLimits::default()
            .with_frame_limits(FrameLimits::new(
                32,
                64,
                50_000,
                8 * 1024 * 1024,
                8 * 1024 * 1024,
                64,
            ))
            .with_max_screen_texts(1)
            .with_max_screen_text_bytes(32 * 1024)
            .with_max_screen_text_glyphs(8192),
    );
    if layered {
        config.set_three_d_render_limits(
            ThreeDRenderLimits::new(1, 12, 2048 * 2048).with_layered_limits(
                LayeredRenderLimits3d::new(12, 0, 24, 128 * 1024 * 1024, 256 * 1024 * 1024),
            ),
        );
    }
    let mut app = Application::<Action>::new(config)?;
    let mut controls = WindowControls::default();
    controls.set_text_input(true);
    app.register_app_resource(controls)?;
    let font = app.register_font(
        include_bytes!("../../tests/assets/text/DejaVuSans.ttf").to_vec(),
        TextSettings::new(26.0)?,
    )?;
    let label = ScreenTextVisual::new(font, "|", LogicalScreenPosition::new(24.0, 80.0))?;
    let camera = ActiveCamera2d::centered(1.0)?;
    let mut view = View3d::new(Vec3::new(0.0, 1.0, 4.0)?, Vec3::ZERO)?;
    let settings = LayerSettings3d::default().with_surface_policy(ThreeDSurfacePolicy::Native);
    view.set_layered(Some(LayeredView3d::new(settings, settings)));
    let cuboid = CuboidVisual3d::new(
        Vec3::ZERO,
        Vec3::new(1.0, 1.0, 1.0)?,
        Color::rgb(0.1, 0.3, 0.5),
    )?;
    let world = app.register_world("native-text-entry", move |world| {
        world.spawn(camera)?;
        if layered {
            world.insert_resource(view)?;
            world.spawn(cuboid)?;
        }
        world.spawn(label.clone())?;
        world.insert_resource(Editor {
            note: String::new(),
            preedit: String::new(),
            caret: None,
            preedit_updates: 0,
            cancellations: 0,
            focus_losses: 0,
            focus_losses_during_preedit: 0,
            preedit_deletions: 0,
            acceptance,
        })?;
        Ok(())
    })?;
    app.add_fallible_system(Stage::FrameUpdate, update);
    println!("Text entry: type using your IME; F8 inserts fixture paste; F12 exits.");
    app.run_desktop(
        world,
        DesktopConfig::new("Sim Logic Native IME", 800.0, 240.0)?,
    )?;
    Ok(())
}

#[test]
fn preedit_fallback_keeps_utf8_and_focus_loss_cancels_composition() -> LogicResult {
    use std::time::Duration;
    let mut cfg = AppConfig::default();
    cfg.update_render_limits(|l| {
        l.with_max_screen_texts(1)
            .with_max_screen_text_bytes(1024)
            .with_max_screen_text_glyphs(512)
    });
    let mut app = Application::<Action>::new(cfg)?;
    app.register_app_resource(WindowControls::default())?;
    let font = app.register_font(
        include_bytes!("../../tests/assets/text/DejaVuSans.ttf").to_vec(),
        TextSettings::new(26.)?,
    )?;
    let label = ScreenTextVisual::new(font, "|", LogicalScreenPosition::new(24., 80.))?;
    let camera = ActiveCamera2d::centered(1.)?;
    let id = app.register_world("input", move |w| {
        w.spawn(camera)?;
        w.spawn(label.clone())?;
        w.insert_resource(Editor::default())?;
        Ok(())
    })?;
    app.add_fallible_frame_system(update);
    let failed = app.register_world("failed", |_| Err(WorldBuildError::user("rejected")))?;
    app.add_fallible_fixed_system(move |mut commands: Commands| -> LogicResult {
        let intent = commands.new_transition_intent()?;
        commands.replace_world(intent, failed)?;
        Ok(())
    });
    let mut r = app.build_headless(id)?;
    let viewport = LogicalViewport::new(800., 240.)?;
    for (source, caret, expected) in [
        ("\u{0448}", 2, "\u{0448}|"),
        ("あA", 3, "�|A"),
        ("e\u{301}", 3, "e\u{301}|"),
        ("A", 0, "|A"),
    ] {
        let text = [TextEvent::Preedit {
            text: source.into(),
            selection: Some((0, caret)),
        }];
        let FrameOutcome::Advanced(report) = r.advance_frame(
            FrameRequest::new(Duration::ZERO, &[InputEvent::Text { index: 0 }], viewport)
                .with_text(&text),
        ) else {
            panic!()
        };
        assert!(report.failure().is_none(), "{report:?}");
        assert_eq!(r.resource::<Editor>().unwrap().preedit, source);
        assert_eq!(
            r.components::<ScreenTextVisual>().next().unwrap().1.text(),
            expected
        );
    }
    let out = r.advance_frame(FrameRequest::new(
        Duration::ZERO,
        &[InputEvent::FocusLost],
        viewport,
    ));
    assert!(matches!(out, FrameOutcome::Advanced(ref report) if report.failure().is_none()));
    let editor = r.resource::<Editor>().unwrap();
    assert!(editor.preedit.is_empty() && editor.caret.is_none());
    assert_eq!(editor.cancellations, 1);

    // Focus loss coincides with a failed replacement. The old World lives on
    // and the first empty delivery must remove the stale preview.
    let composing = [
        TextEvent::Commit("A".into()),
        TextEvent::Preedit {
            text: "\u{0448}".into(),
            selection: Some((0, 2)),
        },
    ];
    let out =
        r.advance_frame(FrameRequest::new(Duration::ZERO, &[], viewport).with_text(&composing));
    assert!(matches!(out, FrameOutcome::Advanced(ref report) if report.failure().is_none()));
    let skipped = r.advance_frame(FrameRequest::new(
        Duration::from_millis(20),
        &[InputEvent::FocusLost],
        viewport,
    ));
    assert!(matches!(skipped, FrameOutcome::Advanced(ref report)
        if matches!(report.transition(), FrameTransition::PreparationFailed { .. })));
    assert_eq!(r.resource::<Editor>().unwrap().preedit, "\u{0448}");
    let out = r.advance_frame(FrameRequest::new(Duration::ZERO, &[], viewport));
    assert!(matches!(out, FrameOutcome::Advanced(ref report) if report.failure().is_none()));
    let editor = r.resource::<Editor>().unwrap();
    assert!(editor.preedit.is_empty() && editor.caret.is_none());
    assert_eq!(editor.note, "A");
    assert_eq!(
        r.components::<ScreenTextVisual>().next().unwrap().1.text(),
        "A|"
    );
    Ok(())
}
