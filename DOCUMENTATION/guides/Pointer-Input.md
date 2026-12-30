# Pointer input, control origins, and cancellation

[Documentation](../README.md) / Guides

Place a marker where the mouse button went down, even if the cursor has
already moved by the time your game updates. Run this from the
[development checkout](../Getting-Started.md#use-the-development-branch)
with the default `desktop` feature.

```bash
cargo run --locked --example click_to_place
```

Left-click and immediately move the mouse. A blue circle should appear at
the press position on the next fixed tick. Right-click clears all markers.
Escape exits. In [game.rs](../../examples/click_to_place/game.rs), follow
`bind_mouse_button` in `build_application` to `place_markers`. Change
`MAX_MARKERS` from 128 to 3. A fourth click now does nothing until you clear
the markers. The same constant also sets the entity and command limits.

When placement and clear reach the same tick, the example gives clear
priority. A press without a known position does nothing. Spawning and
clearing use [deferred Commands](Runtime.md#immediate-changes-and-deferred-commands).
These rules live in the example, so you can change them without changing
the input bindings.

**Choose the input value that answers your question.** Use `held` for
continuous movement, `pressed` for each new press, and `edges` for gestures
where press and release order matters. An edge is one change of button state.
You can bind the left, right or middle button through `bind_mouse_button`.
Binding the same physical button twice returns `DuplicateMouseBinding` and
preserves its original action. For keyboard movement, see
[Moving Ball](../examples/Moving-Ball.md).

## Position at the click

`FrameInput::pointer()` and `FixedInput::pointer()` return the latest accepted
`Option<PointerSample>`. `None` means that no position is known. Movement does
not need a button binding, and the position persists across frames and ticks.

An `ActionEdge` returned by `pressed` or `released` has its own `pointer()`.
`FrameInput::edges()` exposes presses and releases together in physical event
order. Use it for dragging: a complete press/move/release can fit inside one
frame, and the release edge's pointer remains the endpoint even if later
motion changes the frame's latest pointer.
For a mouse edge, this is the last sample accepted before that particular
button event. Use the edge's sample for clicking: the pointer may move again
before a System reads the frame. Keyboard edges and runtime-generated
cancellation releases have no pointer sample. A mouse edge with no known
position is still a valid action occurrence and carries `None`.

To check this without relying on hand speed, run this program with the
[headless setup](../Getting-Started.md#use-the-development-branch). It sends
three events in one frame. The frame has no fixed tick, but `FrameUpdate`
still receives the press at A and the latest position B.

```rust
use sim_logic::prelude::*;

fn main() -> LogicResult {
    let viewport = LogicalViewport::new(800.0, 600.0)?;
    let a = PointerSample::new(LogicalScreenPosition::new(200.0, 150.0), viewport)?;
    let b = PointerSample::new(LogicalScreenPosition::new(600.0, 450.0), viewport)?;
    let events = [
        InputEvent::pointer_moved(a),
        InputEvent::mouse_button(MouseButton::Left, ButtonState::Pressed),
        InputEvent::pointer_moved(b),
    ];
    let mut app = Application::<u8>::new(AppConfig::default())?;
    app.bind_mouse_button(MouseButton::Left, 1)?;
    let camera = ActiveCamera2d::centered(20.0)?;
    let initial = app.register_world("click", move |world| {
        world.spawn(camera)?;
        Ok(())
    })?;
    app.add_frame_system(move |input: FrameInput<u8>| {
        let press = input.pressed(1).next().expect("expected a left click");
        assert_eq!(press.pointer(), Some(a));
        assert_eq!(input.pointer(), Some(b));
    });

    let mut runner = app.build_headless(initial)?;
    let request = FrameRequest::new(std::time::Duration::ZERO, &events, viewport);
    let report = match runner.advance_frame(request) {
        FrameOutcome::Advanced(report) => report,
        FrameOutcome::Rejected(error) => return Err(error.into()),
    };
    assert!(report.failure().is_none(), "{:?}", report.failure());
    assert_eq!(report.fixed_ticks_attempted(), 0);
    assert_eq!(report.frame_update(), FrameUpdateStatus::Completed);
    Ok(())
}
```

A frame's current viewport does not replace the viewport recorded in a sample.
When a headless host changes geometry around a stationary pointer, it submits
a refreshed `InputEvent::pointer_moved` sample explicitly.
The [public pointer tests](../../tests/pointer_input/runtime.rs) exercise event
order, delayed fixed delivery, pause, and World replacement without a window.

## Delayed input and aim

`FixedInput::edges()` iterates presses and releases across all actions in
collection order. Frames with no tick accumulate edges up to the existing
input limit. Every system in the first consuming tick sees the same sequence.
Later catch-up ticks see no repeats. Skip firing on `edge.is_cancelled()` while
still clearing any ongoing charge or drag. Paused presses do not replay.

Use `edge.pointer()` together with `edge.presented_camera()` to project a click
after the camera has moved or teleported. Both are optional. When available,
`pointer.world_position(camera)?` uses the event's logical viewport. The desktop
host records the last successfully drawn primary camera, including an editor
override. A skipped submission does not replace it. There is no implicit camera
before first presentation, for a stale World, or for a button without a sample.
Custom hosts can call `FrameRequest::with_presented_camera(generation, camera)`.
For clicks inside an additional view the application selects the view and maps
its own UVs. See the [ordered input tests](../../tests/fixed_presentation.rs).

## Runtime bindings

Copy `application.binding_profile()` after setup and register it alongside
`BindingControls::<ActionId>::default()` as Application Resources. Keep your
saved profile separate if the user may cancel an edit. In a settings System,
call `begin_capture()`, then read `captured()` on a later frame. The first fresh
keyboard or mouse press is recorded, including unbound controls. Further button
actions stay suppressed until `cancel_capture()` or `apply(profile)`. Focus loss
cancels capture. Raw text, scroll, motion and profile persistence stay with the host.

`BindingProfile::assign` rejects a conflict and reports the existing action.
To displace it deliberately, call `remove(control)` first. Apply a complete
validated profile at once. The last request takes effect at the start of the
next accepted frame. Entering capture or replacing a profile discards pending
fixed edges and cancels all held actions under the old mapping with
`BindingsChanged`. A button already down stays suppressed until released.
These binding-reset releases have their own allowance, one per supported
control, so replacing a profile still works with a smaller physical event limit.
A rejected frame does not commit a new profile or advance the capture state. See the
[settings example in the public tests](../../tests/runtime_bindings.rs).

## Wheel scrolling

Wheel events need no action binding. Submit
`InputEvent::mouse_wheel(ScrollDelta::lines(x, y)?)` or
`ScrollDelta::pixels(x, y)?` through the same `FrameRequest`. The desktop adapter
preserves fractional wheel lines and divides physical pixel deltas by the
event-time DPI scale. Pixels in the public API are logical pixels. Positive X
is right and positive Y is up; the application's zoom/scroll policy chooses
what that means on screen. Do not multiply wheel displacement by delta time.

`FrameInput::scroll_events()` returns individual `PointerScrollEvent` values.
Each has `delta()` with explicit units and `pointer()` captured at the event,
not at the end of the frame. A missing position is `None`, not the screen center.
Separate events are not added together or converted between lines and pixels.
Both constructors reject non-finite coordinates and absolute values above
1,000,000 in their declared units; even zero deltas count toward the physical
input-event limit.

For camera controls, use `FrameInput::events()` to interleave
`FrameInputEvent::Action(edge)` and `FrameInputEvent::Scroll(scroll)` in their
physical order. A wheel followed by a click can then use the updated camera,
while a click before the wheel still uses the previous view. The merged
iterator allocates no extra buffer. Absolute motion remains the latest pointer
sample: advance an active drag to each mouse/scroll event's position before
handling that event, then to `input.pointer()` after the loop. Keyboard edges
have no pointer and must not cancel such a drag accidentally.

Scroll is frame-only, including during pause. Fixed ticks do not receive it;
it is not retained for a later frame, replayed into a replacement World, or
issued a transition token. A focus-loss boundary discards the entire accepted
frame's wheel batch, before and after that boundary. Rejected input batches
publish no partial wheel changes. All eligible frame Systems see the same
immutable events; application code still owns routing and gesture capture.

See [Frontier](../examples/Territory-Wars.md) for MMB pan, wheel zoom, fixed HUD
exclusion, and event-ordered picking. Existing `edges()`, mouse bindings, and
fixed button delivery are unchanged. Downstream exhaustive matches on
`InputEvent` need `MouseWheel`; desktop error matches need
`DesktopPointerError::Scroll`.

## Which control, and why did it release?

Several physical controls can share one action. For example, bind both Space
and the left mouse button to `Activate`. `edge.control()` distinguishes
`InputControl::Key(PhysicalKeyCode::Space)` from
`InputControl::MouseButton(MouseButton::Left)` without guessing from whether
the edge has a pointer position. A mouse press can legitimately have no known
position, so `pointer().is_some()` is not a substitute for control identity.

An ordinary release and a cancelled interaction both appear in
`input.released(action)`. Check `edge.cancellation_reason()` or
`edge.is_cancelled()` before treating a release as confirmation:

| Release | `cancellation_reason()` | Meaning |
| --- | --- | --- |
| Actual key/button release | `None` | The physical control was released normally. |
| Pointer leaves or becomes unavailable | `Some(InputCancellationReason::PointerLeft)` | End the held mouse interaction without confirming it. Keyboard holds are unaffected. |
| Window loses focus | `Some(InputCancellationReason::FocusLost)` | End held mapped keyboard and mouse interactions without confirming them. |
| Overlay changes mode | `Some(InputCancellationReason::InteractionChanged)` | Release controls owned by the previous mode even if the window still has focus. |
| Bindings change or exclusive button capture starts | `Some(InputCancellationReason::BindingsChanged)` | End interactions associated with the old control mapping. |

For a release-to-confirm interaction, handle cancellation first:

```rust,no_run
# use sim_logic::prelude::*;
# #[derive(Clone, Copy, PartialEq, Eq, Hash)]
# enum Action { Activate }
# fn handle(input: FrameInput<Action>) {
for edge in input.released(Action::Activate) {
    if edge.is_cancelled() {
        // Cancel the interaction belonging to edge.control().
        continue;
    }
    // Finish the ordinary interaction using this edge's event-time sample.
}
# }
```

The application still owns what "cancel" and "finish" mean. This is not
a button widget, drag manager, focus tree, or event consumption
API. All eligible Systems still see the same immutable edge sequence.
An ordinary release is not by itself a valid click: keep track of the matching
eligible press and its target before confirming an interaction.

Cancellation does not erase earlier presses. If a batch contains a press and
then focus loss, `pressed(action)` still contains that press and
`released(action)` contains the cancellation. Earlier queued fixed edges are
also not retrospectively rewritten. Use `FrameInput::edges()` when the order of starting
and cancelling matters; processing every press first and every release later
can change the meaning of several interactions in one batch. A cancelled
release gets its own occurrence identity and transition token like any other
edge; it does not replace or reuse the earlier press token.

Try the scripted [input_cancellation example](../../examples/input_cancellation/main.rs):

```bash
cargo run --locked --no-default-features --example input_cancellation
```

It creates no window, renderer, or font. Four headless frames print each
control, press/release, and cancellation reason. They check ordinary releases,
pointer leave while Space keeps the shared action held, focus loss cancelling
both controls, duplicate cleanup events, and a fresh keyboard press afterward.
The final counters are six presses, three ordinary releases, and three
cancellations. This is a repeatable input diagnostic, not a test of physical
keyboard delivery on a particular desktop.

## Coordinates and the camera

Each immutable `PointerSample` contains a `LogicalScreenPosition` and the
`LogicalViewport` that was current when the sample was collected. Both use
logical pixels. The origin is the top-left of the window content, X increases
rightward, and Y increases downward. Logical pixels account for the window's
scale factor; they are not necessarily physical display pixels.

`PointerSample::new(position, viewport)` rejects a non-finite position with
`PointerSampleError`.
Negative and outside positions are valid and are never clamped.
`position()` and `viewport()` return the stored values.

`sample.world_position(camera)` calls Sim;Engine's depth-zero
`Camera2d::screen_to_world` using the sample's stored geometry and returns its
`Result<Vec2, Camera2dError>`, including projection errors. The application
explicitly chooses the camera. The click-to-place example reads the canonical
`ActiveCamera2d`, which it keeps static, and converts each edge separately:

```rust,no_run
# use sim_logic::prelude::*;
# #[derive(Clone, Copy, PartialEq, Eq, Hash)]
# enum DemoAction { Place }
# fn place(input: FixedInput<DemoAction>, camera: &ActiveCamera2d) -> LogicResult {
for edge in input.pressed(DemoAction::Place) {
    let Some(pointer) = edge.pointer() else {
        continue;
    };
    let position = pointer.world_position(camera.camera())?;
    // Apply the example's object limit before queuing a spawn at position.
}
# Ok(())
# }
```

This helper converts a screen point onto the camera's depth-zero plane. It
does not find a rendered entity or choose an interpolated camera for you.
If the camera moves between event collection and consumption, the camera
passed by the application determines the result. Object hit testing and the
choice of camera history belong to application code.

## Stages, pause, and World replacement

Mouse and keyboard controls can share an action. `held(action)` remains true
as long as any bound physical control for it is down. Every separate physical
press or release still creates its own edge and transition intent. Repeating
a press while that same control is already down creates no additional edge.

Frame edges belong to the current application frame. Fixed edges wait through
frames that run no fixed tick, then appear in the first consuming fixed tick
only. All Systems in that tick can inspect the same immutable edges. The
latest continuous pointer remains available in later catch-up ticks even
though those ticks receive no repeated edges.

Input parameters are stage-specific: `FrameInput` exposes no pointer or
actions in FixedUpdate. `FixedInput` exposes none in FrameUpdate. Neither
physical input parameter is available in Startup. `FrameText` is available
there as an empty stream.
Ordinary stage cleanup clears delivered edges and keeps the application's
continuous pointer state.

Explicit pause and a zero time scale both continue collecting pointer movement
and frame edges. As with keyboard
input, fixed edges are discarded on entering pause and are not queued while
paused. Resuming keeps the current position and held controls without replaying
old clicks.
World replacement likewise clears old causal edges while preserving the
application-owned pointer and held state. The target sees the preserved
continuous state in its later update stages.

## Leaving, resizing, and desktop delivery

`InputEvent::PointerLeft` clears the known position and releases held bound
mouse buttons in Left, Right, Middle order. Each generated release carries
`PointerLeft` as its cancellation reason and has no pointer sample. A repeated
leave creates no additional edges. This event does not release keyboard keys.

`InputEvent::FocusLost` clears the position and releases held mapped keyboard
controls in the portable key catalog's order, followed by mouse buttons in
Left, Right, Middle order. This is not binding order or the order in which
controls were pressed. All generated releases carry the `FocusLost` reason
and no pointer sample. Repeated focus loss, or an ordinary release after a
control has already been cancelled, creates no duplicate edge.

Focus loss is one event, not a persistent core focus flag. Later events in
the same headless batch are still processed: a subsequent new press can hold
the action again. The core does not invent a focus-gained event or decide which
application owns future input; the host controls what it submits.

The desktop adapter queues `PointerLeft` when the cursor leaves or the viewport
becomes zero-sized, and `FocusLost` when the window loses focus. After re-entry
or restoration, a new cursor movement is needed before a position is known.
It ignores all winit synthetic keyboard events and repeated key presses.
Refocusing therefore does not replay a synthetic held-key press; a fresh
physical press is required to hold that action again. These discarded platform
events are different from the logical cancellation releases generated by the
core, which remain visible to Systems.

`FrameInput::focus_lost()` reports the boundary even when no button or key was
held, so opening a pause menu does not depend on finding a cancellation edge.
It is false in later frames and outside FrameUpdate.
`FixedInput::focus_lost()` likewise reports it in every catch-up tick of the
same application frame, letting fixed systems stop cached movement before
FrameUpdate runs. It is false outside FixedUpdate and is not retained for a
later frame if this frame has no fixed tick; cancellation edges retain their
separate first-fixed-tick delivery described above.

The adapter records physical cursor coordinates, extent, and scale in event
order. A delivered resize or scale change refreshes a known stationary
pointer before later button events. Historical click geometry is not rebuilt
from the Window's later state. Invalid coordinates or geometry return a typed
desktop error.

## Relative motion and cursor capture

For a first-person camera, register the optional application resource once:

```rust
use sim_logic::prelude::*;

fn main() -> LogicResult {
    let mut app = Application::<u8>::new(AppConfig::default())?;
    app.register_app_resource(PointerCapture::default())?;
    Ok(())
}
```

A frame system can borrow `AppResMut<PointerCapture>` and call `request_lock()`
on a fresh click, or `release()` when opening a menu. The desktop adapter applies
the request after the logical frame. It tries a locked cursor first, then
confinement; either successful mode hides the cursor. `requested()` is the
application's intent; `status()` and `is_captured()` describe the last backend
acknowledgement. Unsupported capture returns `Unavailable`, keeps the cursor
visible and disables raw motion. An explicit new request can retry it; the
adapter does not retry every frame.

`FrameInput::relative_motion()` returns the accumulated `RelativePointerMotion`
for this frame. Its `x()` and `y()` are raw device displacement, with positive X
rightward and positive Y downward. They are not logical pixels. Apply sensitivity
once, without multiplying by elapsed time. Raw motion is accepted only while the
desktop window is focused and captured. Captured absolute cursor motion and
cursor-leave notifications are ignored, so lock-related warps do not become UI
movement or cancelled clicks.
When actual capture starts or ends, the adapter queues `PointerLeft` before
later button input and clears the old absolute position. This cancels unfinished
mouse gestures. Until a fresh `CursorMoved`, clicks have no position; releasing
capture must not let a click use stale coordinates from before mouse look.

Motion is frame-only: it is zero outside FrameUpdate, resets on the next frame,
and is never replayed in fixed catch-up ticks. Pause does not suppress it; the
application chooses whether its menu or camera should respond. A focus-loss
boundary discards all relative motion in that accepted frame, including later
motion in the same batch. Focus loss also clears capture intent before systems
run. Desktop release is immediate on focus loss, suspension, exit or host drop;
focus regain never requests capture automatically. Opening a menu must explicitly
release capture. A release failure reports `Unavailable`: visibility is restored
and raw input is disabled, but the OS grab state cannot be guaranteed.

Keep the first click that requests capture separate from in-game actions. If a
menu opens or closes in the current input batch, do not apply that batch's earlier
raw motion to the newly active camera. All systems still see the same immutable
frame input; this service does not consume events for them.

Headless tests use the same `PointerCapture` intent without claiming an OS lock,
and inject movement with
`InputEvent::relative_pointer_motion(RelativePointerMotion::new(dx, dy)?)`.
Each coordinate and accumulated frame is finite and bounded to an absolute
`RelativePointerMotion::MAX_DISPLACEMENT`. Invalid sums reject BeginFrame before
input or capture intent changes. Desktop collection coalesces only adjacent raw
samples, preserving button boundaries and the configured queue limit. The
[public capture tests](../../tests/pointer_capture.rs) cover these contracts.

Capture requests are immediate application-resource mutations, not deferred
Commands and not rolled back with a failed command batch. As an application
resource, capture intent survives World replacement; release it explicitly when
travelling to a menu or to a World that should not own mouse look.

Consecutive queued movements may replace only the final queued movement,
including when the queue is full. A key event, button event, pointer leave, or
focus loss separates movement samples and prevents coalescing across that
boundary.

## Bounds and compatibility

`AppConfig::set_input_event_limit` sets three separate bounds with the same
value: physical events in a frame, logical edges generated for that frame,
and logical edges retained for the next fixed delivery. Rebinding has extra
capacity for its own cancellation edges, up to one per supported control.
A low event limit therefore cannot strand held actions when the profile changes.

A single pointer leave can generate up to three release edges. A focus-loss
event can additionally release every held mapped key. Physical event count alone is therefore not
sufficient. The runtime preflights the complete batch before changing held
state or publishing edges. Frame edge limits still apply while paused. A
rejected collection leaves held controls, the pointer, occurrence identities,
and delivery queues unchanged; it does not perform half of a cancellation.
The desktop runner reports such a rejected frame as an error and stops; it does
not silently drop releases or retry with a larger limit.
A desktop buffer error remains a failure even if later movement could
otherwise be coalesced.

`InputEvent` and `ActionEdge` retain lawful `Eq` and `Hash`, including samples
whose coordinates differ only in the sign of zero. Edge equality includes its
physical control and cancellation reason. Downstream exhaustive matches on
`InputEvent` must handle `RelativePointerMotion` and `FocusLost` as well as
`PointerMoved`, `MouseButton`, and `PointerLeft`. Exhaustive error matches also
need `InputCollectionError::RelativeMotion`, `FrameEdgeLimitExceeded` and,
with desktop enabled, `DesktopRunError::Pointer`.

For explicit press/release ownership, use the small
[pointer-button helper](../rendering/Screen-HUD.md#buttons-and-local-input-ownership).
It uses these source/cancellation fields and caller-selected rectangle hits.
It does not consume these snapshots or add an OS pointer grab. Wheel input
and explicit keyboard-focus helpers are available, but their routing remains
application policy. For committed Unicode, editing commands and temporary IME
preedit, read [FrameText in FrameUpdate](Text-Entry.md). Physical keys report
control locations. `FrameText::ordered()` combines raw physical and semantic events
in collection order. Touch and pen are unsupported.
Drawing a `ScreenRectangleVisual` alone still does not capture input.

For buttons that should activate only on release inside the same target,
continue with [button ownership](../rendering/Screen-HUD.md#buttons-and-local-input-ownership).
To make clicks match a paused camera, try [World views](../rendering/World-Views.md).
