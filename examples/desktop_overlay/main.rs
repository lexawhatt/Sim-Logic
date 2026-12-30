//! Native overlay probe. Install the documented KWin rules before running.
//! Stdin is an explicit external control source, not a registered global shortcut.
#[path = "../text_entry/display.rs"]
mod display;
use sim_logic::{input::EditorEvent, prelude::*};
use std::{
    io::{self, BufRead},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Action {
    Click,
}

struct Stop(Arc<AtomicBool>);

#[derive(Component)]
struct StatusLabel;

#[derive(Resource)]
struct Ui {
    button: PointerButton<u8>,
    layout: Layout,
    note: String,
    clicks: usize,
    cancellations: usize,
    last_state: OverlayWindowState,
}

fn update(
    input: FrameInput<Action>,
    text: FrameText,
    mut ui: ResMut<Ui>,
    mut controls: AppResMut<WindowControls>,
    stop: AppRes<Stop>,
    mut labels: Query<(&mut ScreenTextVisual, &StatusLabel)>,
    mut commands: Commands,
) -> LogicResult {
    let state = controls.overlay_state();
    let menu = state.status == OverlayRequestStatus::Submitted(OverlayInteraction::Menu);
    if state != ui.last_state {
        println!("OVERLAY state={:?} focus={:?}", state.status, state.focused);
        ui.last_state = state;
    }
    if ui.button.begin_frame(&input).is_some() {
        ui.cancellations += 1;
    }
    for edge in input.edges() {
        let hit = edge
            .pointer()
            .and_then(|sample| if menu { ui.layout.hit(sample) } else { None });
        match ui.button.process(edge, hit).event() {
            Some(PointerButtonEvent::Clicked { target: 0, .. }) => {
                ui.clicks += 1;
                println!("OVERLAY click={}", ui.clicks);
            }
            Some(PointerButtonEvent::Clicked { target: 1, .. }) => {
                controls.set_text_input(true);
                println!("OVERLAY editor=enabled");
            }
            Some(PointerButtonEvent::Cancelled { .. }) => {
                ui.cancellations += 1;
                println!("OVERLAY cancelled={}", ui.cancellations);
            }
            _ => {}
        }
    }
    for event in text.ordered() {
        match event {
            EditorEvent::Physical(InputEvent::Key {
                key: PhysicalKeyCode::Escape,
                state: ButtonState::Pressed,
            }) => {
                controls.request_overlay_interaction(OverlayInteraction::Display);
            }
            EditorEvent::Text(TextEvent::Commit(value) | TextEvent::Paste(value))
                if menu && controls.text_input() && state.focused == Some(true) =>
            {
                if ui.note.len() + value.len() <= 256 {
                    ui.note.push_str(value);
                }
                println!("OVERLAY text_bytes={}", ui.note.len());
            }
            EditorEvent::Text(TextEvent::Edit {
                command: EditCommand::Backspace,
                ..
            }) if menu && controls.text_input() && state.focused == Some(true) => {
                ui.note.pop();
            }
            _ => {}
        }
    }
    for (mut label, _) in &mut labels {
        display::display(
            &mut label,
            &format!(
                "{} | clicks {} | {}",
                if menu { "MENU" } else { "DISPLAY" },
                ui.clicks,
                display::preview(&ui.note, "", None)
            ),
        )?;
    }
    if stop.0.load(Ordering::Relaxed) {
        commands.request_exit()?;
    }
    Ok(())
}

fn main() -> LogicResult {
    let output = std::env::args()
        .nth(1)
        .ok_or("pass the exact output name, e.g. eDP-1")?;
    let mut desktop = DesktopConfig::new("Sim Logic overlay", 640.0, 240.0)?;
    desktop.set_overlay(Some(DesktopOverlayConfig::kwin_rules(
        "org.simlogic.overlay_probe",
        output,
    )?));
    let sender = desktop.command_sender();
    let stop = Arc::new(AtomicBool::new(false));
    let worker_stop = stop.clone();
    // The process ends this blocking stdin reader on exit. No worker has ECS or
    // window access; a real application owns its service cancellation/join policy.
    std::thread::spawn(move || {
        for line in io::stdin().lock().lines() {
            let Ok(line) = line else {
                break;
            };
            let mode = match line.trim() {
                "menu" => OverlayInteraction::Menu,
                "display" => OverlayInteraction::Display,
                "quit" => {
                    worker_stop.store(true, Ordering::Relaxed);
                    OverlayInteraction::Menu
                }
                _ => {
                    eprintln!("Use menu, display, or quit");
                    continue;
                }
            };
            let mut outcome = Err(DesktopCommandSendError::NotRunning);
            for _ in 0..100 {
                outcome = sender.request_overlay_interaction(mode);
                if outcome.is_ok() || outcome == Err(DesktopCommandSendError::Closed) {
                    break;
                }
                std::thread::sleep(Duration::from_millis(10));
            }
            println!("EXTERNAL queued={outcome:?}");
            if line.trim() == "quit" {
                break;
            }
        }
    });
    let mut config = AppConfig::default();
    config.set_render_limits(
        RenderLimits::default()
            .with_frame_limits(FrameLimits::new(
                16,
                64,
                50_000,
                8 * 1024 * 1024,
                8 * 1024 * 1024,
                64,
            ))
            .with_max_screen_texts(3)
            .with_max_screen_text_bytes(1024)
            .with_max_screen_text_glyphs(512),
    );
    let mut app = Application::<Action>::new(config)?;
    app.approve_components::<(StatusLabel,)>()?;
    app.bind_mouse_button(MouseButton::Left, Action::Click)?;
    app.register_app_resource(WindowControls::default())?;
    app.register_app_resource(Stop(stop))?;
    let font = app.register_font(
        include_bytes!("../../tests/assets/text/DejaVuSans.ttf").to_vec(),
        TextSettings::new(22.0)?,
    )?;
    let label = ScreenTextVisual::new(
        font.clone(),
        "DISPLAY",
        LogicalScreenPosition::new(24.0, 48.0),
    )?;
    let mut button_label = ScreenTextVisual::new(
        font.clone(),
        "Click counter",
        LogicalScreenPosition::new(36.0, 136.0),
    )?;
    button_label.set_layer(Layer::new(1));
    let mut editor_label = ScreenTextVisual::new(
        font,
        "Click to type",
        LogicalScreenPosition::new(276.0, 136.0),
    )?;
    editor_label.set_layer(Layer::new(1));
    let mut panel = ScreenRectangleVisual::new(
        LogicalScreenPosition::new(16.0, 16.0),
        LogicalScreenVector::new(600.0, 180.0),
        Color::rgba(0.05, 0.15, 0.3, 0.5),
    )?;
    panel.set_layer(Layer::new(-2));
    let layout = Layout::new()?;
    let camera = ActiveCamera2d::centered(1.0)?;
    let background = WorldBackground::new(Color::rgba(0.0, 0.0, 0.0, 0.0))?;
    let world = app.register_world("overlay", move |world| {
        world.spawn(camera)?;
        world.insert_resource(background)?;
        world.spawn(panel)?;
        world.spawn(layout.button)?;
        world.spawn(layout.editor)?;
        world.spawn((label.clone(), StatusLabel))?;
        world.spawn(button_label.clone())?;
        world.spawn(editor_label.clone())?;
        world.insert_resource(Ui {
            layout,
            button: PointerButton::new(MouseButton::Left),
            note: String::new(),
            clicks: 0,
            cancellations: 0,
            last_state: OverlayWindowState::default(),
        })?;
        Ok(())
    })?;
    app.add_fallible_frame_system(update);
    let report = app.run_desktop(world, desktop)?;
    println!(
        "OVERLAY final drawn={} skipped={} alpha={:?}",
        report.drawn_frames(),
        report.skipped_frames(),
        report.surface_alpha()
    );
    Ok(())
}

#[derive(Clone, Copy)]
struct Layout {
    button: ScreenRectangleVisual,
    editor: ScreenRectangleVisual,
}

impl Layout {
    fn new() -> LogicResult<Self> {
        let button = ScreenRectangleVisual::new(
            LogicalScreenPosition::new(24.0, 95.0),
            LogicalScreenVector::new(210.0, 70.0),
            Color::rgba(0.1, 0.7, 0.25, 0.7),
        )?;
        let editor = ScreenRectangleVisual::new(
            LogicalScreenPosition::new(260.0, 95.0),
            LogicalScreenVector::new(320.0, 70.0),
            Color::rgba(0.4, 0.25, 0.1, 0.7),
        )?;
        Ok(Self { button, editor })
    }
    fn hit(&self, sample: PointerSample) -> Option<u8> {
        if self.button.contains_pointer(sample) {
            Some(0)
        } else if self.editor.contains_pointer(sample) {
            Some(1)
        } else {
            None
        }
    }
}

#[test]
fn gap_between_controls_is_not_clickable() -> LogicResult {
    let layout = Layout::new()?;
    let viewport = LogicalViewport::new(640., 240.)?;
    for (x, expected) in [
        (24., Some(0)),
        (233., Some(0)),
        (234., None),
        (237., None),
        (245., None),
        (260., Some(1)),
        (580., None),
    ] {
        assert_eq!(
            layout.hit(PointerSample::new(
                LogicalScreenPosition::new(x, 120.),
                viewport
            )?),
            expected
        );
    }
    Ok(())
}
