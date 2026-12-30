//! One pending native control request and one matching event-loop wake.

use crate::window::OverlayInteraction;
use std::sync::{Arc, Mutex};
use winit::event_loop::EventLoopProxy;

#[derive(Debug)]
pub(super) struct Wake;

#[derive(Default)]
struct State {
    proxy: Option<EventLoopProxy<Wake>>,
    pending: Option<OverlayInteraction>,
    claimed: bool,
    closed: bool,
}

/// Bounded sender for a single desktop host. Clones refer to that same host.
/// Successful enqueue is not native application or focus acknowledgement.
/// No clipboard, ECS, window or renderer handle crosses the thread boundary.
#[derive(Clone, Default)]
pub struct DesktopCommandSender(Arc<Mutex<State>>);

impl std::fmt::Debug for DesktopCommandSender {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("DesktopCommandSender { .. }")
    }
}
impl PartialEq for DesktopCommandSender {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

/// Why a nonblocking external request was not accepted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DesktopCommandSendError {
    /// The desktop loop has not attached yet. Retry only with a bounded application policy.
    NotRunning,
    /// One command is already pending. Retain intent or report busy; do not spin.
    Full,
    /// The short mailbox lock is in use. Retry later; the caller never waits for it.
    Busy,
    /// Startup failed, the host exited or the mailbox failed. This sender is single-use.
    Closed,
}
impl std::fmt::Display for DesktopCommandSendError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "desktop command not queued: {self:?}")
    }
}
impl std::error::Error for DesktopCommandSendError {}

/// Acquired before any fallible startup step. A failed second run on a
/// cloned config must never close the first host's mailbox.
pub(super) struct Startup(DesktopCommandSender);
impl Drop for Startup {
    fn drop(&mut self) {
        self.0.close();
    }
}

impl DesktopCommandSender {
    pub(super) fn claim(&self) -> Result<Startup, DesktopCommandSendError> {
        let mut state = self.0.lock().map_err(|_| DesktopCommandSendError::Closed)?;
        if state.claimed || state.closed || state.proxy.is_some() {
            return Err(DesktopCommandSendError::Closed);
        }
        state.claimed = true;
        Ok(Startup(self.clone()))
    }

    /// Queues one idempotent interaction request and wakes the native loop even
    /// when frames are paused/occluded. Requires registered WindowControls and
    /// an overlay configuration. Consumed at an event-loop boundary, never in a
    /// running System. A queued request may remain unapplied if the host exits.
    pub fn request_overlay_interaction(
        &self,
        interaction: OverlayInteraction,
    ) -> Result<(), DesktopCommandSendError> {
        let mut state = self.0.try_lock().map_err(|error| match error {
            std::sync::TryLockError::WouldBlock => DesktopCommandSendError::Busy,
            std::sync::TryLockError::Poisoned(_) => DesktopCommandSendError::Closed,
        })?;
        if state.closed {
            return Err(DesktopCommandSendError::Closed);
        }
        let proxy = state
            .proxy
            .as_ref()
            .ok_or(DesktopCommandSendError::NotRunning)?
            .clone();
        if state.pending.is_some() {
            return Err(DesktopCommandSendError::Full);
        }
        state.pending = Some(interaction);
        // Keep the slot occupied until its wake is handled. At most one wake is
        // queued, plus the currently executing callback. send_event never runs it inline.
        if proxy.send_event(Wake).is_err() {
            state.closed = true;
            state.pending = None;
            return Err(DesktopCommandSendError::Closed);
        }
        Ok(())
    }

    pub(super) fn attach(
        &self,
        proxy: EventLoopProxy<Wake>,
    ) -> Result<(), DesktopCommandSendError> {
        let mut state = self.0.lock().map_err(|_| DesktopCommandSendError::Closed)?;
        if state.closed || state.proxy.is_some() {
            return Err(DesktopCommandSendError::Closed);
        }
        state.proxy = Some(proxy);
        Ok(())
    }
    pub(super) fn take(&self) -> Result<Option<OverlayInteraction>, DesktopCommandSendError> {
        Ok(self
            .0
            .lock()
            .map_err(|_| DesktopCommandSendError::Closed)?
            .pending
            .take())
    }
    pub(super) fn close(&self) {
        if let Ok(mut state) = self.0.lock() {
            state.closed = true;
            state.proxy = None;
            state.pending = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cloned_config_cannot_take_over_a_starting_mailbox() {
        let sender = DesktopCommandSender::default();
        let guard = sender.claim().unwrap();
        assert!(matches!(
            sender.clone().claim(),
            Err(DesktopCommandSendError::Closed)
        ));
        assert_eq!(
            sender.request_overlay_interaction(OverlayInteraction::Menu),
            Err(DesktopCommandSendError::NotRunning)
        );
        drop(guard);
        assert_eq!(
            sender.request_overlay_interaction(OverlayInteraction::Menu),
            Err(DesktopCommandSendError::Closed)
        );
    }

    #[test]
    fn sender_never_waits_on_a_busy_mailbox_and_close_is_terminal() {
        let sender = DesktopCommandSender::default();
        let guard = sender.0.lock().unwrap();
        assert_eq!(
            sender.request_overlay_interaction(OverlayInteraction::Menu),
            Err(DesktopCommandSendError::Busy)
        );
        drop(guard);
        sender.close();
        assert_eq!(
            sender.request_overlay_interaction(OverlayInteraction::Menu),
            Err(DesktopCommandSendError::Closed)
        );
        assert_eq!(sender.take().unwrap(), None);
    }
}
