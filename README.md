# ![Sim;Logic](examples/assets/brand/sim-logic.svg)

**Sim;Logic** is a Rust library for interactive simulations, tools and games.
Give an object a shape and a movement rule. Sim;Logic opens a window, reads
input and advances your world. [Sim;Engine](https://github.com/lexawhatt/Sim-Engine)
draws it. You can run the same rules in a test without a window or GPU.

[Start here](#quick-start) · [Installation](#install-the-published-version) · [Games](#gallery) · [Lessons](#interactive-lessons) · [All examples](examples/README.md) · [Handbook](DOCUMENTATION/README.md) · [Changelog](CHANGELOG.md)

**Rust 1.95+** · **Linux / Vulkan tested** · **MIT or Apache-2.0**

## Gallery

### Four playable games

[Download the Linux arcade](https://github.com/lexawhatt/Sim-Logic/releases/download/v0.4.0/Sim-Logic-Arcade.zip)
or [get the offline handbook](https://github.com/lexawhatt/Sim-Logic/releases/download/v0.4.0/Sim-Logic-Start.html).
Extract the ZIP and run `./Play.sh`. Press **F2** for the selected game's guide.
See the [release notes](https://github.com/lexawhatt/Sim-Logic/releases/tag/v0.4.0)
for system requirements.

| [Rift Surge](DOCUMENTATION/examples/Rift-Surge.md) · Rocket jumps and air control | [Breakshift](DOCUMENTATION/examples/Breakshift.md) · First-person demolition |
| --- | --- |
| [![Drones between the foundry landing pads](examples/assets/gallery/rift_surge.png)](DOCUMENTATION/examples/Rift-Surge.md) | [![A drill aimed at the workshop supports under the dispatch office](examples/assets/gallery/breakshift.png)](DOCUMENTATION/examples/Breakshift.md) |
| **[Orbit Atlas](DOCUMENTATION/examples/Orbit-Atlas.md)** · Free flight and orbits | **[Borderlines](DOCUMENTATION/examples/Borderlines.md)** · Territory control |
| [![Aurelia and its rings in the Vesper system](examples/assets/gallery/orbit_atlas.png)](DOCUMENTATION/examples/Orbit-Atlas.md) | [![Twelve sides expanding across the Meridian Coast](examples/assets/gallery/borderlines.png)](DOCUMENTATION/examples/Borderlines.md) |

Open a screenshot for controls, source files and an experiment you can try.
The [project catalog](examples/README.md#playable-games) lists all four launch commands.

### Interactive lessons

| [Orbital Crossing](DOCUMENTATION/examples/Moving-Ball.md) · Switch worlds | [Sun Court](DOCUMENTATION/examples/Rectangle-Room.md) · Test a move |
| --- | --- |
| [![A blue orb beneath a ringed planet](examples/assets/gallery/moving_ball.png)](DOCUMENTATION/examples/Moving-Ball.md) | [![A blue traveler in a sunlit terracotta courtyard](examples/assets/gallery/rectangle_room.png)](DOCUMENTATION/examples/Rectangle-Room.md) |
| **[Firefly Grove](DOCUMENTATION/examples/Coin-Pickup.md)** · Collect coins | **[Motion Vectors](DOCUMENTATION/examples/Acceleration-Vectors.md)** · Trace an orbit |
| [![A fox and gold coins in a forest clearing](examples/assets/gallery/coin_pickup.png)](DOCUMENTATION/examples/Coin-Pickup.md) | [![Velocity and acceleration on graph paper](examples/assets/gallery/acceleration_vectors.png)](DOCUMENTATION/examples/Acceleration-Vectors.md) |

Each image comes from a running example. Open a lesson for controls, a small edit
and a way to check what changed.

## Quick start

Run either command from the [Sim;Logic source directory](DOCUMENTATION/Getting-Started.md#use-the-development-branch).
Cargo downloads Sim;Engine 0.7.0 on the first build.

```sh
cargo run --locked --example first_light
cargo run --locked --no-default-features --example first_tick
```

In **First light**, steer the violet ball into the gold ring with WASD or
the arrow keys. Close the window to finish. **First tick** runs in a terminal
and prints `One tick: x = 0.08, y = 0.00`.

**Starting a new project?** The [first lesson](DOCUMENTATION/Getting-Started.md)
includes a complete Cargo manifest and one Rust file.

## Install the published version

Add this to your application's `Cargo.toml` for a windowed application.

```toml
[dependencies]
sim-logic = "0.4.0"
```

For a terminal program or a test, use
`sim-logic = { version = "0.4.0", default-features = false }` instead.

[Sim;Logic 0.4.0](https://crates.io/crates/sim-logic/0.4.0) pins
[Sim;Engine 0.7.0](https://crates.io/crates/sim-engine/0.7.0) from crates.io.
Most applications only need `sim_logic::prelude::*`. If you import Engine
directly, use `sim-engine = { version = "=0.7.0", default-features = false }`.
When upgrading from 0.3, read the [migration notes](CHANGELOG.md#runtime-changes-and-migration).
[Choose features](DOCUMENTATION/Getting-Started.md#choose-the-feature-set) for
text, audio, headless use and desktop rendering.

## A moving ball

Open [first_light.rs](examples/first_light.rs). Change `SPEED` from `4.0` to
`8.0` and run again. The ring is four units to the right, so the trip takes
about half a second. Only the ball has a movement component. The two circles
that make the ring stay where you placed them.

Next, [add a second world](DOCUMENTATION/examples/Moving-Ball.md) or
[measure movement one tick at a time](DOCUMENTATION/Getting-Started.md#a-complete-headless-program).

## Run the examples

The [project catalog](examples/README.md) has a command and a first experiment for
every example. For larger applications, explore [Iron Maze](DOCUMENTATION/examples/Iron-Maze.md),
[Frontier](DOCUMENTATION/examples/Territory-Wars.md), [Piano roll](DOCUMENTATION/examples/Piano-Roll.md)
and [Twin Fields](DOCUMENTATION/examples/Voxel-Sandbox.md).

## Learn more

- [Handbook](DOCUMENTATION/README.md) · Find a recipe by task.
- [How one frame works](DOCUMENTATION/guides/Runtime.md) · Follow input, simulation, world changes and drawing.
- [Code map](DOCUMENTATION/internals/Code-Layout.md) · Find the implementation.
- [Verification](DOCUMENTATION/internals/Releasing.md) · Check examples, features and the package.

## License

Choose [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE). The bundled
[font](tests/assets/text/README.md) and [Ferris](src/rendering/easter_eggs/assets/README.md)
have their own notices.
