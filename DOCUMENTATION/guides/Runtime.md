# How the runtime works

[Documentation](../README.md) / Guides

Why can a score be correct in memory while the results screen still has
nothing to show? Follow one point through a change of World. From the
[development checkout](../Getting-Started.md#use-the-development-branch),
run the example without a window.

```bash
cargo run --locked --no-default-features --example two_worlds
```

The last two lines both show `score=1`, but only the third frame shows
`shown=Some(1)`. Open [two_worlds.rs](../../examples/two_worlds.rs) at
the loop over `frames`. After the call to `report.fixed_ticks_attempted()`,
add `println!("{:?}", report.frame_update());` and run the example again.

1. **Completed.** The program supplies a Space press. One fixed System
   produces a point and the next adds it to the score. FrameUpdate runs in
   the play World.
2. **SkippedForTransition.** Enter replaces the World during a fixed tick.
   The new room already owns a `Results` value. Its screen update has yet
   to run.
3. **Completed.** The new World's `show` System runs and copies the surviving
   score into `Results`.

To reproduce a common setup mistake, replace
`app.add_frame_system_for(end, show)?;` with `app.add_frame_system(show);`.
The initial World now fails to start because `show` requires `Results` there
too. Restore the scoped registration before continuing.

Start with [how the functions get their data](#objects-data-and-functions)
or jump to [update order](#update-order), [pausing](#pause-and-exit) or
[reading a failed frame](#drawing-and-diagnosing-failures). The
[Moving Ball lesson](../examples/Moving-Ball.md) uses the same stages with
a window and the default `desktop` feature.

## Objects, data, and functions

A ball is one **entity**. Its position, color and speed can live in separate
**components**, ordinary Rust values attached to that entity. A **System**
is a function that reads or changes the matching data. For example, movement
can update positions without knowing how balls are drawn. Together these
three terms give the name Entity Component System (ECS).

`Query<&mut Transform2d, With<Player>>` means "give me the positions of enabled
managed entities carrying `Player`, and let me change them". `Single` instead
requires exactly one match; zero or multiple matches fail before the System
body runs. Use `Query::single()` when your System should handle those cases.

Use the types from `sim_logic::prelude`, not raw Bevy queries or commands.
Sim;Logic checks that handles belong to the active World and limits structural
work. A saved `LogicEntity` is not a permanent save-file ID: replacing its World
invalidates the handle.

A resource is one shared value rather than one value per entity:

| Access | Owner | Survives World replacement? |
| --- | --- | --- |
| `Res<T>` / `ResMut<T>` | The current World | No |
| `AppRes<T>` / `AppResMut<T>` | The Application | Yes, without cloning |

Insert World Resources through `WorldBuilder::insert_resource`. Register
Application Resources once with `Application::register_app_resource` before
starting. Factories and Startup cannot read or change live Application
Resources. Use `#[derive(Resource)]` on a World Resource. The derive adds
Bevy's storage marker. Inserting a manual implementation without that marker
returns `ComponentApprovalError::MissingResourceMarker`.

## Choose which Worlds run a System

A global `add_fixed_system(count)` runs in every World. In the example,
`start` and `end` are handles returned by `register_world`. Use
`app.add_fixed_system_for(start, count)?` to handle points only in the play
room and `app.add_frame_system_for(end, show)?` to display them only on the
results screen. That lets `show` request `ResMut<Results>` unconditionally.

A factory is the function that creates a World each time the application
enters it. Reentering the same room creates a fresh set of entities and World
Resources. Store persistent values like the score in
[Application Resources](Entities-and-Resources.md#choose-where-shared-state-lives).

For any stage, including Startup, use `add_system_for(world, stage, system)?`
or `add_fallible_system_for(world, stage, system)?`. The fixed and frame
shortcuts also have fallible forms. The factory handle must belong to this
Application. Each World generation receives new instances of the matching
Systems in their original registration order.

`app.schedule(stage)` lists all registrations. After startup,
`runner.schedule(stage)` lists just those for the active World. Each entry's
`location` contains the stage, zero-based index, System name and optional
factory scope. Filtering keeps the original indices, so two identically named
closures remain distinguishable. Inspect `parameters` for the type, storage
kind, optional Resource access and whether an argument can write. A query
can include both read-only and mutable fields.

## Diagnose setup errors

- `try_add_system(stage, system)?`, `try_add_fallible_system` and scoped
  registrations report parameter errors immediately. They leave the lists
  unchanged on rejection. The fluent global methods retain the first error
  and report it when building the runner, before calling a factory.
- Both input parameters must use the Application's action type. Neither is
  available in Startup. Each is empty in the other update stage. `FrameText`
  is empty in Startup and FixedUpdate. Use `FixedTime` in FixedUpdate and
  `FrameTime` or `FrameViewport` in FrameUpdate.
- Replace a conflicting `Res<T>` and `ResMut<T>` pair with one `ResMut<T>`.
  Application Resources work the same way. Read earlier events through
  `EventWriter::iter` when also writing that channel. A System can borrow the
  command queue only once. Bevy still checks component query aliasing, which
  may depend on filters and can panic during initialization.
- The builder checks Application Resource registrations before any factory.
  A missing type identifies its first requesting System, including the
  registration index and scope, even if the initial World uses another scope.
  A forbidden Startup request carries the same information. During candidate
  preparation, a forbidden FrameUpdate write to a transform or camera instead
  identifies the concrete World being prepared and the original stage index.
- Each candidate checks required Startup World Resources before Startup and
  required update Resources after Startup Commands commit. A missing resource
  reports `SystemSetupError::MissingWorldResource` with the factory name and
  offending registration. A failed replacement keeps the old World active.
  Use `Option<Res<T>>` or `Option<ResMut<T>>` when absence is part of the rule.
  Ordinary updates never run as a preflight. For example, a `Single` query
  can still fail when its System runs. Inspect `SystemRunFailure::kind()` to
  distinguish an execution failure, a returned error, event delivery or a
  runtime invariant. `location()` includes the active factory and stage index.

## Window modes, cursor shapes, and keyboard keys

`DesktopConfig::set_window_mode(WindowMode::BorderlessFullscreen(
FullscreenMonitor::Automatic))` requests borderless fullscreen at startup.
`Windowed` is the default. Automatic delegates monitor choice to the window
manager; Current and Primary require that exact reported monitor and reject
the request if it is unavailable. No exclusive video-mode switch is performed.

For runtime changes, register `WindowControls::default()` as an Application
Resource, then call `request_mode` / `request_cursor` through
`AppResMut<WindowControls>`. The desktop host applies pending values after the
logical frame; last request wins, with no growing queue. These are immediate
application-resource requests, not transactional Commands. They survive World
replacement. Headless tests retain intent without fabricating an OS result.

`mode_status()` reports NotSubmitted, Submitted(mode), or Unavailable(reason).
Submitted means sent to the OS: window managers can apply it asynchronously or
ignore it, and winit does not provide visual-completion confirmation. Startup
monitor failure returns `DesktopRunError::WindowMode`; runtime failure is visible
on the service without stopping the application. Resize/DPI events still use the
normal renderer and pointer-geometry path.

CursorShape includes Default, Pointer, Text, Crosshair, Grab/Grabbing, resize,
and other standard cursors. Unavailable theme shapes may fall back to Default;
`submitted_cursor()` describes the request, not theme pixels. This does not change
PointerCapture's ownership of visibility and capture. Returning to Default when
hover ends is application policy. Opening external URLs also remains an explicit
application platform action, not an operation of the renderer.

The portable key catalog includes all A-Z letters, digits 0-9, F1-F12, arrows,
Tab, editing/navigation keys, left/right modifiers, common punctuation,
international physical keys, and a distinct numeric keypad. Keys are physical
locations, not text characters or IME input. Aliases, repeat suppression,
source identities, bounded edges and focus-loss cancellation are unchanged.
Bind F11 explicitly if your application wants that shortcut.

## Update order

A **frame** is one call to the application loop. A **tick** advances the
simulation by a fixed interval. If the interval is 10 ms, a frame with 25 ms
of elapsed time starting from zero runs two ticks and carries 5 ms forward.
With another 5 ms, the next frame runs one tick. This assumes normal speed,
no pause and enough catch-up capacity.

A **stage** is an ordered list of Systems. They run sequentially in the
order you register them. This includes standard helpers such as movement.

1. Build an isolated World through its registered factory, run `Startup`, and
   validate that it can produce a render snapshot.
2. For each application frame, collect input and calculate the fixed work due.
3. Run zero or more `FixedUpdate` ticks, applying queued Commands after each
   completed tick.
4. Run `FrameUpdate` once, then apply its Commands.
5. Extract visual state and, on desktop, give it to Sim;Engine for drawing.

This is the normal path. A failed stage, fixed-stage replacement request, or
application exit can stop the remaining stages. Startup belongs to each World
candidate, not just the first World in the application.

For example, register acceleration before velocity when position should use
the newly updated velocity. Register camera following after movement when the
camera should follow the result of that tick. Adding a helper twice runs it
twice; components such as `LinearVelocity2d` are inert without their helper or
your own System.

## Immediate changes and deferred Commands

Changing a borrowed component or resource is immediate. Later Systems in the
same stage see the new value. Creating an entity, changing which components
it has, disabling it, or despawning it instead goes through `Commands`.

A stage barrier is simply the point after all Systems in one stage invocation
have finished. Commands become visible there, not after each individual
System. A projectile spawned during one fixed tick cannot move through an
ordinary query until a later tick. A despawned target remains queryable until
the barrier; collision code must account for multiple hits in the same tick.

The complete structural batch is checked before it changes the World. A
failed System or rejected batch discards queued structural and application
control changes. Do not confuse this with rolling back the whole stage:
component edits, resource edits, and external effects already performed by
Systems are not undone.

`Commands::insert` can add or replace approved components. `remove::<T>`
removes the named component without deleting the entity. `disable` keeps all
data but excludes the entity from ordinary queries, overlap checks, and
drawing. Keep its handle if you need to enable it later. Disabled entities
still count toward the configured entity limit.

Command and entity limits are explicit in `AppConfig`. Propagate enqueue
errors with `?` and inspect frame reports; accepting an enqueue does not yet
mean its batch will commit. `LogicResult` is optional shorthand for combining
several error types, not a requirement for your Systems.

## Fixed time and smooth drawing

`FixedUpdate` receives the same configured duration on each tick through
`FixedTime`. The default step is approximately 1/60 second, with at most eight
catch-up ticks per application frame. Catch-up means doing several fixed
updates after a slow frame; excess whole ticks are dropped and reported so
one late frame cannot request unlimited work.

`FrameUpdate` receives the frame's unscaled wall duration through `FrameTime`.
Use it for application controls and presentation changes that should not wait
for the next simulation tick. Canonical `Transform2d` and `ActiveCamera2d`
mutation belongs to fixed updates; requesting mutable access to either in
FrameUpdate is rejected. Structural replacement through Commands remains
available.

For smooth drawing, Sim;Logic stores the previous and current fixed positions
and camera centers. Extraction draws between them using the unused fraction
of a fixed step. It never writes that smoothed value back into simulation
state. Collision and model calculations should read the canonical components,
not the rendered positions.

Use `Transform2d::teleport` and `ActiveCamera2d::teleport_center` for deliberate
jumps that should not be interpolated. Teleporting an object does not
automatically teleport its camera.

## Input and typed events

Physical keys and left, right, and middle mouse buttons are mapped to your
action enum. `digital_axis` returns the raw two-dimensional direction;
`normalized_digital_axis` gives a constant-speed
direction and safely returns zero for idle input. Binding WASD and arrows to
one action axis does not run movement by itself.

Held state answers "is any bound control down?". An edge records a particular
press or release. `has_press_occurrence` checks for at least one press without
consuming it; `pressed` iterates all occurrences. Two physical controls mapped
to the same action can produce two edges, even while the action remains held
throughout.

Frame input lasts for its application frame. Fixed edges wait through
zero-tick frames and are delivered to the first consuming fixed tick, not
repeated for every catch-up tick. Multiple Systems in that tick can read the
same snapshot. Application-controlled pause has the special rules below.

Both input parameters expose the latest pointer sample through `pointer()`.
Mouse edges also retain their own sample from the time of that button event,
including its logical viewport. Use the edge's sample when a click should
refer to its original position. The [pointer guide](Pointer-Input.md) explains
coordinate conversion, leave events, stage isolation, and the input bounds.

Typed events are small `Copy` values sent with `EventWriter<E>`. Later Systems
in the same stage invocation see them through `EventReader<E>`; reads do not
consume the records. They do not automatically cross into another stage or
tick. A reader registered before a writer will not be called again to see the
new event. A failed send stops that stage's successful commit even if its
returned error was ignored.

## Pause and exit

`Commands::set_paused(true)` pauses fixed simulation at the successful stage
barrier. Remaining catch-up ticks stop, but FrameUpdate, input collection,
extraction, and drawing continue. This is why a pause-toggle System normally
belongs in FrameUpdate: it must still run to resume the application.

`FrameTime::is_paused()` is the value at FrameUpdate entry. All Systems in that
invocation see the same value, even if an earlier one queued a change. Within
one batch the last requested pause value wins, and each call uses one command
slot. Failed batches discard the change; Startup cannot request it.

Entering pause snaps interpolation to the current state. Previously
accumulated fixed time is kept, but paused wall time is not added. Resuming in
FrameUpdate makes retained ticks eligible on the next frame, not retroactively
in the current one. Press and release edges collected while paused remain
FrameInput-only; they do not replay into FixedInput after resume. Held state
still persists.

A zero time scale also pauses fixed simulation. It discards pending fixed
edges and lets FrameUpdate respond to unscaled wall time. Restore a positive
scale to run fixed ticks again. An explicit pause must also be released. Both
`runner.is_paused()` and `FrameTime::is_paused()` reflect the combined state.
Scaling rounds to the nearest nanosecond (ties upward) and carries the
fractional remainder across frames, pauses and scale changes. Record the
original intervals or tick numbers for replay because per-frame input and
catch-up limits still matter.

Pause is Application-owned and survives World replacement. Replacement keeps
its own stronger time-cleanup rules. A replacement failure does not undo a
pause change from an otherwise committed batch.

`Commands::request_exit()` also takes effect at the barrier. It stops remaining
fixed work, skips FrameUpdate when issued in a fixed tick, and produces no new
extraction or presentation. Exit takes precedence over replacement and
suppresses pause changes in that same batch. The desktop loop returns; a
headless host observes `report.exit_requested()` and stops its own loop. Exit
is not a cleanup hook and does not emit a `WorldExit` lifecycle record.

## Replacing the World

Register a repeatable construction function with `register_world`. The
returned `WorldFactoryId` identifies that registration, not its display name.
For a simple route, insert `WorldReplacementOnPress` into the source World and
register `add_world_replacement_on_press_system`. It uses FixedUpdate; for
conditional routing or a transition while paused, write a FrameUpdate System.

The direct path is `commands.replace_world(intent, target)`. Use the originating
input edge's `intent()` or issue one with `commands.new_transition_intent()`
and share it with other Systems handling that same cause. Do not invent or
persist these runtime-issued tokens.

Requests from one successful stage batch are compared before a target is
built:

| Requests | Result |
| --- | --- |
| Same intent, same target | One replacement. |
| Same intent, different targets | Rejected as a malformed intent. |
| Different intents, same target | One replacement with a convergence warning. |
| Different intents, different targets | Rejected as a conflict. |

A request from FrameUpdate consumes the current input occurrence even if
another request conflicts with it. Saving an old frame token and submitting
it later is invalid. It cannot consume a press waiting for the next fixed tick.
A delivered fixed batch retires together after its first fixed tick.

The target is built in isolation, including Startup and render validation.
If preparation fails, the old World stays active. The factory must finish
synchronously, change only its candidate, and avoid I/O, workers, or shared
external mutations: those effects cannot be undone by dropping a candidate.

After validation, the runner records the old World's exit, retires its
generation, installs the candidate, transfers Application Resources, and
records entry. This is irreversible. These lifecycle records are diagnostics,
not user-defined `WorldExit` or `WorldEnter` hooks. The new World can be
extracted in the same frame; its ordinary update Systems begin on a later
frame. A fixed-stage replacement attempt skips the remaining fixed ticks and
FrameUpdate even if the transition is rejected or preparation fails.

Read `Res<LastTransition>` in an update System to report a failed attempt
in the window. `latest()` is empty before the first attempt. Its record holds
the accepted frame index, source generation, selected target if any, and
`TransitionStatus`. Process each frame index once. Idle frames keep the same
value. A suppressed request on exit or a discarded command batch creates no
record. See the [two attempts and idle frame test](../../tests/transition_feedback.rs).

The public path currently has no transition payload store, asynchronous
preparation, fallible activation hooks, or `Faulted` recovery schedule. Panic,
abort, and failures outside Rust's typed error path are not covered by a
rollback or resumable-runner promise.

## Drawing and diagnosing failures

Extraction means reading managed visual components and preparing a bounded
CPU snapshot for Sim;Engine. It requires exactly one enabled active camera,
even headlessly. Circles, axis-aligned rectangles, and anchored lines are
supported; colliders are separate optional data and never draw by themselves.

`ScreenRectangleVisual` draws a separate, screen-fixed rectangle above the
World. It uses top-left logical pixel coordinates, requires no `Transform2d`,
and can be changed directly in FrameUpdate. It is a building block for status
panels, not a clickable widget. See [screen-fixed panels](../rendering/Screen-HUD.md).

`ScreenImageVisual` adds immutable registered images with source regions,
tint, and filtering. Images and rectangles share a screen draw order. Their
pixels survive World replacement, and the desktop host caches prepared Engine
images. See [screen images](../rendering/Screen-Images.md) for explicit limits and ownership.

World-space visuals are extracted into reusable frame buffers. Screen extraction
can reuse an unchanged published source snapshot and unchanged geometry runs;
image/text-only changes need not rebuild the aggregate geometry. A geometry edit
still validates the complete aggregate scene, not just a dirty patch. See
[screen extraction reuse](../rendering/Screen-HUD.md) for the cache modes and
diagnostics. Immutable assets are retained separately from per-frame plans.
Some warmed workloads have allocation tests, but arbitrary application Systems
are not promised to allocate nothing.

`FrameOutcome::Rejected` means frame inputs were refused before the frame
changed live state. `FrameOutcome::Advanced` means it started; inspect its
report for System, command, or extraction failures and for transition results.

| Question | Evidence from this call |
| --- | --- |
| Did FrameUpdate get input? | `report.frame_update()` distinguishes completion, interruption and skipping due to failure, exit or transition. |
| Did logic fail? | Inspect `report.failure()`. A failed fixed tick consumes its time. If the host continues, interpolation starts from current state, including partial direct writes. |
| Did the World change? | Inspect `report.transition()`. `PreparationFailed` can leave `failure()` empty and the old World active. |
| Was a fresh snapshot published? | `report.extracted_generation()` must be `Some(active_generation)` for this call. The last retained image can be older even within the same generation. |
| Did the user see it? | Inspect desktop presentation results, skips and rejections separately. |

Prefer `advance_frame_with_snapshot` for a headless host that needs only new
data. Rejection, failure and exit give `None` for the snapshot. A failed
transition can still produce a fresh picture of the original World. Use
`extracted_frame()` when you intentionally want the last complete picture,
including the initial snapshot from `build_headless`.

```rust,no_run
use sim_logic::prelude::*;

fn advance(runner: &mut HeadlessRunner<u8>, request: FrameRequest<'_>) -> LogicResult {
    let (outcome, snapshot) = runner.advance_frame_with_snapshot(request);
    match outcome {
        FrameOutcome::Rejected(error) => return Err(error.into()),
        FrameOutcome::Advanced(report) => {
            if let Some(error) = report.failure() {
                return Err(error.to_string().into());
            }
            println!("transition {:?}", report.transition());
            if let Some(frame) = snapshot {
                assert_eq!(Some(frame.world_generation()), report.extracted_generation());
            }
        }
    }
    Ok(())
}
```

To write your own rule, start with [entities and events](Entities-and-Resources.md)
and follow the [Coin Pickup lesson](../examples/Coin-Pickup.md). For other
working applications, choose a task in the [example catalog](../../examples/README.md).
