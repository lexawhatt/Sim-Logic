//! Bounded application-owned commands delivered from another thread.
//! This is a headless transport example, not a native overlay or global shortcut.

use sim_logic::prelude::*;
use std::{
    sync::{Mutex, mpsc},
    thread,
    time::Duration,
};

const QUEUE_CAPACITY: usize = 4;
const COMMANDS_PER_FRAME: usize = 2;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Action {
    NextWorld,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ExternalCommand {
    SetMenuOpen(bool),
}

// Receiver is Send but not Sync. Only the frame system accesses it, through
// exclusive AppResMut and Mutex::get_mut; no lock is acquired on the frame thread.
struct Inbox(Mutex<mpsc::Receiver<ExternalCommand>>);

#[derive(Default)]
struct MenuState {
    open: bool,
    processed: usize,
    disconnected: bool,
    paused_frames: usize,
}

fn receive_commands(
    mut inbox: AppResMut<Inbox>,
    mut menu: AppResMut<MenuState>,
    mut window: AppResMut<WindowControls>,
    time: FrameTime,
) -> LogicResult {
    if time.is_paused() {
        menu.paused_frames += 1;
    }
    let receiver = inbox.0.get_mut().map_err(|_| "command inbox poisoned")?;
    for _ in 0..COMMANDS_PER_FRAME {
        match receiver.try_recv() {
            Ok(ExternalCommand::SetMenuOpen(open)) => {
                menu.open = open;
                menu.processed += 1;
                // This requests text collection only. It does not grant native
                // focus, enable click interception, or draw a menu.
                window.set_text_input(open);
            }
            Err(mpsc::TryRecvError::Empty) => break,
            Err(mpsc::TryRecvError::Disconnected) => {
                // Application policy: close the menu after buffered work has
                // drained when its external controller has disappeared.
                menu.disconnected = true;
                menu.open = false;
                window.set_text_input(false);
                break;
            }
        }
    }
    Ok(())
}

fn advance(runner: &mut HeadlessRunner<Action>, events: &[InputEvent]) -> LogicResult {
    let viewport = LogicalViewport::new(800.0, 600.0)?;
    match runner.advance_frame(FrameRequest::new(
        Duration::from_millis(20),
        events,
        viewport,
    )) {
        FrameOutcome::Advanced(report) if report.failure().is_none() => Ok(()),
        outcome => Err(format!("example frame failed: {outcome:?}").into()),
    }
}

fn main() -> LogicResult {
    let (sender, receiver) = mpsc::sync_channel(QUEUE_CAPACITY);
    let mut app = Application::<Action>::new(AppConfig::default())?;
    app.bind_key(PhysicalKeyCode::Enter, Action::NextWorld)?;
    app.register_app_resource(Inbox(Mutex::new(receiver)))?;
    app.register_app_resource(MenuState::default())?;
    app.register_app_resource(WindowControls::default())?;
    app.add_fallible_frame_system(receive_commands);
    app.add_world_replacement_on_press_system();
    let camera = ActiveCamera2d::centered(1.0)?;
    let next = app.register_world("next", move |world| {
        world.spawn(camera)?;
        Ok(())
    })?;
    let initial = app.register_world("initial", move |world| {
        world.spawn(camera)?;
        world.insert_resource(WorldReplacementOnPress::new(Action::NextWorld, next))?;
        Ok(())
    })?;
    let mut runner = app.build_headless(initial)?;
    runner.set_paused(true);

    // A real shortcut adapter would own a sender clone and report Full or
    // Disconnected. It must not block its callback or claim the request applied.
    let producer = sender.clone();
    thread::spawn(move || {
        for open in [true, false, true, true] {
            producer.try_send(ExternalCommand::SetMenuOpen(open))?;
        }
        assert!(matches!(
            producer.try_send(ExternalCommand::SetMenuOpen(false)),
            Err(mpsc::TrySendError::Full(ExternalCommand::SetMenuOpen(
                false
            )))
        ));
        Ok::<_, mpsc::TrySendError<ExternalCommand>>(())
    })
    .join()
    .map_err(|_| "external producer panicked")??;

    // No key opens this menu: commands are consumed even while the simulated
    // window lacks focus and fixed simulation is paused.
    advance(&mut runner, &[InputEvent::FocusLost])?;
    let menu = runner.app_resource::<MenuState>().ok_or("menu missing")?;
    assert_eq!((menu.processed, menu.open), (2, false));
    advance(&mut runner, &[])?;
    let menu = runner.app_resource::<MenuState>().ok_or("menu missing")?;
    assert_eq!(
        (menu.processed, menu.open, menu.paused_frames),
        (4, true, 2)
    );
    assert!(
        runner
            .app_resource::<WindowControls>()
            .ok_or("window missing")?
            .text_input()
    );

    // These commands have Application scope; they deliberately survive World
    // replacement. Document/entity jobs need their own generation checks.
    let previous_generation = runner.world_generation();
    sender.try_send(ExternalCommand::SetMenuOpen(false))?;
    runner.set_paused(false);
    advance(
        &mut runner,
        &[InputEvent::key(
            PhysicalKeyCode::Enter,
            ButtonState::Pressed,
        )],
    )?;
    assert_ne!(runner.world_generation(), previous_generation);
    let menu = runner.app_resource::<MenuState>().ok_or("menu missing")?;
    // A fixed-stage World commit skips this frame's FrameUpdate. The receiver
    // and queued command survive and are consumed on the next complete frame.
    assert_eq!((menu.processed, menu.open), (4, true));
    advance(&mut runner, &[])?;
    let menu = runner.app_resource::<MenuState>().ok_or("menu missing")?;
    assert_eq!((menu.processed, menu.open), (5, false));

    // Buffered commands are delivered before disconnection is observed.
    sender.try_send(ExternalCommand::SetMenuOpen(true))?;
    drop(sender);
    advance(&mut runner, &[])?;
    let menu = runner.app_resource::<MenuState>().ok_or("menu missing")?;
    assert_eq!(
        (menu.processed, menu.open, menu.disconnected),
        (6, false, true)
    );
    let window = runner
        .app_resource::<WindowControls>()
        .ok_or("window missing")?;
    assert!(!window.text_input());
    assert_eq!(window.mode_status(), WindowModeStatus::NotSubmitted);

    println!(
        "PASS: bounded FIFO, explicit overflow, per-frame limit, pause/focus independence, World replacement and disconnect. No native overlay or shortcut tested."
    );
    Ok(())
}
