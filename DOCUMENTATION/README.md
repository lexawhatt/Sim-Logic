# Sim;Logic handbook

[Home](../README.md) / Handbook / [Project catalog](../examples/README.md)

**New to Sim;Logic?** [Open your first window](Getting-Started.md#first-light)
or [run a tick in the terminal](Getting-Started.md#a-complete-headless-program).
Both lessons work in a new Rust project with `sim-logic = "0.4.0"`.
To run the bundled examples, open the [Sim;Logic source directory](Getting-Started.md#use-the-development-branch)
with Rust 1.95 or later. Cargo fetches Engine 0.7.0 from crates.io.

## Start here

| | Lesson | What you will learn |
| --- | --- | --- |
| 01 | [First light](Getting-Started.md#first-light) | Give an object a shape and keyboard controls. |
| 02 | [First tick](Getting-Started.md#a-complete-headless-program) | Measure movement without opening a window. |
| 03 | [Orbital Crossing](examples/Moving-Ball.md) | Pause the simulation and switch between two worlds. |
| 04 | [Sun Court](examples/Rectangle-Room.md) | Test the next position before moving. |
| 05 | [Firefly Grove](examples/Coin-Pickup.md) | Report a pickup, remove a coin and keep score. |
| 06 | [Motion Vectors](examples/Acceleration-Vectors.md) | Measure velocity and acceleration as you steer. |
| 07 | [Two worlds](Getting-Started.md#move-a-score-between-two-worlds) | Keep a score after the level ends. |

Each lesson includes an experiment. Change one thing, predict the result and
run it again. If the result surprises you, start with the [troubleshooting table](Getting-Started.md#first-errors-to-investigate).

## Build a game

These four projects are independent. Pick one, play a round and follow a
single input through the rules to the image. Start from the
[launch commands](../examples/README.md#playable-games) or open a guide.

| Project | First experiment | Verify the result |
| --- | --- | --- |
| [Rift Surge](examples/Rift-Surge.md) | Compare a ground jump, a launch pad and a rocket jump. | [Combat tests](../tests/rift_surge.rs) |
| [Breakshift](examples/Breakshift.md) | Remove a support. Is the workshop still connected to the ground? | [Collapse tests](../tests/breakshift.rs) |
| [Orbit Atlas](examples/Orbit-Atlas.md) | Orbit a planet, then switch the target to another star. | [Flight tests](../tests/orbit_atlas.rs) |
| [Borderlines](examples/Borderlines.md) | Send 20% of your reserve, then try 80%. Compare your borders. | [Campaign tests](../tests/borderlines.rs) |

Each project includes optional sound effects. Follow [a shot from the
magazine counter to the speakers](guides/Audio-Output.md#sound-effects-in-the-games)
to see how the same mixer works across all four.

## Application guides

| I want to... | Read | Start in the code |
| --- | --- | --- |
| Understand what runs each frame | [Runtime](guides/Runtime.md) | [First tick](../examples/first_tick.rs) |
| Create, remove and find objects | [Entities and resources](guides/Entities-and-Resources.md) | [Coin collection](../examples/coin_pickup/game.rs) |
| Move a player, follow it or stop at a wall | [Movement and collision](guides/Movement-and-Collision.md) | [Room rules](../examples/rectangle_room/game.rs) |
| Aim, click or cancel a gesture | [Keyboard and pointer](guides/Pointer-Input.md) | [Click to place](../examples/click_to_place/main.rs) |
| Accept typed text, paste and IME composition | [Text entry](guides/Text-Entry.md) | [Editor](../examples/text_entry/main.rs) |
| Place an overlay on the desktop | [KWin and Wayland](guides/Desktop-Overlay.md) | [Overlay](../examples/desktop_overlay/main.rs) |
| Send samples to a device | [Audio output](guides/Audio-Output.md) | [Piano roll](../examples/piano_roll/main.rs) |

## Drawing

| I want to... | Read | Example |
| --- | --- | --- |
| Keep a panel fixed while the camera moves | [Screen HUD](rendering/Screen-HUD.md) | [Status panel](../examples/screen_hud/game.rs) |
| Load a picture once and draw it several ways | [Screen images](rendering/Screen-Images.md) | [Image board](../examples/image_board/game.rs) |
| Add a label or a changing counter | [Fonts and text](rendering/Text.md) | [Text labels](../examples/text_labels/scene.rs) |
| Use an atlas or additional cameras | [World sprites and views](rendering/World-Views.md) | [World views](../examples/world_views/main.rs) |
| Draw meshes and combine two resolutions | [Geometric 3D](rendering/ThreeD.md) | [Layered view](../examples/layered_view/main.rs) |

## Example applications

- [Iron Maze](examples/Iron-Maze.md) draws a 2.5D scene from a grid and rays.
- [Frontier](examples/Territory-Wars.md) separates economic rules, combat, bots and a map view.
- [Piano roll](examples/Piano-Roll.md) shares a score between an editor, a synthesizer and a 3D instrument.
- [Twin Fields](examples/Voxel-Sandbox.md) streams voxel regions and rebuilds only changed chunks.

[Browse all projects](../examples/README.md) for commands, flags and controls.

## Working on the library

Follow [one frame through the source](internals/Code-Layout.md#the-shared-application-runner).
The [release guide](internals/Releasing.md) explains how to run the feature matrix,
package checks and desktop tests. From the repository root, check Markdown
examples and open the API reference for the default features.

```sh
python3 scripts/check-docs.py --examples
cargo doc --locked --no-deps --open
```

Use `--all-features` with Cargo for the optional audio, text and Ferris APIs.
See [build prerequisites](guides/Audio-Output.md) for Linux audio support.

## Current boundaries

Sim;Logic runs one active world and one desktop window. Systems run in the
order you register them. World factories run synchronously. Your application
defines game rules, collision response, layout and persistence. The renderer
accepts host-built meshes. Bring your own model importer if needed.

Headless runs prepare CPU snapshots without a GPU. Desktop testing covers
Linux with Vulkan. For other platforms, check the window and graphics backend
on the machine that will run the application.
