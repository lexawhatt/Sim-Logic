# Sim;Logic documentation

Sim;Logic supplies the application loop, objects, input and update order.
Sim;Engine draws the result. Your application owns its game rules, scientific
models or other domain logic; rendered state is not the model itself.

These guides include the 0.4 development API. It is pre-1.0: future minor releases may
contain documented breaking changes.

## Start here

Use Rust 1.95 or later. [Choose the features and dependency source](Getting-Started.md#choose-the-feature-set)
before copying code. The examples on this branch target the local development pair.

- [Run Moving Ball](Getting-Started.md#try-an-existing-application). Move, pause and switch Worlds.
- [Test the first tick without a window](Getting-Started.md#a-complete-headless-program).
  Check a displacement of 0.08, then [carry a score across Worlds](Getting-Started.md#move-a-score-between-two-worlds).
- [Change the library](Getting-Started.md#use-the-development-branch).
  Check the revision pair and trace [one frame](internals/Code-Layout.md#the-shared-application-runner).

Every tutorial runs from the Sim-Logic repository root unless it creates a
separate application. Use `python3 scripts/check-docs.py --examples` to verify
local links and Rust examples. The [release guide](internals/Releasing.md)
distinguishes compile checks, executed examples and separate desktop tests.

## Application guides

- [Runtime](guides/Runtime.md): entities, Systems, Commands, fixed time,
  interpolation, pause and World replacement.
- [Entities and resources](guides/Entities-and-Resources.md): spawning, deferred
  edits, enable/disable, shared state and typed events.
- [Movement and collision](guides/Movement-and-Collision.md): keyboard movement,
  velocity, acceleration, camera following and overlap queries.
- [Input](guides/Pointer-Input.md): keys and mouse buttons, click-time positions,
  screen-to-world coordinates and cancellation on focus loss.
- [Text entry and modal routing](guides/Text-Entry.md): Unicode/IME, paste,
  ordered editor input and bounded background file IO.
- [Desktop overlay](guides/Desktop-Overlay.md): transparent surfaces, KWin rules,
  Display/Menu interaction and external event-loop commands.
- [Audio output](guides/Audio-Output.md): optional device output, its lifetime,
  buffer settings and diagnostics.

## Drawing

- [World sprites and views](rendering/World-Views.md) covers atlas animation,
  presentation cameras, mapped views and custom geometry before the HUD.

- [Screen panels](rendering/Screen-HUD.md): rounded panels, frame-owned vectors,
  clips, geometric hit tests, pointer buttons and optional keyboard focus.
- [Screen images](rendering/Screen-Images.md): assets, crop, tint, rotation, ordering,
  memory limits and the optional Ferris helper.
- [Screen text](rendering/Text.md): real-font labels, shared font styles,
  headless shaping, alignment, changing strings, limits and rendering caches.
- [Geometric 3D](rendering/ThreeD.md): cuboids, host-built meshes, depth and switching views.

## Example applications

- [Twin Fields](examples/Voxel-Sandbox.md): two streamed worlds, 32-block inventory, creative flight and F3 diagnostics.
- [Frontier](examples/Territory-Wars.md): territory conquest, bots, separate game rules, and a mechanics inspector.
- [Iron Maze](examples/Iron-Maze.md): a small 2.5D shooter.
- [Piano roll](examples/Piano-Roll.md): editing, synthesized sound and a 2D/3D piano.

The [example sources](../examples/) also contain smaller applications focused
on individual features. Their catalog is in [getting started](Getting-Started.md#example-catalog).

## Working on the library

[Code layout](internals/Code-Layout.md) explains where the implementation lives.
[Release checks](internals/Releasing.md) cover the feature matrix, package
contents, documentation and manual desktop acceptance.
For exact signatures and error contracts, build the API reference:

```bash
cargo doc --no-deps --open
```

Add `--all-features` to include the optional audio, text and Ferris APIs.

## Current boundaries

There is one active World and one desktop window. Systems run sequentially;
World factories are synchronous and take no runtime payload. Behavior sugar,
an editor, a general UI/asset-loading toolkit and a `Faulted` recovery schedule
are not implemented. The topic guides describe their specific limits:
pointer buttons have no global routing focus (OS capture is a separate explicit service), audio is not a World-owned voice service,
and 3D accepts host-built textured meshes but supplies no model-file importer.
Published Logic `0.3.0` pins registry Engine `0.6.0`. This development branch
requires the sibling `../Sim-Engine` checkout at `0.7.0`.
The guides distinguish supported paths from remaining test gaps.

Headless use needs neither a window nor a GPU. Desktop examples have been
checked on Linux/Vulkan, not every platform. The [repository README](../README.md)
is the short product overview; the topic guides hold the detailed recipes.

The [3D guide](rendering/ThreeD.md#two-resolution-rendering-in-the-standard-desktop-host)
includes Base/Detail rendering and the standard-host `layered_view` example.
