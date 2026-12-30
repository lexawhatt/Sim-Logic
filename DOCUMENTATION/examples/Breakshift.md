# Breakshift

[Documentation](../README.md) / [Getting started](../Getting-Started.md) / Examples

Salvage three pink power cores from the workshops on Dock 09. The first hit
starts a 35-second clock. Bring the cores back to the mint pad to earn $3,000.
Each brown cargo crate you destroy costs $100.

![Breakshift, a tracked rover on a mint landing pad below three brightly painted workshops and two dock cranes](../../examples/assets/gallery/breakshift.png)

From the [development checkout](../Getting-Started.md#use-the-development-branch),
run the example with the desktop host and the text dashboard.

```sh
cargo run --locked --release --features text --example breakshift
```

## Try the first collapse

1. **Tap Space once.** The rover starts within range of the yellow workshop.
   Look for the missing stripe at the base of one support. The remaining
   column still holds up the roof. The yellow bar above the yard starts
   shrinking.
2. **Tap Space again.** Watch the upper floor break apart. The core drops
   through the debris. The loss counter should still read $0.
3. **Hold W** to drive under the fallen core. The counter changes to 1 / 3.
   Reverse with **S** to the near side of the dock. Drive right along the
   service road with **D**, staying above the red tank in the road.
4. Stop opposite the teal workshop. Get close enough to see a yellow outline
   around a support. Hold **Space**, collect the core and repeat at the red
   workshop. Once the counter reaches 3 / 3, head back to the **mint pad**.
   The job ends when you reach the pad or run out of time.

| Control | Action |
| --- | --- |
| WASD or arrow keys | Drive along the dock. W heads away from the front road. |
| Left click | Drill one block under the pointer. Hold to keep drilling. |
| Right click | Blast a wider area. Red tanks can set off a second blast. |
| Space or E | Drill or blast the nearest foundation in reach using only the keyboard. |
| R | Restart the current mode. |
| Tab | Start a fresh yard in free demolition or return to the timed job. |
| Esc | Exit. |

Hover over the workshops to aim. The outline turns red beyond the tool's
6.8-unit horizontal reach. Move the pointer off the buildings to see the
keyboard target. During the job, holding Space stops drilling once the nearby
foundations are gone. In free demolition the keyboard can also target other
blocks, including cargo. There is no deadline in that mode.

## Trace a hit through the project

- [main.rs](../../examples/breakshift/main.rs) opens a 960 × 540 window.
  [app.rs](../../examples/breakshift/app.rs) binds the controls and registers
  the Systems. A click keeps its own pointer position and window dimensions
  until the fixed tick that consumes it.
- In [view.rs](../../examples/breakshift/view.rs), `pick` sends a ray through
  that position. The camera is orthographic, so every ray has the same
  direction. The closest intersected block wins.
- In [model.rs](../../examples/breakshift/model.rs), `Job::strike` removes
  the hit blocks and processes fuel blasts. Then `unsupported` starts at the
  ground and visits the blocks connected through shared faces. Everything it
  misses falls. A corner touching another block carries no weight.
- `Job::fall` applies gravity each tick. Cores land on the highest remaining
  block in their column or on the dock. Debris bounces and loses speed on
  the deck. It can fall into the water. Fragments vanish after 2.25 seconds
  and never block the rover. The cranes, boat and quay are permanent scenery.
- [geometry.rs](../../examples/breakshift/geometry.rs) builds colored 3D
  meshes for [site.rs](../../examples/breakshift/site.rs). The view keeps
  the quay mesh, rebuilds the workshop mesh after damage and reuses a pool
  of 192 fragment instances. The [dashboard](../../examples/breakshift/hud.rs)
  reads the updated job each frame.

## Experiment with a smaller blast

Press **R**, stay on the pad and tap **E** once. The explosion reaches a red
tank and the two crates next to it. Check that the loss counter reads $200.

In [model.rs](../../examples/breakshift/model.rs), change `BLAST_RADIUS`
from `2.35` to `1.75`. The nearest crate is two units from the impact.
Predict the new loss, then rerun the example and repeat the first blast.
The support should break while both crates survive. Restore `2.35` before
running the original tests.

```sh
cargo test --locked --no-default-features --test breakshift
cargo test --locked --no-default-features --features headless-text --test breakshift
```

The [tests](../../tests/breakshift.rs) replay a zero-loss route, collapse,
bounce, fuel damage, timeout and restart. The second command also builds the
Sim;Logic application and delivers a click across a resize and a frame with
zero fixed ticks. It verifies the selected block, the extracted meshes and a
held keyboard drill. Neither command opens a window.

For the underlying camera and mesh API, see [3D rendering](../rendering/ThreeD.md).
