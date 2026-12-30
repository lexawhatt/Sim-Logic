# Orbit Atlas

[Getting started](../Getting-Started.md) / [Examples](../../examples/README.md) / Orbit Atlas

Fly from the rings of Aurelia to the star Nacre. Watch the distance fall
from light-years to kilometres, then turn the camera around and look back.
The three fictional systems contain nine planets, three moons and four
stars. Every destination is available from the start.

![Aurelia with its rings tilted across the field of view. Kite and the companion star Vesper B appear to the left.](../../examples/assets/gallery/orbit_atlas.png)

Run this from the [development checkout](../Getting-Started.md#use-the-development-branch).
Keep the default `desktop` feature and enable `text` for the instruments.

```sh
cargo run --locked --release --features text --example orbit_atlas
```

For optional instrument sounds, use `--features text,audio`. Append
`-- --silent` to that command to mute them. The first launch generates
the sky, surfaces and rings on the CPU.

## Take a short tour

1. The camera starts pointed just left of **Aurelia**. Read its apparent
   size at the upper left. Press **G**. The rings fill the window and
   the planet grows from about 29 to 48 degrees across.
2. Press **O** to orbit. Watch the angle of the rings and the boundary
   between day and night. **H** hides the readouts for a clean view.
   Press **H** again to restore them.
3. Press **Tab** once to select **Kite**, then **G** to approach it.
   You can also click the little moon on the left in the opening view.
4. Press **2** to select **Nacre**. Check its distance before pressing
   **G**. During the crossing, the readout changes from light-years
   to astronomical units (AU) to kilometres. After arrival, try **Tab**
   to select a planet and **C** to see its direction.
5. Press **R** to return to the original viewpoint. Hold **Z** to zoom.
   Compare the distance and apparent size with your first reading. The
   field of view changes while your position stays fixed.

![The blue star Nacre after an interstellar flight. The distance is now in kilometres.](../../examples/assets/gallery/orbit_atlas_star.png)

## Fly by hand

| Control | Effect |
| --- | --- |
| W / S | Move forward or backward along the viewing direction. |
| A / D | Strafe left or right. |
| Q / E | Move down or up along the camera's vertical axis. |
| Right drag or arrow keys | Look around. |
| Wheel or − / + | Change travel speed, from 100 m/s to 1 light-year/s. |
| Z / X | Narrow or widen the vertical field of view. |
| Left click or Tab | Select a visible body or cycle the full catalogue. |
| 1 / 2 / 3 | Select Vesper A, Nacre or Caldera. |
| C | Point at the selection from the current position. |
| G | Fly to a viewing distance of 2.48 body radii from the center. |
| O | Start or stop orbiting the selection at your current distance. |
| H / R / Esc | Hide instruments, reset the observer or exit. |

Any manual translation or turn cancels guided travel. After an approach,
the speed setting adapts to the body's radius. If you feel stuck while
flying straight down, back away with **S**. The observer stops just
outside solid surfaces. The rings are transparent geometry you can cross.

## How one view spans two scales

Open [game.rs](../../examples/orbit_atlas/game.rs) at `Flight::travel`.
The observer's position and the catalogue coordinates use `f64` kilometres.
The approach multiplies the starting distance by a progressively smaller
factor on a long journey. That leaves time to see the final few planetary
radii. A linear flight across several light-years would rush past them
in the last frame.

- **Projection.** [scene.rs](../../examples/orbit_atlas/scene.rs) subtracts
  the observer position before converting to `f32`. Nearby meshes share
  a linear scale. Distant meshes move inward along the same sightline
  and shrink by the same factor, preserving angular size.
- **Light.** [atlas.rs](../../examples/orbit_atlas/atlas.rs) paints maps
  for spheres and annular meshes. Each planet's daylight and shadows
  are baked from its system's primary star. A separate transparent layer
  adds the glow at the limb.
- **Selection.** `Flight::pick` casts a ray through the click position
  and checks the catalogue spheres. It chooses the nearest hit. Tiny
  stars have a larger click tolerance. The distant star field is a
  decorative sky dome.
- **Instruments.** [hud.rs](../../examples/orbit_atlas/hud.rs) measures
  the catalogue distance to the body's center. Its text uses the bundled
  [DejaVu Sans font](../../tests/assets/text/LICENSE-DejaVu.txt).
  [main.rs](../../examples/orbit_atlas/main.rs) opens the window.

This is a free camera in a static astronomical scene. Orbit mode moves
the observer around a fixed body. The catalogue, distances and textures
are illustrative, with no gravity solver or real ephemerides.

## Test a different approach distance

Run the [navigation tests](../../tests/orbit_atlas.rs). Enable
`headless-text` to include the real textured scene and instrument test.
Both commands work without a window.

```sh
cargo test --locked --no-default-features --test orbit_atlas
cargo test --locked --no-default-features --features headless-text --test orbit_atlas
```

In `Flight::travel`, change the final distance from `2.48` to `4.0`
times the radius. Will the planet fill more or less of the screen?
Approach Aurelia and check the apparent size. It should be about
29 degrees. The arrival tests still expect the closer view. Restore
`2.48` and replay them.
