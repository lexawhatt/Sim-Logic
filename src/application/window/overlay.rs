//! Headless overlay intent and native submission diagnostics.

/// Whole-window interaction. Text entry remains an explicit WindowControls request.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum OverlayInteraction {
    /// Mouse passes through; the configured platform policy must exclude keyboard focus.
    #[default]
    Display,
    /// Mouse reaches the menu. Clicking it may grant focus; opening it does not request focus.
    Menu,
}

/// How one capability is provided, not proof of its observed desktop behavior.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum OverlayCapability {
    /// No native adapter has inspected the request, including headless use.
    #[default]
    Uninspected,
    /// The adapter submits a supported native request without visual acknowledgement.
    NativeRequest,
    /// Requires the documented external KWin rules; Logic cannot confirm their installation.
    ExternalConfiguration,
    /// This adapter does not implement the capability.
    Unsupported,
}

/// Independently reported overlay capabilities. No aggregate success is implied.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct OverlayCapabilities {
    /// Native transparent window plus the separately diagnosed Engine alpha policy.
    pub transparency: OverlayCapability,
    /// Whole-window pointer input-region changes.
    pub pointer_passthrough: OverlayCapability,
    /// Placement on the named output; compositor rules supply the position within it.
    pub monitor_placement: OverlayCapability,
    /// Keeping above other windows, subject to the documented compositor/rule qualification.
    pub stacking: OverlayCapability,
    /// Display-mode focus exclusion and menu click-to-focus eligibility.
    pub keyboard_policy: OverlayCapability,
    /// Programmatic focus activation. Menu clicks do not require this capability.
    pub focus_activation: OverlayCapability,
}

/// An overlay request that could not be submitted. No opaque fallback is attempted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OverlayFailure {
    /// No overlay configuration was supplied to this desktop host.
    NotConfigured,
    /// The selected external KWin policy requires a Wayland host.
    UnsupportedBackend,
    /// Register WindowControls before running an overlay or external-command host.
    MissingWindowControls,
    /// An overlay must request transparent alpha; opaque output is never substituted.
    TransparencyRequired,
    /// Fullscreen mode conflicts with externally owned overlay placement.
    ConflictingWindowMode,
    /// The explicitly named output is absent, including after unplugging it.
    MonitorUnavailable,
    /// More than one output has the requested name; no index-based guess is made.
    AmbiguousMonitor,
    /// The compositor placed the window on a different output; no silent fallback.
    WrongMonitor,
    /// The native input-region request failed. The host stops instead of retaining unsafe input.
    PointerHitTestFailed,
    /// Input cancellation could not fit the bounded input buffer; the host stops before submission.
    InputCancellationFailed,
}

impl std::fmt::Display for OverlayFailure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "overlay request unavailable: {self:?}")
    }
}

impl std::error::Error for OverlayFailure {}

/// Last attempted native input-region/title submission, independent of desired state.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum OverlayRequestStatus {
    /// No native operation has been attempted.
    #[default]
    NotSubmitted,
    /// Input region and policy title were sent. External rules and desktop behavior
    /// are not confirmed; inspect capabilities and observed focus separately.
    Submitted(OverlayInteraction),
    /// Submission failed; the desired interaction remains available for diagnostics.
    Unavailable(OverlayFailure),
}

/// Bounded snapshot of intent, submission, capabilities and actual focus events.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct OverlayWindowState {
    /// Latest application intent, including requests not yet submitted or rejected.
    pub requested: Option<OverlayInteraction>,
    /// Last native submission outcome; headless never fabricates success.
    pub status: OverlayRequestStatus,
    /// Capability-specific support and external-configuration requirements.
    pub capabilities: OverlayCapabilities,
    /// Last observed native focus state; None before native inspection.
    pub focused: Option<bool>,
}
