# Desktop overlay

[Documentation](../README.md) / Application guides

Use **Display** when clicks should pass through a transparent panel to the
application behind it. Use **Menu** when the panel should receive input.
The whole window changes mode together. This guide targets KDE on Wayland.

Before changing any window rules, try the layout test. From the
[development checkout](../Getting-Started.md#use-the-development-branch)
keep the default `desktop` feature and add `text` for the example.

```bash
cargo test --locked --features text --example desktop_overlay gap_between_controls
```

The test runs without a window. In [main.rs](../../examples/desktop_overlay/main.rs),
`Layout::new` defines the two rectangles used for both drawing and hit testing.
At y = 120, clicks at x = 237 and x = 245 land in the gap between the counter
and editor. Neither should select a control. In a real Menu window the gap
still belongs to the overlay.

The [interactive example](#configure-and-run) requires **external KWin rules**.
Logic neither installs them nor confirms their presence. The host does not
search for another application, inspect its process or follow its window
geometry. A misspelled output name stops startup with `MonitorUnavailable`.

Overlay support starts at Logic 0.3. The published 0.3 host uses registry
Engine 0.6.0 for alpha composition. Ordinary desktop windows stay opaque.

## Configure and run

1. In KDE System Settings, open **Window Management / Window Rules** (or run
   `kcmshell6 kwinrules`). Import
   [overlay.kwinrule](../../examples/desktop_overlay/overlay.kwinrule) and Apply.
2. Edit the placement rule's **Screen** and **Position** for the desired output.
   The fixture uses the first screen and global logical position `(80, 80)`.
   Use `kscreen-doctor -o` to find the output's exact name. Keep the entire
   640 by 240 logical-pixel window within that output.
3. Keep all three rules enabled and above conflicting rules. They match the
   exact app ID `org.simlogic.overlay_probe`. For another application, change
   that ID in all rules and in `DesktopOverlayConfig` together.
4. Run from this checkout. Replace `eDP-1` with the actual output name.

   ```bash
   export LOGIC_OVERLAY_OUTPUT=eDP-1
   cargo run --locked --features text --example desktop_overlay -- "$LOGIC_OVERLAY_OUTPUT"
   ```

In the launching terminal, type `menu` and press Enter. Click the green
counter once and look for `OVERLAY click=1`. Click the brown editor to enable
[text entry](Text-Entry.md). Escape closes the menu. To check passthrough,
send `display` in the terminal and click the same counter position over an
empty area of the desktop. The count should stay unchanged. Send `quit` to
exit. Stdin can be a pipe owned by another application, so it does
not require keyboard focus in the overlay. The example's stdin reader lives
until EOF/process exit; production services should own cancellation and joining.

The placement rule forces Keep Above and KWin's On Screen Display layer
(`layer=8`, `layerrule=2`). The Display title suffix `[SimLogic:Display]`
selects `acceptfocus=false`; `[SimLogic:Menu]` selects `acceptfocus=true`.
Titles are policy markers maintained by the adapter, not application input.
Do not replace or add a conflicting forced title. KWin 6.8.3 reevaluates these
title rules while the window exists. The import format follows
[KWin's rule importer](https://github.com/KDE/kwin/blob/v6.8.3/src/kcms/rules/kcmrules.cpp).

The layer rule is essential to the tested fullscreen behavior; Keep Above
alone is not the same contract. Earlier KWin versions, other compositors and
other operating systems are unqualified. This adapter explicitly rejects X11
and non-Linux backends. On other Wayland compositors, capability reports still
require external KWin configuration; they do not imply that configuration exists.

## Application API

```rust
use sim_logic::prelude::*;

fn main() -> LogicResult {
    let mut desktop = DesktopConfig::new("My overlay", 640.0, 240.0)?;
    desktop.set_overlay(Some(DesktopOverlayConfig::kwin_rules(
        "org.example.my_overlay", "eDP-1",
    )?));
    let _sender = desktop.command_sender();
    // Register WindowControls::default() before starting the event loop.
    // Set WorldBackground to Color::rgba(0.0, 0.0, 0.0, 0.0).
    Ok(())
}
```

`set_overlay` selects transparent alpha automatically. Changing it back to
opaque while leaving an overlay configured returns `TransparencyRequired`.
Fullscreen requests for the overlay itself are rejected: the external rule
owns its placement. The window underneath may independently be fullscreen.

Use `AppResMut<WindowControls>::request_overlay_interaction` inside a System.
The host applies the last request after the logical frame. In headless use it
retains intent and reports `NotSubmitted` without pretending a window exists.
Requests are immediate application-resource changes, not rollbackable Commands.

Display submits an empty pointer input region, disables text/IME and releases
capture. Menu restores the whole-window input region, including transparent
pixels. Opening Menu never asks for keyboard focus or turns on text input:
click-to-focus is compositor policy; call `set_text_input(true)` on an explicit
editor action. Only deliver text while the editor is active and focus is observed.

Closing Menu changes focus eligibility. In the tested KWin session it returned
focus to the underlying app without another click. Logic never names a foreign
window or guarantees which eligible window KWin selects; clicking the intended
underlying app is the explicit way to select it.

## Cancellation and routing

Each actual interaction change queues `InputEvent::InteractionChanged`. The
shared core cancels held keys/buttons in stable order, clears pointer, relative
motion and wheel delivery, and replaces pending text/preedit/paste with Cancel.
`PointerButton` sees cancelled releases, so an interrupted hold cannot click.
The desktop adapter suppresses previously held controls until release, and drops
Display input. A real focus loss also clears the host's physical-key quarantine.

`InteractionChanged` is distinct from `FocusLost`: `FrameInput::focus_lost()`
continues to mean an actual focus boundary. For raw ordered editor input, call
`ModalKeyboard::focus_lost()` on **both** boundaries and dispatch its cancellation
deliveries to the previous owners. The host owns quarantine across interaction
changes; keeping a second quarantine in the raw router would wait for releases
that the host intentionally suppresses. Change the modal scope explicitly.
Headless integrations must apply their own equivalent physical-input policy.
Do not also dispatch unfiltered raw gameplay input beside the modal router.

Cancellation uses the existing bounded input buffer. Overflow stops the host
with `InputCancellationFailed` before applying the new native interaction.
Native input-region failure likewise stops with a typed error.

## External activation

`DesktopConfig::command_sender()` returns a cloneable, nonblocking sender.
`request_overlay_interaction(mode)` accepts **one pending command** and schedules
one matching event-loop wake. It returns `NotRunning`, `Full`, `Busy` or `Closed`
when it cannot enqueue; callers should retain intent or retry with a bounded
policy. Success means enqueued, not applied. Pending work can be lost on exit.
The sender is single-use with its host. Cloning the config shares that
channel. `NotRunning` means the event loop has yet to attach. Startup failure
(including missing `WindowControls`), shutdown and mailbox failure return
`Closed`. Stop retrying that sender. Use a fresh config for a new host.

The native callback consumes the command outside Systems even while rendering
is waiting or occluded. Input cancellation reaches the next logical update.
The Wayland input region becomes effective at a later surface commit, so
`Submitted` is not a guarantee that an occluded/minimized surface has already
committed it. Resume/redraw preserves the policy. No command can revive an
exited host, and this is not a generic asynchronous ECS API.

A global shortcut/portal service belongs to the consumer. After obtaining its
own authorization and activation event, it sends Menu through this handle.
The example tests this boundary using an external stdin producer while the
underlying app has focus. It does **not** register a global key or claim portal
permissions. For ordinary worker data polled at FrameUpdate, see the separate
[bounded queue example](Entities-and-Resources.md#receive-commands-from-another-thread).

## Status, lifecycle and budgets

`WindowControls::overlay_state()` separates requested interaction, last
submission and observed focus. Its capabilities report native request support
for transparency/pointer input, external configuration for monitor placement,
stacking and keyboard eligibility, and unsupported programmatic activation.
`Submitted` does not confirm rule installation, visual alpha or stacking.

The named output must exist uniquely. Missing outputs return `MonitorUnavailable`;
ambiguous names and observed placement on another output are separate errors.
On disable/unplug, compositor relocation can arrive before registry removal,
so either `WrongMonitor` or `MonitorUnavailable` can terminate the host.
It stops without silently adopting another monitor.
This check uses the live Wayland registry, avoiding stale duplicate entries in
winit's per-window monitor cache. Position within the output is owned by the rule.

Resize, fractional DPI and device/surface recovery retain alpha and interaction
policy. Rejected Engine resize preserves the prior renderer resources; the
stock host reports the error and stops rather than drawing at a mismatched
window extent. Healthy device replacement restores retained Logic resources;
that test is not a claim about a real driver reset.

`set_surface_alpha` also works without overlay rules for ordinary transparent
windows. `set_surface_alpha_budget(RenderTargetBudget::new(final_bytes,
peak_bytes))` bounds Engine's transparent attachments (defaults: 256/512 MiB).
At 1x MSAA the nominal allocation is `4 * width * height`; at multisampling
it is `4 * width * height * (1 + samples)`. Replacement peak includes old plus
new resources. These counts exclude swapchain and driver allocations.

The final conversion costs one extra draw and three vertices. Logic reserves
them in source composition admission; application source-pass counts remain
unchanged. Physical render passes increase by one, and Engine's current GPU
timestamps exclude that conversion. `DesktopRunReport::surface_alpha()` reports
requested/selected alpha and retained bytes; it does not measure desktop pixels.
Colors remain straight linear RGBA; image/glyph bytes keep Engine's straight
sRGB contract. Do not premultiply application values a second time.

## Native qualification

On December 10, 2026, an isolated KWin 6.8.3 Wayland session on Linux/Vulkan
verified transparency over black/white content, separate ordinary/maximized/
borderless-fullscreen stacking, pointer and scroll passthrough, click-to-focus,
text entry, automatic focus return, external mode delivery and cancellation
of an in-flight click. Scale 1.0 to 1.25 preserved button hit coordinates.
The test used the rules linked above, not the user's desktop configuration.

A separate native lifecycle fixture presented again after resize, deliberate
alpha-budget rejection and healthy device replacement, restoring retained
geometry/image/text. It also applied the one-slot mailbox command while the
host's presentation-occluded state was set. This last check verifies callback
dispatch without a presentation; it does not claim a minimized surface commit.

Physical multi-monitor placement/unplug, other platforms/compositors, native
PostMultiplied alpha, real device loss and transparent layered 3D+UI remain
unqualified. No overlay performance benchmark or global shortcut registration
is implied. Engine 0.6.0's release also carries a separate performance exception.
