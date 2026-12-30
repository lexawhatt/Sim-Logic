//! Runtime profile replacement and exclusive physical button capture.

use super::{
    ALL_MOUSE_BUTTONS, Action, ActionBindings, ButtonState, InputControl, InputEvent,
    SUPPORTED_PHYSICAL_KEY_COUNT, mouse_button_index, physical_key_index,
};
use std::{error::Error, fmt};

/// A complete, editable mapping from supported physical buttons to actions.
/// Start with [`crate::app::Application::binding_profile`] or an empty default.
#[derive(Debug, Clone)]
pub struct BindingProfile<A: Action>(pub(crate) ActionBindings<A>);

impl<A: Action> Default for BindingProfile<A> {
    fn default() -> Self {
        Self(ActionBindings::default())
    }
}

/// A conflicting assignment. The original profile is unchanged.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BindingConflict<A: Action> {
    /// Control already assigned to another action.
    pub control: InputControl,
    /// Action that would be displaced.
    pub existing: A,
}
impl<A: Action> fmt::Display for BindingConflict<A> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "control {:?} is already assigned to another action",
            self.control
        )
    }
}
impl<A: Action + fmt::Debug> Error for BindingConflict<A> {}

impl<A: Action> BindingProfile<A> {
    /// Looks up a key or mouse button.
    pub fn action(&self, control: InputControl) -> Option<A> {
        self.0.control_action_for(control)
    }

    /// Assigns an unused control. Repeating the same assignment is harmless.
    /// To explicitly displace an existing binding, remove it first.
    pub fn assign(&mut self, control: InputControl, action: A) -> Result<(), BindingConflict<A>> {
        let slot = self.slot(control);
        if let Some(existing) = *slot
            && existing != action
        {
            return Err(BindingConflict { control, existing });
        }
        *slot = Some(action);
        Ok(())
    }

    /// Unbinds one control, leaving any aliases untouched.
    pub fn remove(&mut self, control: InputControl) -> Option<A> {
        self.slot(control).take()
    }

    fn slot(&mut self, control: InputControl) -> &mut Option<A> {
        match control {
            InputControl::Key(k) => &mut self.0.by_key[physical_key_index(k)],
            InputControl::MouseButton(b) => &mut self.0.by_mouse[mouse_button_index(b)],
        }
    }
}

/// Optional Application Resource for settings systems. Register a default
/// value and use `AppResMut<BindingControls<A>>` to edit it. Changes take effect
/// before the next accepted frame, including while paused, across Worlds.
/// Raw text/IME routing remains the application's responsibility.
#[derive(Debug)]
pub struct BindingControls<A: Action> {
    pub(super) pending: Option<BindingProfile<A>>,
    pub(super) capturing: bool,
    pub(super) captured: Option<InputControl>,
}

impl<A: Action> Default for BindingControls<A> {
    fn default() -> Self {
        Self {
            pending: None,
            capturing: false,
            captured: None,
        }
    }
}

impl<A: Action> BindingControls<A> {
    /// Suppresses action buttons starting next frame. Only the first fresh
    /// press is recorded. Further presses stay suppressed until cancel or apply.
    pub fn begin_capture(&mut self) {
        self.captured = None;
        self.capturing = true;
    }
    /// The first fresh physical press, including unbound controls.
    pub fn captured(&self) -> Option<InputControl> {
        self.captured
    }
    /// Whether capture is requested or active.
    pub fn is_capturing(&self) -> bool {
        self.capturing
    }
    /// Exits capture without changing the profile. Held buttons must be released
    /// before they can trigger an action again.
    pub fn cancel_capture(&mut self) {
        self.capturing = false;
        self.captured = None;
    }
    /// Atomically requests a complete replacement. Last request wins.
    /// Like entering capture, this cancels held actions under the old bindings
    /// and discards undelivered fixed edges before collecting fresh input.
    /// These cancellations have separate capacity for one per supported
    /// control, even with an application input event limit of one.
    pub fn apply(&mut self, profile: BindingProfile<A>) {
        self.cancel_capture();
        self.pending = Some(profile);
    }
}

const BUTTONS: usize = SUPPORTED_PHYSICAL_KEY_COUNT + ALL_MOUSE_BUTTONS.len();

#[derive(Clone, Copy, Debug, Default)]
struct Button {
    down: bool,
    quarantined: bool,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Routing {
    buttons: [Button; BUTTONS],
    pub(super) capturing: bool,
    pub(super) captured: Option<InputControl>,
}

impl Default for Routing {
    fn default() -> Self {
        Self {
            buttons: [Button::default(); BUTTONS],
            capturing: false,
            captured: None,
        }
    }
}

impl Routing {
    // Editors see physical keys, including unbound and quarantined ones.
    pub(super) fn down_keys(&self) -> [bool; SUPPORTED_PHYSICAL_KEY_COUNT] {
        std::array::from_fn(|index| self.buttons[index].down)
    }

    pub(super) fn begin(&mut self, capturing: bool, reset: bool) {
        self.capturing = capturing;
        self.captured = None;
        if reset {
            for button in &mut self.buttons {
                button.quarantined = button.down;
            }
        }
    }

    // Used identically for preflight and commit. Even unbound presses must be
    // remembered so a later reassignment cannot turn autorepeat into a press.
    pub(super) fn deliver(&mut self, event: InputEvent) -> bool {
        let (control, state, index) = match event {
            InputEvent::Key { key, state } => {
                (InputControl::Key(key), state, physical_key_index(key))
            }
            InputEvent::MouseButton { button, state } => (
                InputControl::MouseButton(button),
                state,
                SUPPORTED_PHYSICAL_KEY_COUNT + mouse_button_index(button),
            ),
            InputEvent::PointerLeft => {
                self.buttons[SUPPORTED_PHYSICAL_KEY_COUNT..].fill(Button::default());
                return true;
            }
            InputEvent::InteractionChanged | InputEvent::FocusLost => {
                if matches!(event, InputEvent::FocusLost) {
                    // A fresh press later in this same batch belongs to normal
                    // routing, exactly as it would after a frame boundary.
                    self.capturing = false;
                    self.captured = None;
                }
                self.buttons.fill(Button::default());
                return true;
            }
            _ => return true,
        };
        let button = &mut self.buttons[index];
        let pressed = state == ButtonState::Pressed;
        if self.capturing && pressed && !button.down && self.captured.is_none() {
            self.captured = Some(control);
        }
        let deliver = !self.capturing && !button.quarantined;
        button.down = pressed;
        button.quarantined = pressed && !deliver;
        deliver
    }
}
