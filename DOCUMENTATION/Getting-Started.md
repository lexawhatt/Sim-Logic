# Getting started

[Sim;Logic](../README.md) / [Handbook](README.md) / Getting started

Move a ball into a ring, then find out how far it travels in one tick.
You need Rust 1.95 or newer and Cargo. The first lesson uses a window.
[Skip to the terminal version](#a-complete-headless-program) if you have no display.

**Choose one way to begin.** If you have a checkout, use the
[development setup](#use-the-development-branch) and run
`cargo run --locked --example first_light` from its root. Otherwise start below.
The first two single-file programs work on both versions. Later lessons use
the development checkout.

## First light

Create a project in a directory where you keep your code.

```sh
cargo new --bin first_light
cd first_light
```

Replace `Cargo.toml` with this complete file. Cargo will download the published
library and its matching Engine. No other direct dependencies are needed.

```toml
[package]
name = "first_light"
version = "0.1.0"
edition = "2024"

[dependencies]
sim-logic = "0.3.0"
```

Replace `src/main.rs` with [first_light.rs](../examples/first_light.rs).

<!-- features: desktop -->
```rust,no_run
use sim_logic::prelude::*;

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Action {
    Left,
    Right,
    Down,
    Up,
}

const AXIS: DigitalAxis2d<Action> =
    DigitalAxis2d::new(Action::Left, Action::Right, Action::Down, Action::Up);
const SPEED: f32 = 4.0;

fn main() -> LogicResult {
    let mut app = Application::new(AppConfig::default())?;
    app.bind_wasd_and_arrows(AXIS)?;
    app.add_digital_movement2d_system();

    let ink = Color::rgb8(19, 17, 34);
    let sky = WorldBackground::new(ink)?;
    let camera = ActiveCamera2d::centered(48.0)?;
    let goal = Transform2d::from_xy(4.0, 0.0)?;
    let mut rim = CircleVisual::new(1.15, Color::rgb8(250, 199, 95))?;
    let hole = CircleVisual::new(1.05, ink)?;
    let mut orb = CircleVisual::new(0.85, Color::rgb8(179, 152, 255))?;
    rim.set_layer(Layer::new(-1));
    orb.set_layer(Layer::new(1));
    let movement = DigitalMovement2d::new(AXIS, SPEED)?;

    let room = app.register_world("practice", move |world| {
        world.insert_resource(sky)?;
        world.spawn(camera)?;
        world.spawn((goal, rim))?;
        world.spawn((goal, hole))?;
        world.spawn((orb, movement))?;
        Ok(())
    })?;

    app.run_desktop(room, DesktopConfig::new("First light", 960.0, 540.0)?)?;
    Ok(())
}
```

Run `cargo run`. Keep the generated `Cargo.lock` for repeatable builds.

| When the window opens | After holding D for about one second |
| --- | --- |
| ![Violet ball to the left of a gold ring](../examples/assets/gallery/first_light.png) | ![Ball inside the ring](../examples/assets/gallery/first_light_goal.png) |

Move with WASD or the arrow keys. The ring is a visual target. You can cross
it freely, and there is no automatic score. Close the window to stop.
A ball that has left the screen can be steered back or reset by running again.

### Read the program from the inside out

Start with the four calls to `world.spawn`. Each creates an **entity**, an
object you can refer to later. The values grouped together in a tuple are
its **components**. Each component gives the object one piece of data.

| Find in the file | What it does | Try changing it |
| --- | --- | --- |
| `(orb, movement)` | A violet circle starts at the origin with a movement rule. | Set `SPEED` to `8.0`. The four-unit trip takes about half a second. |
| `(goal, rim)` and `(goal, hole)` | Two circles at the same position make the ring. The smaller one matches the background. | Change `4.0` in `goal` to `-4.0`. Now use A. |
| `camera` | The camera shows 48 logical pixels per world unit. | Try `24.0`. The ball looks smaller and travel time stays the same. |

Now read upward. The **world** holds those entities. A **system** is a
function the application runs for you. The movement system reads the keys
and moves entities that have a movement component. The ring stays still.

A **tick** is one step of simulation. A **frame** is one opportunity to show
the result. A frame may contain several ticks, or none. The desktop host
measures elapsed time. In a test, you choose it yourself.

## A complete headless program

From this repository run the following command.

```sh
cargo run --locked --no-default-features --example first_tick
```

To use a separate project, create it with `cargo new --bin first_tick`.
In its `Cargo.toml`, add the following line under the existing `[dependencies]`.

```toml
sim-logic = { version = "0.3.0", default-features = false }
```

Copy [first_tick.rs](../examples/first_tick.rs) into `src/main.rs` and run
`cargo run` from that project. It presses D for exactly 10 milliseconds and
checks the ball's new position.

```text
One tick: x = 0.08, y = 0.00
```

The speed here is 8 units per second. One tick advances 8 × 0.01 = 0.08 units.
To check your understanding, set the speed to 12, predict the new distance,
then update the assertion. You should get 0.12.

### How the test observes the ball

```rust
use sim_logic::prelude::*;
use std::time::Duration;

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Action {
    Up,
    Down,
    Left,
    Right,
}

const MOVEMENT: DigitalAxis2d<Action> =
    DigitalAxis2d::new(Action::Left, Action::Right, Action::Down, Action::Up);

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

    let (ball, _) = runner
        .components::<Ball>()
        .next()
        .ok_or("ball is missing")?;
    let position = runner.component::<Transform2d>(ball)?.translation();
    assert!((position.x() - 0.08).abs() < 0.000_001);
    assert_eq!(position.y(), 0.0);
    assert_eq!(
        report.extracted_generation(),
        Some(runner.world_generation())
    );
    println!("One tick: x = {:.2}, y = {:.2}", position.x(), position.y());
    Ok(())
}
```

`Ball` is a marker, an empty component that helps us find one kind of entity.
Approve your own components before building a world. A circle automatically
gets a `Transform2d` at the origin unless you supply a position.

The same simulation runs without a window. It still prepares a snapshot for
drawing, so it needs a camera. The assertion uses the simulation position.
An interpolated drawing can trail that position by one tick.

A rejected frame never starts. An accepted frame may still fail in a system
or while preparing its snapshot. That is why the program checks both the
outcome and `report.failure()`. For a fresh snapshot from this call on the
development branch, see [frame results](guides/Runtime.md#drawing-and-diagnosing-failures).

## Put the same setup in a window

Enable the default features in your dependency, keep the setup in
`first_tick.rs` through `app.add_digital_movement2d_system()`, and replace
the remaining lines of `main` with `app.run(initial)?;` followed by `Ok(())`.
Press D again. The desktop host now reads the keyboard and advances time.

## Try an existing application

Open the [development checkout](#use-the-development-branch). Run commands
from the Sim-Logic directory for the rest of this guide.

```sh
cargo run --locked --example moving_ball
```

Move with WASD or the arrow keys. Press Space to pause, then try Enter. The
world stays blue while paused. Resume with Space and press Enter again to
reach the orange world. Escape exits. [See how this works](examples/Moving-Ball.md).

| Build on that idea | Learn by doing |
| --- | --- |
| [Sun Court](examples/Rectangle-Room.md) | Test a move before walking into a wall. |
| [Firefly Grove](examples/Coin-Pickup.md) | Collect a coin, update the score and remove the coin. |
| [Motion Vectors](examples/Acceleration-Vectors.md) | Follow the difference between velocity and acceleration. |
| [Two worlds](#move-a-score-between-two-worlds) | Carry a score into the next room without opening a window. |

## Move a score between two Worlds

Run the [two Worlds lesson](../examples/two_worlds.rs) from this checkout.
It also works as `src/main.rs` with a [local dependency](#use-the-development-branch).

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

## Use the development branch

These guides target **Logic 0.4.0-dev.1** and a sibling **Engine 0.7.0**.
The folder names matter. Cargo follows the path `../Sim-Engine` from
the Sim-Logic checkout even when the window feature is disabled.

```text
Rust/
  Sim-Engine/   v0.7.0
  Sim-Logic/    feature/portals-runtime
  my_app/       optional project
```

For a fresh Engine checkout, run
`git clone --branch v0.7.0 https://github.com/lexawhatt/Sim-Engine.git`
from the parent folder. If you already have both repositories, inspect the
versions before changing anything. The Engine revision for this guide is
`204786de36c0a2a20ae7a76f0dd3da88d9df55f0`. Use the Logic revision
containing this guide. The library API used here builds on
`736fe1e80b6c8624d6c1f9dd3b8daff4a52aa4a7`.

From the Sim-Logic directory run these checks.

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

For desktop use remove `default-features = false`.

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

## First errors to investigate

| Symptom | What to check |
| --- | --- |
| Missing Sim-Engine directory or mismatched version | Check the two sibling folder names and the exact Engine version in the development setup. |
| No display or usable GPU | Run `first_tick` with `--no-default-features`. It only needs CPU support. |
| Ball does not move | Focus the window. Check the key binding, movement component and movement System. |
| `MissingActiveCamera` | Spawn exactly one enabled 2D camera, including in each candidate World. |
| Missing resource | Compare the System's World, stage and action type with the registration. Scope World-specific Systems to their factory. |
| `LimitExceeded` | Identify the failing stage first. Input collection, command admission, extraction and presentation have different limits. |
| Stale picture | Check this call's `failure()`, `transition()` and `extracted_generation()`. Use [the fresh snapshot accessor](guides/Runtime.md#drawing-and-diagnosing-failures). |
| E0308 between matching type names | Run `cargo tree -d` in the consumer. Path and registry copies of Engine have distinct types. |

For the exact update order, see [how the runtime works](guides/Runtime.md).

## Example catalog

[Browse every project](../examples/README.md) by task, with run commands,
feature flags and source files. For specific questions, use the
[handbook](README.md) or open the API reference with `cargo doc --no-deps --open`.
