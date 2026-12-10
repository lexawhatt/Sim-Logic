//! Native overlay policy using explicitly installed KWin rules.

use crate::window::{OverlayCapabilities, OverlayCapability, OverlayFailure, OverlayInteraction};
use winit::{event_loop::ActiveEventLoop, window::Window};

/// Creation-time overlay policy for the existing one-window Wayland host.
///
/// Install the documented KWin rules before running. Rules own ordinary-window
/// stacking, focus eligibility and position within the explicitly named output.
/// Their installation is not detected or acknowledged by Logic. Fullscreen
/// stacking is qualified only for the documented KWin rules/version;
/// programmatic focus activation is unsupported.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DesktopOverlayConfig {
    application_id: String,
    output_name: String,
    interaction: OverlayInteraction,
}

/// Invalid overlay identity. Validation performs no native work.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DesktopOverlayConfigError {
    /// Use 1..=128 ASCII letters/digits/dot/underscore/hyphen for the exact rule identity.
    InvalidApplicationId,
    /// Use a nonempty output name of at most 128 UTF-8 bytes with no control characters.
    InvalidOutputName,
}

impl std::fmt::Display for DesktopOverlayConfigError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "invalid overlay configuration: {self:?}")
    }
}
impl std::error::Error for DesktopOverlayConfigError {}

impl DesktopOverlayConfig {
    /// Selects external KWin rules and one exact output name. Starts in Display.
    /// Names must identify exactly one current output; disappearance is fatal,
    /// never a silent move to another display. No rules are installed by this call.
    pub fn kwin_rules(
        application_id: impl Into<String>,
        output_name: impl Into<String>,
    ) -> Result<Self, DesktopOverlayConfigError> {
        let application_id = application_id.into();
        let output_name = output_name.into();
        if application_id.is_empty()
            || application_id.len() > 128
            || !application_id
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
        {
            return Err(DesktopOverlayConfigError::InvalidApplicationId);
        }
        if output_name.is_empty()
            || output_name.len() > 128
            || output_name.chars().any(char::is_control)
        {
            return Err(DesktopOverlayConfigError::InvalidOutputName);
        }
        Ok(Self {
            application_id,
            output_name,
            interaction: OverlayInteraction::Display,
        })
    }

    /// Sets initial interaction. Menu allows click-to-focus through external rules;
    /// this never requests focus or enables text entry by itself.
    pub fn set_interaction(&mut self, interaction: OverlayInteraction) -> &mut Self {
        self.interaction = interaction;
        self
    }
    /// Returns the exact Wayland app ID used by the external rules.
    pub fn application_id(&self) -> &str {
        &self.application_id
    }
    /// Returns the explicitly selected output name.
    pub fn output_name(&self) -> &str {
        &self.output_name
    }
    /// Returns the initial interaction policy.
    pub const fn interaction(&self) -> OverlayInteraction {
        self.interaction
    }
}

pub(super) const fn capabilities() -> OverlayCapabilities {
    OverlayCapabilities {
        transparency: OverlayCapability::NativeRequest,
        pointer_passthrough: OverlayCapability::NativeRequest,
        monitor_placement: OverlayCapability::ExternalConfiguration,
        stacking: OverlayCapability::ExternalConfiguration,
        keyboard_policy: OverlayCapability::ExternalConfiguration,
        focus_activation: OverlayCapability::Unsupported,
    }
}

pub(super) fn title(title: &str, interaction: OverlayInteraction) -> String {
    let suffix = match interaction {
        OverlayInteraction::Display => "Display",
        OverlayInteraction::Menu => "Menu",
    };
    format!("{title} [SimLogic:{suffix}]")
}

pub(super) fn validate_backend(event_loop: &ActiveEventLoop) -> Result<(), OverlayFailure> {
    #[cfg(target_os = "linux")]
    {
        use winit::platform::wayland::ActiveEventLoopExtWayland;
        if event_loop.is_wayland() {
            return Ok(());
        }
    }
    let _ = event_loop;
    Err(OverlayFailure::UnsupportedBackend)
}

pub(super) fn validate_output(
    event_loop: &ActiveEventLoop,
    window: &Window,
    config: &DesktopOverlayConfig,
) -> Result<(), OverlayFailure> {
    // Use the live registry, not Window's cache: winit 0.30 can retain duplicate
    // wl_output handles there and remove only one when an output disappears.
    let mut matches = event_loop
        .available_monitors()
        .filter(|monitor| monitor.name().as_deref() == Some(config.output_name()));
    let selected = matches.next().ok_or(OverlayFailure::MonitorUnavailable)?;
    if matches.any(|monitor| monitor != selected) {
        return Err(OverlayFailure::AmbiguousMonitor);
    }
    // Wayland supplies current_monitor after surface enter. Do not fabricate
    // placement confirmation while it is unavailable.
    if let Some(current) = window.current_monitor()
        && current.name().as_deref() != Some(config.output_name())
    {
        return Err(OverlayFailure::WrongMonitor);
    }
    Ok(())
}

pub(super) fn submit(
    window: &Window,
    base_title: &str,
    interaction: OverlayInteraction,
) -> Result<(), OverlayFailure> {
    window
        .set_cursor_hittest(interaction == OverlayInteraction::Menu)
        .map_err(|_| OverlayFailure::PointerHitTestFailed)?;
    window.set_title(&title(base_title, interaction));
    // Wayland input regions are double-buffered. A redraw ensures a later
    // surface commit; this is a request, not compositor acknowledgement.
    window.request_redraw();
    Ok(())
}

impl<A: crate::input::Action> super::DesktopHost<A> {
    pub(super) fn collect_interaction_change(&mut self) {
        use crate::input::InputEvent;
        self.pending_text.clear();
        self.pending_events
            .retain(|event| !matches!(event, InputEvent::Text { .. }));
        self.collect_text(crate::input::TextEvent::Cancel);
        self.ime_enabled = false;
        self.modifiers = winit::keyboard::ModifiersState::empty();
        self.release_capture();
        if self.collect_input(InputEvent::InteractionChanged) {
            for (suppressed, held) in self.suppressed_keys.iter_mut().zip(&mut self.held_keys) {
                *suppressed |= *held;
                *held = false;
            }
            for (suppressed, held) in self.suppressed_mouse.iter_mut().zip(&mut self.held_mouse) {
                *suppressed |= *held;
                *held = false;
            }
            self.pointer_geometry.cursor_left();
        }
    }

    pub(super) fn synchronize_overlay(&mut self) -> Result<(), OverlayFailure> {
        use crate::window::{OverlayRequestStatus, WindowControls};
        let Some(requested) = self
            .runner
            .app_resource::<WindowControls>()
            .and_then(WindowControls::pending_overlay_interaction)
        else {
            return Ok(());
        };
        if self.config.overlay.is_none() {
            self.runner.with_window_controls(|controls| {
                controls.acknowledge_overlay(OverlayRequestStatus::Unavailable(
                    OverlayFailure::NotConfigured,
                ))
            });
            return Ok(());
        }
        if self.window.is_none() {
            return Ok(());
        }
        if self.overlay_interaction != Some(requested) {
            self.collect_interaction_change();
            if self.input_failure.is_some() {
                self.runner.with_window_controls(|controls| {
                    controls.acknowledge_overlay(OverlayRequestStatus::Unavailable(
                        OverlayFailure::InputCancellationFailed,
                    ));
                });
                return Err(OverlayFailure::InputCancellationFailed);
            }
            let Some(window) = self.window.as_ref() else {
                return Ok(());
            };
            if let Err(error) = submit(window, &self.config.title, requested) {
                self.runner.with_window_controls(|controls| {
                    controls.acknowledge_overlay(OverlayRequestStatus::Unavailable(error))
                });
                self.capture_overlay_state();
                return Err(error);
            }
            self.overlay_interaction = Some(requested);
            self.surface_waiting = false;
        }
        self.runner.with_window_controls(|controls| {
            if requested == OverlayInteraction::Display {
                controls.set_text_input(false);
            }
            controls.acknowledge_overlay(OverlayRequestStatus::Submitted(requested));
        });
        self.synchronize_text_input();
        self.capture_overlay_state();
        Ok(())
    }

    pub(super) fn capture_overlay_state(&mut self) {
        if let Some(controls) = self.runner.app_resource::<crate::window::WindowControls>() {
            self.report.overlay = controls.overlay_state();
        }
        if let Some(renderer) = &self.renderer {
            self.report.surface_alpha = Some(super::DesktopSurfaceAlpha {
                requested: renderer.requested_surface_alpha(),
                selected: renderer.surface_alpha_mode(),
                allocation_bytes: renderer.surface_alpha_allocation_bytes(),
            });
        }
    }

    pub(super) fn check_overlay_output(
        &mut self,
        event_loop: &ActiveEventLoop,
    ) -> Result<(), OverlayFailure> {
        if let (Some(window), Some(config)) = (&self.window, &self.config.overlay)
            && let Err(error) = validate_output(event_loop, window, config)
        {
            self.runner.with_window_controls(|controls| {
                controls
                    .acknowledge_overlay(crate::window::OverlayRequestStatus::Unavailable(error))
            });
            self.capture_overlay_state();
            return Err(error);
        }
        Ok(())
    }
}
