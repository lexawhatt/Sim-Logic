# Breakshift

[Documentation](../README.md) / [Getting started](../Getting-Started.md) / Examples

Three workshops, three pink power cores and twelve seconds to get home.
You start on the mint extraction pad with a pneumatic cutter. Take as long
as you like to bring the roofs down and clear a route across the dock.
**The first core you load starts the alarm.** Return all three for $3,000.
Each cargo crate you destroy costs $100.

![First-person view of the striped supports of workshop 01 through the cutter's crosshair](../../examples/assets/gallery/breakshift.png)

From the [development checkout](../Getting-Started.md#use-the-development-branch),
run the desktop example with the text dashboard.

```sh
cargo run --locked --release --features text --example breakshift
```

For sound effects, run `cargo run --locked --release --features text,audio --example breakshift`.
Append `-- --silent` to mute that build.

## Drop your first roof

1. **Tap Q once.** The crosshair starts on the upper half of the right
   striped support under the orange dispatch office. The outlined block
   breaks. Look through the gap and notice that the other support still
   holds up the entire building.
2. **Turn left without moving.** Hold the left arrow for about a third of
   a second, until the matching block on the other support lights up
   yellow. Tap **Q** again. The upper floor, windows and roof come down
   together. The pink core falls onto the deck.
3. **Check the dashboard.** You should still see **PREP**, **CORES 0**
   and **LOSS $0**. Walk up to the core and wait for the **F** prompt.
   Leave it on the ground for now.
4. Press **V** to survey the dock from above. Find the teal pump house
   in the middle and the red rail shed on the right. Two orange gates
   cross the service road. Press **V** again to resume in first person.

![Survey view after the first collapse. The fallen pink core is among the debris on the left, above the extraction pad.](../../examples/assets/gallery/breakshift_plan.png)

## Plan the escape

Walk along the road toward the far workshop. Jump a gate with **Space**,
or aim down and drill one of its sections to clear the whole gate for the
return trip. Stand back from the red fuel tanks. Even a single drill hit
can set one off and destroy the brown crates behind it.

Drop the cores at workshops 02 and 03 before loading anything. Try walking
the route back once to find the shortest way past the remaining pillars.
Use **V** whenever you need a bearing. The mint marker shows where you
stand, and its cream tip points in the direction you face.

Start at **03**, stand near its fallen core and press **F**. The timer
turns red. Run back via **02** and **01**, tapping **F** at each core.
Finish on the ground near the center of the mint pad. A successful escape
shows your payout. If the clock reaches zero, press **R** for a fresh dock.

| Control | Action |
| --- | --- |
| W / S and A / D | Walk forward or backward and strafe relative to your view. |
| Mouse or arrow keys | Look around. A click requests pointer capture and fires the selected tool. |
| Space | Jump from the ground or the top of a block. |
| Left click or Q | Drill one block at the crosshair. Hold to repeat. |
| Right click or E | Blast a wider area. Fuel can trigger a second explosion. |
| F | Load a nearby fallen core. The first pickup starts the 12-second escape. |
| V | Pause for an overhead survey. Press again to return. |
| H | Pause and show the controls. Press again to resume. |
| R | Restart the current mode. |
| Tab | Switch between a fresh job and free demolition without a deadline. |
| Esc | Exit. |

A yellow outline means the target is within the cutter's nine-unit reach.
A red outline means you need to move closer. Survey and help release the
mouse. Click again to capture it, or use the arrow keys, **Q** and **E**
to play entirely from the keyboard.

## Trace a cut through the project

- [main.rs](../../examples/breakshift/main.rs) opens a 960 × 540 window.
  [app.rs](../../examples/breakshift/app.rs) reads relative mouse motion
  each frame. The fixed System consumes movement, jumps, cuts and pickups.
  A quick click survives a frame with zero fixed ticks.
- [model.rs](../../examples/breakshift/model.rs) keeps the player's feet,
  vertical velocity and view angles. `Job::walk` resolves horizontal movement
  one axis at a time so you can slide along walls. It checks the floor and
  ceiling before moving vertically.
- `Job::aim` casts a ray from the player's eyes along the same direction as
  the perspective camera. For each solid block it finds the distances where
  the ray enters and leaves the box. The first surface in front wins, so a
  nearby crate can shield a more distant support.
- `Job::strike` removes blocks and processes fuel blasts. Then `unsupported`
  starts at ground level and visits blocks connected through shared faces.
  Everything it misses breaks loose. Corner contact carries no weight.
- `Job::fall` applies gravity. A core lands on the highest remaining block
  in its column or on the dock. Fragments bounce on the deck, can fall into
  the water, and vanish after 2.25 seconds. You can walk through them.
  The quay, boat and cranes are permanent scenery.
- [geometry.rs](../../examples/breakshift/geometry.rs) and
  [site.rs](../../examples/breakshift/site.rs) build colored 3D meshes.
  [view.rs](../../examples/breakshift/view.rs) keeps the cutter in front
  of the camera, rebuilds the workshops and their shadows after damage,
  and reuses up to 192 fragment instances. The
  [dashboard](../../examples/breakshift/hud.rs) reads the job each frame.

## Experiment with a smaller blast

Press **R**, stay on the pad and tap **E** once. The blast reaches a red
tank and destroys both crates behind it. Check for **LOSS $200**.

In [model.rs](../../examples/breakshift/model.rs), change `BLAST_RADIUS`
from `2.35` to `1.75`. The tank sits two units to the side and one unit
below the target block. Predict the new loss, rerun the example and repeat
the first blast. The support should break while both crates survive.
Restore `2.35` before running the original tests.

```sh
cargo test --locked --no-default-features --test breakshift
cargo test --locked --no-default-features --features headless-text --test breakshift
```

The [tests](../../tests/breakshift.rs) cover a full zero-loss route, blocked
shots, a jump under a low ceiling, structural collapse, fuel damage, timeout
and restart. The second command also drives the application with mouse and
keyboard events and checks the extracted camera and meshes. Neither command
opens a window.

For the camera and mesh API, see [3D rendering](../rendering/ThreeD.md).
