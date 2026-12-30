//! Keyboard/focus collection uses the exact field-based host dispatch path.
//! Winit's private KeyEvent fields are not fabricated or accessed unsafely.

use std::{error::Error, time::Duration};

use sim_engine::LogicalViewport;
use winit::event::MouseButton as PlatformMouseButton;

use super::*;
use crate::{
    app::{AppConfig, Application},
    input::{
        ALL_PHYSICAL_KEYS, ActionEdge, FrameInput, InputCancellationReason, InputControl,
        MouseButton, PointerSample,
    },
    resources::AppResMut,
    system::Stage,
    visual::ActiveCamera2d,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum TestAction {
    Activate,
}

#[derive(Default, Clone)]
struct Observed {
    edges: Vec<ActionEdge<TestAction>>,
    held: bool,
    pointer: Option<PointerSample>,
}

fn observe(input: FrameInput<TestAction>, mut observed: AppResMut<Observed>) {
    observed.edges.clear();
    observed.edges.extend(input.edges());
    observed.held = input.held(TestAction::Activate);
    observed.pointer = input.pointer();
}

fn host(limit: usize) -> Result<DesktopHost<TestAction>, Box<dyn Error>> {
    let mut application = Application::new(AppConfig::default())?;
    for key in ALL_PHYSICAL_KEYS {
        application.bind_key(key, TestAction::Activate)?;
    }
    for button in [MouseButton::Left, MouseButton::Right, MouseButton::Middle] {
        application.bind_mouse_button(button, TestAction::Activate)?;
    }
    application.register_app_resource(Observed::default())?;
    application.add_system(Stage::FrameUpdate, observe);
    let camera = ActiveCamera2d::centered(1.0)?;
    let initial = application.register_world("desktop-input-provenance", move |world| {
        world.spawn(camera)?;
        Ok(())
    })?;
    let mut host = DesktopHost::new(
        application.build_headless(initial)?,
        DesktopConfig::default(),
        limit,
        frame_budget(FrameLimits::default()),
        ThreeDRenderLimits::default(),
    );
    host.pointer_geometry = DesktopPointerGeometry::new(PhysicalSize::new(800, 600), 1.0)?;
    Ok(host)
}

fn advance(host: &mut DesktopHost<TestAction>) -> Result<Observed, Box<dyn Error>> {
    assert_eq!(host.input_failure, None);
    let outcome = advance_shared_core(
        &mut host.runner,
        FrameRequest::new(
            Duration::from_millis(20),
            &host.pending_events,
            LogicalViewport::new(800.0, 600.0)?,
        ),
    );
    let FrameOutcome::Advanced(report) = outcome else {
        return Err("desktop input frame should advance".into());
    };
    assert!(report.failure().is_none());
    host.pending_events.clear();
    host.runner
        .app_resource::<Observed>()
        .cloned()
        .ok_or_else(|| "missing input observations".into())
}

#[test]
fn interaction_change_quarantines_held_controls_until_release() -> Result<(), Box<dyn Error>> {
    let mut host = host(16)?;
    host.collect_physical_key(PhysicalKeyCode::Space, ButtonState::Pressed);
    host.collect_mouse_button(PlatformMouseButton::Left, ElementState::Pressed);
    assert!(advance(&mut host)?.held);
    host.collect_interaction_change();
    let observed = advance(&mut host)?;
    assert!(!observed.held);
    assert_eq!(observed.edges.len(), 2);
    assert!(observed.edges.iter().all(
        |edge| edge.cancellation_reason() == Some(InputCancellationReason::InteractionChanged)
    ));
    // Even a new native press cannot become a click in the new interaction mode
    // while the previous physical hold has not ended.
    host.collect_physical_key(PhysicalKeyCode::Space, ButtonState::Pressed);
    host.collect_mouse_button(PlatformMouseButton::Left, ElementState::Pressed);
    assert!(advance(&mut host)?.edges.is_empty());
    host.collect_physical_key(PhysicalKeyCode::Space, ButtonState::Released);
    host.collect_mouse_button(PlatformMouseButton::Left, ElementState::Released);
    assert!(advance(&mut host)?.edges.is_empty());
    host.collect_physical_key(PhysicalKeyCode::Space, ButtonState::Pressed);
    host.collect_mouse_button(PlatformMouseButton::Left, ElementState::Pressed);
    assert_eq!(advance(&mut host)?.edges.len(), 2);
    Ok(())
}

#[test]
fn display_does_not_deliver_pointer_or_keyboard_events() -> Result<(), Box<dyn Error>> {
    let mut host = host(16)?;
    host.overlay_interaction = Some(OverlayInteraction::Display);
    host.collect_cursor(PhysicalPosition::new(25.0, 35.0))?;
    host.collect_physical_key(PhysicalKeyCode::Space, ButtonState::Pressed);
    host.collect_mouse_button(PlatformMouseButton::Left, ElementState::Pressed);
    host.collect_mouse_wheel(MouseScrollDelta::LineDelta(0.0, 1.0))?;
    assert!(host.pending_events.is_empty());
    assert!(!advance(&mut host)?.held);
    Ok(())
}

#[test]
fn focus_boundary_expansion_and_cancellation_order_belong_to_shared_core()
-> Result<(), Box<dyn Error>> {
    let mut host = host(ALL_PHYSICAL_KEYS.len() + 5)?;
    host.collect_cursor(PhysicalPosition::new(25.0, 35.0))?;
    for key in ALL_PHYSICAL_KEYS.into_iter().rev() {
        host.collect_physical_key(key, ButtonState::Pressed);
    }
    for button in [
        PlatformMouseButton::Middle,
        PlatformMouseButton::Right,
        PlatformMouseButton::Left,
    ] {
        host.collect_mouse_button(button, ElementState::Pressed);
    }
    let before_boundary = host.pending_events.len();
    host.collect_focus_loss();
    assert_eq!(host.pending_events.len(), before_boundary + 1);
    assert_eq!(host.pending_events.last(), Some(&InputEvent::FocusLost));
    assert!(host.held_keys.iter().all(|held| !held));

    let observed = advance(&mut host)?;
    assert!(!observed.held);
    assert_eq!(observed.pointer, None);
    let releases = observed
        .edges
        .iter()
        .filter(|edge| edge.state() == ButtonState::Released)
        .collect::<Vec<_>>();
    let expected = ALL_PHYSICAL_KEYS
        .into_iter()
        .map(InputControl::Key)
        .chain(
            [MouseButton::Left, MouseButton::Right, MouseButton::Middle]
                .map(InputControl::MouseButton),
        )
        .collect::<Vec<_>>();
    assert_eq!(
        releases
            .iter()
            .map(|edge| edge.control())
            .collect::<Vec<_>>(),
        expected
    );
    for edge in releases {
        assert!(edge.is_cancelled());
        assert_eq!(
            edge.cancellation_reason(),
            Some(InputCancellationReason::FocusLost)
        );
        assert_eq!(edge.pointer(), None);
    }

    host.collect_focus_loss();
    let observed = advance(&mut host)?;
    assert!(observed.edges.is_empty());
    assert!(!observed.held);
    Ok(())
}

#[test]
fn synthetic_release_before_focus_loss_does_not_hide_cancellation() -> Result<(), Box<dyn Error>> {
    let mut host = host(2)?;
    host.collect_key(
        PhysicalKey::Code(KeyCode::KeyW),
        ElementState::Pressed,
        false,
        false,
    );
    host.collect_key(
        PhysicalKey::Code(KeyCode::KeyW),
        ElementState::Released,
        true,
        false,
    );
    assert_eq!(host.pending_events.len(), 1);
    assert!(host.held_keys[physical_key_index(PhysicalKeyCode::KeyW)]);
    host.collect_focus_loss();

    let observed = advance(&mut host)?;
    assert_eq!(observed.edges.len(), 2);
    assert_eq!(observed.edges[0].state(), ButtonState::Pressed);
    assert!(!observed.edges[0].is_cancelled());
    assert_eq!(observed.edges[1].state(), ButtonState::Released);
    assert_eq!(
        observed.edges[1].cancellation_reason(),
        Some(InputCancellationReason::FocusLost)
    );
    assert!(!observed.held);
    Ok(())
}

#[test]
fn focus_return_ignores_restoration_and_repeat_until_a_fresh_press() -> Result<(), Box<dyn Error>> {
    let mut host = host(4)?;
    host.collect_key(
        PhysicalKey::Code(KeyCode::KeyW),
        ElementState::Pressed,
        false,
        false,
    );
    host.collect_focus_loss();
    assert!(!advance(&mut host)?.held);

    host.collect_key(
        PhysicalKey::Code(KeyCode::KeyW),
        ElementState::Pressed,
        true,
        false,
    );
    host.collect_key(
        PhysicalKey::Code(KeyCode::KeyW),
        ElementState::Pressed,
        false,
        true,
    );
    host.collect_key(
        PhysicalKey::Code(KeyCode::KeyW),
        ElementState::Pressed,
        true,
        true,
    );
    assert!(host.pending_events.is_empty());
    assert!(!host.held_keys[physical_key_index(PhysicalKeyCode::KeyW)]);
    assert!(advance(&mut host)?.edges.is_empty());

    // Releasing the original physically held key after return does not emit a
    // second release. The next genuine non-repeat press starts a new action.
    host.collect_key(
        PhysicalKey::Code(KeyCode::KeyW),
        ElementState::Released,
        false,
        false,
    );
    assert!(advance(&mut host)?.edges.is_empty());
    host.collect_key(
        PhysicalKey::Code(KeyCode::KeyW),
        ElementState::Pressed,
        false,
        false,
    );
    let observed = advance(&mut host)?;
    assert!(observed.held);
    assert_eq!(observed.edges.len(), 1);
    assert_eq!(
        observed.edges[0].control(),
        InputControl::Key(PhysicalKeyCode::KeyW)
    );
    assert!(!observed.edges[0].is_cancelled());
    Ok(())
}

#[test]
fn synthetic_events_repeated_presses_and_unmapped_keys_use_no_queue_capacity()
-> Result<(), Box<dyn Error>> {
    let mut host = host(0)?;
    for state in [ElementState::Pressed, ElementState::Released] {
        for repeat in [false, true] {
            host.collect_key(PhysicalKey::Code(KeyCode::KeyW), state, true, repeat);
        }
    }
    host.collect_key(
        PhysicalKey::Code(KeyCode::KeyW),
        ElementState::Pressed,
        false,
        true,
    );
    host.collect_key(
        PhysicalKey::Code(KeyCode::MediaPlayPause),
        ElementState::Pressed,
        false,
        false,
    );
    assert!(host.pending_events.is_empty());
    assert_eq!(host.input_failure, None);
    assert!(host.held_keys.iter().all(|held| !held));
    Ok(())
}

#[test]
fn repeat_flag_does_not_suppress_an_ordinary_key_release() -> Result<(), Box<dyn Error>> {
    let mut host = host(2)?;
    host.collect_key(
        PhysicalKey::Code(KeyCode::KeyW),
        ElementState::Pressed,
        false,
        false,
    );
    host.collect_key(
        PhysicalKey::Code(KeyCode::KeyW),
        ElementState::Released,
        false,
        true,
    );
    let observed = advance(&mut host)?;
    assert_eq!(observed.edges.len(), 2);
    assert_eq!(observed.edges[1].state(), ButtonState::Released);
    assert!(!observed.edges[1].is_cancelled());
    assert!(!observed.held);
    Ok(())
}

#[test]
fn focus_clears_stationary_pointer_before_resize_and_scale_updates() -> Result<(), Box<dyn Error>> {
    let mut host = host(4)?;
    host.collect_cursor(PhysicalPosition::new(200.0, 100.0))?;
    host.collect_focus_loss();
    let boundary_count = host.pending_events.len();
    host.collect_resize(PhysicalSize::new(1200, 800))?;
    host.collect_scale_factor(2.0)?;
    assert_eq!(host.pending_events.len(), boundary_count);
    assert_eq!(advance(&mut host)?.pointer, None);
    host.collect_cursor(PhysicalPosition::new(300.0, 200.0))?;
    let observed = advance(&mut host)?;
    let pointer = observed
        .pointer
        .ok_or("fresh motion should restore a pointer sample")?;
    assert_eq!(
        pointer.position(),
        sim_engine::LogicalScreenPosition::new(150.0, 100.0)
    );
    Ok(())
}

#[test]
fn rejected_focus_boundary_preserves_local_state_and_overflow_remains_sticky()
-> Result<(), Box<dyn Error>> {
    let mut host = host(3)?;
    host.collect_cursor(PhysicalPosition::new(10.0, 20.0))?;
    host.collect_physical_key(PhysicalKeyCode::KeyW, ButtonState::Pressed);
    host.collect_mouse_button(PlatformMouseButton::Left, ElementState::Pressed);
    let keys = host.held_keys;
    let geometry = host.pointer_geometry;
    let pending = host.pending_events.clone();
    host.collect_focus_loss();
    assert_eq!(host.input_failure, Some(InputBufferFailure::Limit));
    assert_eq!(host.held_keys, keys);
    assert_eq!(host.pointer_geometry, geometry);
    assert_eq!(host.pending_events, pending);

    // Even apparent room cannot recover a queue that lost an earlier event.
    host.pending_events.pop();
    let pending = host.pending_events.clone();
    for failure in [InputBufferFailure::Limit, InputBufferFailure::Allocation] {
        host.input_failure = Some(failure);
        host.collect_focus_loss();
        host.collect_physical_key(PhysicalKeyCode::KeyW, ButtonState::Released);
        host.collect_pointer_left();
        host.collect_cursor(PhysicalPosition::new(70.0, 80.0))?;
        host.collect_resize(PhysicalSize::new(1000, 700))?;
        host.collect_scale_factor(2.0)?;
        assert_eq!(host.input_failure, Some(failure));
        assert_eq!(host.held_keys, keys);
        assert_eq!(host.pointer_geometry, geometry);
        assert_eq!(host.pending_events, pending);
    }
    Ok(())
}

#[test]
fn rejected_pointer_events_do_not_publish_proposed_geometry() -> Result<(), Box<dyn Error>> {
    for change in 0..4 {
        let mut host = host(2)?;
        host.collect_cursor(PhysicalPosition::new(10.0, 20.0))?;
        host.collect_physical_key(PhysicalKeyCode::KeyW, ButtonState::Pressed);
        let geometry = host.pointer_geometry;
        let pending = host.pending_events.clone();
        match change {
            0 => host.collect_cursor(PhysicalPosition::new(70.0, 80.0))?,
            1 => host.collect_pointer_left(),
            2 => host.collect_resize(PhysicalSize::new(1000, 700))?,
            _ => host.collect_scale_factor(2.0)?,
        }
        assert_eq!(host.input_failure, Some(InputBufferFailure::Limit));
        assert_eq!(host.pointer_geometry, geometry);
        assert_eq!(host.pending_events, pending);
    }
    Ok(())
}

#[test]
fn rejected_key_press_or_release_preserves_adapter_held_state() -> Result<(), Box<dyn Error>> {
    let mut pressed = host(0)?;
    pressed.collect_key(
        PhysicalKey::Code(KeyCode::KeyW),
        ElementState::Pressed,
        false,
        false,
    );
    assert!(!pressed.held_keys[physical_key_index(PhysicalKeyCode::KeyW)]);
    assert_eq!(pressed.input_failure, Some(InputBufferFailure::Limit));

    let mut released = host(1)?;
    released.collect_key(
        PhysicalKey::Code(KeyCode::KeyW),
        ElementState::Pressed,
        false,
        false,
    );
    released.collect_key(
        PhysicalKey::Code(KeyCode::KeyW),
        ElementState::Released,
        false,
        false,
    );
    assert!(released.held_keys[physical_key_index(PhysicalKeyCode::KeyW)]);
    assert_eq!(released.input_failure, Some(InputBufferFailure::Limit));
    Ok(())
}

#[test]
fn relative_motion_coalesces_only_adjacent_samples_under_one_queue_slot()
-> Result<(), Box<dyn Error>> {
    let mut host = host(3)?;
    let motion = InputEvent::relative_pointer_motion(RelativePointerMotion::new(0.5, -0.25)?);
    for _ in 0..2000 {
        assert!(host.collect_input(motion));
    }
    assert_eq!(
        host.pending_events,
        [InputEvent::relative_pointer_motion(
            RelativePointerMotion::new(1000.0, -500.0)?
        )]
    );
    host.collect_mouse_button(PlatformMouseButton::Left, ElementState::Pressed);
    assert!(host.collect_input(motion));
    assert_eq!(host.pending_events.len(), 3);
    assert!(matches!(
        host.pending_events[1],
        InputEvent::MouseButton { .. }
    ));
    assert!(host.collect_input(motion));
    assert_eq!(host.pending_events.len(), 3);
    assert_eq!(
        host.pending_events[2],
        InputEvent::relative_pointer_motion(RelativePointerMotion::new(1.0, -0.5)?)
    );
    Ok(())
}

#[test]
fn relative_motion_overflow_is_sticky_and_preserves_accepted_tail() -> Result<(), Box<dyn Error>> {
    let mut host = host(1)?;
    let limit = InputEvent::relative_pointer_motion(RelativePointerMotion::new(
        RelativePointerMotion::MAX_DISPLACEMENT,
        0.0,
    )?);
    assert!(host.collect_input(limit));
    let extra = InputEvent::relative_pointer_motion(RelativePointerMotion::new(1.0, 0.0)?);
    assert!(!host.collect_input(extra));
    assert_eq!(host.pending_events, [limit]);
    assert_eq!(
        host.input_failure,
        Some(InputBufferFailure::RelativeMotion(
            RelativePointerMotionError::OutOfRange
        ))
    );
    assert!(!host.collect_input(InputEvent::FocusLost));
    assert_eq!(host.pending_events, [limit]);
    Ok(())
}

#[test]
fn uncaptured_global_device_motion_never_enters_the_window_queue() -> Result<(), Box<dyn Error>> {
    let mut host = host(1)?;
    host.collect_relative_motion((12.0, 4.0))?;
    host.capture.set_focused(true);
    host.collect_relative_motion((15.0, -3.0))?;
    host.collect_relative_motion((f64::NAN, f64::INFINITY))?;
    assert!(host.pending_events.is_empty());
    assert_eq!(host.input_failure, None);
    Ok(())
}

#[test]
fn capture_change_invalidates_old_position_before_click_without_fresh_motion()
-> Result<(), Box<dyn Error>> {
    for (before, after) in [(false, true), (true, false)] {
        let mut host = host(8)?;
        host.collect_cursor(PhysicalPosition::new(100.0, 120.0))?;
        assert!(advance(&mut host)?.pointer.is_some());
        host.collect_capture_change(before, after);
        assert_eq!(host.pending_events, [InputEvent::PointerLeft]);
        // A resize must not revive the pre-capture physical sample either.
        host.collect_resize(PhysicalSize::new(900, 650))?;
        assert_eq!(host.pending_events, [InputEvent::PointerLeft]);
        host.collect_mouse_button(PlatformMouseButton::Left, ElementState::Pressed);
        host.collect_mouse_button(PlatformMouseButton::Left, ElementState::Released);
        let no_motion = advance(&mut host)?;
        assert_eq!(no_motion.pointer, None);
        assert_eq!(no_motion.edges.len(), 2);
        assert!(no_motion.edges.iter().all(|edge| edge.pointer().is_none()));

        host.collect_cursor(PhysicalPosition::new(420.0, 250.0))?;
        host.collect_mouse_button(PlatformMouseButton::Left, ElementState::Pressed);
        let fresh = advance(&mut host)?;
        assert_eq!(fresh.edges.len(), 1);
        assert_eq!(fresh.edges[0].pointer(), fresh.pointer);
        assert_eq!(
            fresh.pointer.ok_or("fresh absolute sample")?.position(),
            sim_engine::LogicalScreenPosition::new(420.0, 250.0)
        );
    }
    Ok(())
}

#[test]
fn unchanged_capture_does_not_cancel_input_but_ownership_change_cancels_a_held_gesture()
-> Result<(), Box<dyn Error>> {
    let mut host = host(4)?;
    host.collect_cursor(PhysicalPosition::new(100.0, 120.0))?;
    host.collect_mouse_button(PlatformMouseButton::Left, ElementState::Pressed);
    assert!(advance(&mut host)?.held);
    for captured in [false, true] {
        host.collect_capture_change(captured, captured);
        assert!(host.pending_events.is_empty());
    }
    host.collect_capture_change(true, false);
    let cancelled = advance(&mut host)?;
    assert!(!cancelled.held);
    assert_eq!(cancelled.pointer, None);
    assert_eq!(cancelled.edges.len(), 1);
    assert_eq!(
        cancelled.edges[0].cancellation_reason(),
        Some(InputCancellationReason::PointerLeft)
    );
    Ok(())
}

#[test]
fn text_focus_boundary_rejects_late_commits_and_keeps_markers_consistent()
-> Result<(), Box<dyn Error>> {
    use crate::input::TextEvent;
    let mut host = host(16)?;
    host.text_enabled = true;
    host.collect_text(TextEvent::Commit("before".into()));
    host.collect_focus_loss();
    host.collect_text(TextEvent::Commit("late".into()));
    assert_eq!(host.pending_text, [TextEvent::Cancel]);
    crate::input::validate_text_order(&host.pending_events, &host.pending_text)?;
    host.pending_text.clear();
    host.pending_events.clear();
    host.collect_text(TextEvent::Commit("still late".into()));
    assert!(host.pending_text.is_empty());
    host.text_focused = true;
    host.collect_text(TextEvent::Commit("after".into()));
    assert_eq!(host.pending_text, [TextEvent::Commit("after".into())]);
    crate::input::validate_text_order(&host.pending_events, &host.pending_text)?;
    Ok(())
}
