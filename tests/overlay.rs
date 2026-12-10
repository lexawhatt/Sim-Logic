use sim_logic::prelude::*;

#[test]
fn headless_intent_never_fabricates_native_acknowledgement() {
    let mut controls = WindowControls::default();
    assert_eq!(controls.overlay_state(), OverlayWindowState::default());
    controls.set_text_input(true);
    controls.paste_text("pending".into()).unwrap();
    controls.request_overlay_interaction(OverlayInteraction::Display);
    assert!(!controls.text_input());
    controls.request_overlay_interaction(OverlayInteraction::Menu);
    assert!(!controls.text_input());
    assert_eq!(
        controls.pending_overlay_interaction(),
        Some(OverlayInteraction::Menu)
    );
    assert_eq!(
        controls.overlay_state().requested,
        Some(OverlayInteraction::Menu)
    );
    assert_eq!(
        controls.overlay_state().status,
        OverlayRequestStatus::NotSubmitted
    );
    assert_eq!(controls.overlay_state().focused, None);
    assert_eq!(
        controls.overlay_state().capabilities.transparency,
        OverlayCapability::Uninspected
    );
}

#[cfg(feature = "desktop")]
#[test]
fn desktop_defaults_and_external_sender_failures_are_explicit() {
    let mut config = DesktopConfig::default();
    assert_eq!(config.surface_alpha(), RendererSurfaceAlpha::Opaque);
    assert!(config.overlay().is_none());
    let sender = config.command_sender();
    assert_eq!(
        sender.request_overlay_interaction(OverlayInteraction::Menu),
        Err(DesktopCommandSendError::NotRunning)
    );
    assert_eq!(sender, config.command_sender());
    for name in ["", "bad app", "line\nbreak", "α"] {
        assert!(DesktopOverlayConfig::kwin_rules(name, "eDP-1").is_err());
    }
    assert!(DesktopOverlayConfig::kwin_rules("org.test.overlay", "").is_err());
    config.set_overlay(Some(
        DesktopOverlayConfig::kwin_rules("org.test.overlay", "eDP-1").unwrap(),
    ));
    assert_eq!(config.surface_alpha(), RendererSurfaceAlpha::Transparent);
    assert_eq!(
        config.overlay().unwrap().interaction(),
        OverlayInteraction::Display
    );
}
