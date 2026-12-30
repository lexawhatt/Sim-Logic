# Getting started

[Documentation](README.md)

Use Rust 1.95 or later. The [game](#try-an-existing-application), the
[headless test](#a-complete-headless-program) and the [library checks](#use-the-development-branch)
share one update loop. Choose the features for your application first.

## Choose the feature set

| Goal | Cargo settings on `sim-logic` | Result |
| --- | --- | --- |
| Test simulation | `default-features = false` | CPU snapshots, with a camera, without a window or GPU. |
| Open a window | Keep defaults | `desktop` provides a window and GPU adapter. |
| Measure fonts | Disable defaults, add `fonts` | CPU font metrics and shaping. |
| Prepare labels | Disable defaults, add `headless-text` | CPU labels and extraction. |
| Draw labels | Keep defaults, add `text` | Desktop text rendering. |
| Play audio | Add `audio` | Explicit output device and playback guard. Linux builds need ALSA headers and pkg-config. |
| Draw Ferris | Add `easter-eggs` | Bundled image. Keep defaults to show it in a window. |

`desktop,headless-text` alone cannot present labels. Expect
`TextFeatureRequired` on that path. A typed text event is independent of
rendering a glyph. See [text entry](guides/Text-Entry.md) and [labels](rendering/Text.md).

## Use the development branch

These guides target **Logic 0.4.0-dev.1** and a sibling **Engine 0.7.0**.
The runtime and examples in this guide are available at Logic revision
`736fe1e80b6c8624d6c1f9dd3b8daff4a52aa4a7`. Resolve Engine from
`../Sim-Engine` at `204786de36c0a2a20ae7a76f0dd3da88d9df55f0` even for headless use.
Run these checks from the Logic repository root before building examples.

```bash
git rev-parse HEAD
git -C ../Sim-Engine rev-parse HEAD
cargo tree --locked -i sim-engine
cargo check --locked --no-default-features
```

Expect one `sim-engine v0.7.0` from that path. Record both full revisions
when sharing a result. With Git archives, record their source revisions and
skip the Git commands. To work on the library, follow [one frame](internals/Code-Layout.md#the-shared-application-runner)
and run [the local checks](internals/Releasing.md#repeatable-local-checks).

For a separate project next to these directories, put the following in its
`Cargo.toml`. Add features to this entry as needed. Repository example commands
run in `Sim-Logic`, while `cargo run` for your own code runs in your project.

```toml
[dependencies]
sim-logic = { path = "../Sim-Logic", default-features = false }
```

The [published installation](../README.md#install-the-published-version)
uses registry Logic 0.3.0 and Engine 0.6.0. The development APIs below can
differ. Prefer types from `sim_logic::prelude`. If your application also
depends directly on Engine, match both its exact version and source.

### Find the imports for a task

Start with `use sim_logic::prelude::*;`. For explicit imports, these are
the types you will see together.

| Task | Types from the prelude |
| --- | --- |
| Build a World | `Application`, `AppConfig`, `ActiveCamera2d`, `WorldFactoryId` |
| Run a headless frame | `HeadlessRunner`, `FrameRequest`, `FrameOutcome`, `LogicalViewport` |
| Read input | `InputEvent`, `PhysicalKeyCode`, `ButtonState`, `FixedInput`, `FrameInput`, `FrameText` |
| Write a rule | `Query`, `Single`, `Res`, `AppResMut`, `Commands`, `EventWriter`, `EventReader` |
| Set a drawing budget | `RenderLimits`, `FrameLimits`, `SceneBudget` |

For advanced APIs, the [library source](../src/lib.rs) lists the public
modules and the feature flags that enable them.

## Try an existing application

From this repository:

```bash
cargo run --locked --example moving_ball
```

Move with WASD or the arrow keys. Space pauses or resumes fixed simulation.
Enter replaces the blue World with the orange World while simulation is
running. Escape exits in either pause state. Closing the window also ends the
application.

The Enter policy runs during fixed updates. It therefore does nothing while
paused, and a successful fixed-stage replacement skips that frame's Space
policy. These choices belong to the example, not to the physical keys.

The complete setup is in [moving_ball/main.rs](../examples/moving_ball/main.rs).

## A complete headless program

Use the [local dependency above](#use-the-development-branch) with defaults
disabled. Every World needs one enabled `ActiveCamera2d` because even a
headless frame prepares a CPU snapshot.

Copy this complete program into `src/main.rs` and run `cargo run`.
It feeds one D-key press into the same runtime used by the desktop host,
then checks that the ball moved:

```rust
use std::time::Duration;
use sim_logic::prelude::*;

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Action { Up, Down, Left, Right }

const MOVEMENT: DigitalAxis2d<Action> = DigitalAxis2d::new(
    Action::Left, Action::Right, Action::Down, Action::Up,
);

#[derive(Component)]
struct Ball;

fn main() -> LogicResult {
    let step = Duration::from_millis(10);
    let mut config = AppConfig::default();
    config.set_time(TimeConfig::new(step, 8)?);
    let mut app = Application::<Action>::new(config)?;
    app.approve_component::<Ball>()?;
    app.bind_wasd_and_arrows(MOVEMENT)?;

    let camera = ActiveCamera2d::centered(32.0)?;
    let circle = CircleVisual::new(1.0, Color::rgb8(68, 144, 255))?;
    let movement = DigitalMovement2d::new(MOVEMENT, 8.0)?;
    let initial = app.register_world("main", move |world| {
        world.spawn(camera)?;
        world.spawn((Ball, circle, movement))?;
        Ok(())
    })?;
    app.add_digital_movement2d_system();

    let mut runner = app.build_headless(initial)?;
    let input = [InputEvent::key(PhysicalKeyCode::KeyD, ButtonState::Pressed)];
    let viewport = LogicalViewport::new(800.0, 600.0)?;
    let report = match runner.advance_frame(FrameRequest::new(step, &input, viewport)) {
        FrameOutcome::Advanced(report) => report,
        FrameOutcome::Rejected(error) => return Err(error.into()),
    };
    assert!(report.failure().is_none(), "{:?}", report.failure());
    assert_eq!(report.fixed_ticks_attempted(), 1);

    let (ball, _) = runner.components::<Ball>().next().ok_or("ball is missing")?;
    let position = runner.component::<Transform2d>(ball)?.translation();
    assert!((position.x() - 0.08).abs() < 0.000_001);
    assert_eq!(position.y(), 0.0);
    assert_eq!(report.extracted_generation(), Some(runner.world_generation()));
    println!("Ball moved to {position:?} without opening a window.");
    Ok(())
}
```

`Ball` is a marker: an empty component that helps find this particular kind of
entity. Custom components need approval before startup; standard visual and
movement components are already approved. Spawning the circle also supplies
an origin `Transform2d` if none was provided.

The movement component stores an axis and a speed in world units per second.
The registered movement System applies that speed once per fixed tick. With
an explicit 0.01-second step, holding D moves the ball 0.08 units. Diagonal
input is normalized and idle input produces zero movement.

The headless driver accepts elapsed time and physical events explicitly. A
press remains held until a release is supplied; an empty event slice does not
release the key. Check both `FrameOutcome` and `report.failure()`: accepting a
frame does not mean every later System or extraction step succeeded.

The position checked above is the simulation position. The drawn position can
lag behind it by one fixed step because of interpolation. Headless execution
still prepares a render snapshot, but submits nothing to a GPU.

## Put the same setup in a window

Enable the default features in your dependency, keep the setup through
`app.add_digital_movement2d_system()`, and replace the headless driver with
`app.run(initial)?;`. The desktop host collects input and measures time for
you. Add explicit pause and exit Systems if wanted; the
[Moving Ball example](../examples/moving_ball/main.rs) shows both.

For the repository's headless tests:

```bash
cargo test --no-default-features
```

## Move a score between two Worlds

Run the [two Worlds lesson](../examples/two_worlds.rs) from this checkout.
It also works as `src/main.rs` with the local dependency above.

```bash
cargo run --locked --no-default-features --example two_worlds
```

```text
frame=1 play=true score=1 shown=None
frame=2 play=false score=1 shown=None
frame=3 play=false score=1 shown=Some(1)
```

1. The script presses Space in the play World. In the first fixed tick
   `collect` writes a `Point` event and `count` reads it once. The score is an
   Application Resource, so the next World can read it.
2. Enter triggers replacement in the second fixed tick. The play marker goes
   away. The results World has its own `Results` resource. Its `show` System
   has not run yet because the transition skips FrameUpdate.
3. A final frame releases Enter. `show` runs only in the results World and
   records the score. The program checks all three snapshots, generations,
   resource lifetimes and transition results.

### Try one change at a time

1. Change the ball's speed from 8 to 12. Predict the new position and update
   the assertion to 0.12. Advance with an empty slice, then a key release.
   Expect 0.24 after both calls because D stays held until release.
2. In the two Worlds lesson, register `count` before `collect`. The score
   assertion now fails. Events live only for that stage invocation, so the
   reader missed its chance. Restore the original order.
3. Allow two Space presses separated by release before Enter. Update the
   assertions and verify the first results frame displays two points.
4. Run `cargo run --locked --features text --example ui_buttons`. Follow
   one labelled button. Press outside and release over it, then reverse
   the gesture and try a focus change during the press. None should click.
   Next make a destination factory reject a transition by omitting its
   camera and confirm the next genuine click still works.

For games, try `rectangle_room`, then `projectile_arena`, then `iron_maze`.
For tools, try `screen_hud`, `image_board`, `text_entry` and `world_views`.

## First errors to investigate

| Symptom | What to check |
| --- | --- |
| `MissingActiveCamera` | Spawn exactly one enabled 2D camera, including in each candidate World. |
| Missing resource | Compare the System's World, stage and action type with the registration. Scope World-specific Systems to their factory. |
| `LimitExceeded` | Identify the failing stage first. Input collection, command admission, extraction and presentation have different limits. |
| Stale picture | Check this call's `failure()`, `transition()` and `extracted_generation()`. Use [the fresh snapshot accessor](guides/Runtime.md#drawing-and-diagnosing-failures). |
| E0308 between matching type names | Run `cargo tree -d` in the consumer. Path and registry copies of Engine have distinct types. |

For the exact update order, see [how the runtime works](guides/Runtime.md).

## Example catalog

These examples cover individual features and complete applications.

| Example | What it shows |
| --- | --- |
| `moving_ball` | Keyboard movement, pause and one-way World replacement. |
| `two_worlds` | Scoring and replacement without a window. Use `--no-default-features`. |
| `interface_lab` | Clipped paths and focus handling. Add `--features text`. |
| `layered_view` | Two-resolution rendering. Add `--features text`. |
| [piano_roll](examples/Piano-Roll.md) | Sound, timeline and 3D instrument. Add `--features audio`. |
| `text_entry` | Committed text and IME preedit. Add `--features text`. |
| `projectile_arena` | Firing, projectile lifetime, hits, and score. |
| `coin_pickup` | Passing a typed event from collision detection to score logic. |
| `rectangle_room` | Testing a proposed move against rectangular walls. |
| `camera_follow` | Following one moving entity with an interpolated camera. |
| `persistent_score` | Keeping Application Resources across World replacement. |
| `acceleration_vectors` | Ordered acceleration and velocity updates, plus vector drawing. |
| `screen_hud` | A screen-fixed status panel that keeps updating during pause. |
| `click_to_place` | Placing bounded objects from click-time pointer coordinates. |
| `input_cancellation` | Headless inspection of physical controls and cancelled releases. Run with `--no-default-features`. |
| `world_views` | Development branch only. [Atlas sprites, additional cameras and an editor view](rendering/World-Views.md). |
| `external_commands` | Bounded worker-to-FrameUpdate commands, pause and World ownership. Run with `--no-default-features`. |
| [desktop_overlay](guides/Desktop-Overlay.md) | Transparent KWin/Wayland window, Display/Menu input and external activation. Requires rules and `--features text`. |
| `ui_buttons` | Buttons, text labels, pause, disabled targets, background clicks and two-way World replacement. Add `--features text`. |
| `voxel_sandbox` | Two-region building prototype, dirty chunk meshes and save/load. Add `--features text`. See the [known renderer limitation](examples/Voxel-Sandbox.md#renderer-limitation). |
| [image_board](rendering/Screen-Images.md) | Shared immutable image pixels, cropping, filtering, tint, and mixed panel/image order. |
| [iron_maze](examples/Iron-Maze.md) | A playable 2.5D shooter with fixed game rules, a screen-rectangle view, and level restart. |
| [territory_wars](examples/Territory-Wars.md) | Island conquest against six bots, independent economic/combat rules, and an opt-in debug/cheat panel. |
| [text_labels](rendering/Text.md) | Real Latin/Cyrillic labels, changing text, alignment and mixed screen order. Add `--features text`. |

Use `cargo run --locked --example <name>` with the indicated features.
