# Orbit Atlas

[Getting started](../Getting-Started.md) / [Examples](../../examples/README.md) / Orbit Atlas

Pilot a survey ship through Vesper, Nacre and Caldera. Chart all nine
planets to finish the atlas. Each successful scan reveals a discovery and
opens a place to refuel.

![A survey ship flying toward the golden rings of Aurelia in the Vesper system](../../examples/assets/gallery/orbit_atlas.png)

Run from the [development checkout](../Getting-Started.md#use-the-development-branch).
Keep the default `desktop` feature and enable `text` for the instruments.

```sh
cargo run --locked --release --features text --example orbit_atlas
```

## Fly your first survey

1. Follow the gold marker to **Aurelia**. Tap **F** for an assisted approach.
   The ship turns, accelerates and brakes on its own. The readout at lower
   right shows your distance to the planet's center.
2. When the prompt changes, hold **Space** for 1.25 seconds. Keep your speed
   at or below 45 km/s. The scan works anywhere over the planet and up to
   70 km beyond its rim. Leaving range or releasing Space clears the progress.
3. The counter should read **1 / 9**. Stay near Aurelia while the cyan fuel
   gauge fills. The next target is **Pelago**. Watch for the gold arrow
   when your target is outside the window.
4. Fly to Pelago and Cirrus. Once you have three surveys, press **J** with
   at least 25% fuel to jump to Nacre. Repeat in the next two systems.
   At **9 / 9**, press **R** to fly again.

## Take the controls

| Key | Effect |
| --- | --- |
| A / D or left / right | Turn the nose while your current velocity carries you onward. |
| W or up | Burn fuel to accelerate along the nose. Release to coast. |
| S or down | Brake in the direction opposite your motion. |
| Tab | Cycle through all three planets, including refuelling stops. |
| F | Toggle autopilot. Manual flight controls and target changes cancel it. |
| Space | Hold to survey the selected planet at low speed. |
| J | Spend 25 fuel to jump after surveying a system. |
| R / Esc | Restart the expedition / close the window. |

The radar shows the entire current system. The cyan arrow is your ship.
The ring marks your target and green dots show charted planets.
Fly slowly near any green dot to refuel. If the tank runs dry in open
space, release thrust and brake. Reserve cells restore up to 15 fuel,
enough for another burn. The chart boundary stops you at 1,800 km
from the center. Turn back or press **F** to return to your target.

## Follow one burn in the code

Open [game.rs](../../examples/orbit_atlas/game.rs) at `Flight::fly`.
Each fixed tick reads held controls. Pressing W adds velocity along
`heading()`. Full thrust adds 230 km/s per second before drag, and
costs 9 fuel per second. A 40 ms burn therefore adds 9.2 km/s before
drag and costs 0.36 fuel. The ship moves by its new velocity times
the tick length. Turning changes the next burn's direction.

- `Flight::navigate` uses the same drive and brake. The pilot reduces its
  desired speed as it approaches a point 40 km beyond the rim.
- `Flight::survey` checks the target, range and speed. One flag per planet
  prevents counting a discovery twice. Refuelling checks all three flags,
  so you can leave the next destination selected while you wait.
- [scene.rs](../../examples/orbit_atlas/scene.rs) keeps the ship near
  the center by subtracting its position from each planet. The stars drift
  by smaller amounts for depth. [atlas.rs](../../examples/orbit_atlas/atlas.rs)
  paints the sky, shaded planets, rings and ship once at startup.
- [hud.rs](../../examples/orbit_atlas/hud.rs) fits label baselines to the
  same viewport scale as the camera in [main.rs](../../examples/orbit_atlas/main.rs).
  Its font sizes share one bundled [DejaVu Sans face](../../tests/assets/text/LICENSE-DejaVu.txt).

## Replay and change the approach

The [flight tests](../../tests/orbit_atlas.rs) use timed key presses to
check inertia, interrupted scans, reserve fuel, both jumps and a complete
expedition. Enable `headless-text` to replay the first survey with sprites
and labels too. Both commands work without a window.

```sh
cargo test --locked --no-default-features --test orbit_atlas
cargo test --locked --no-default-features --features headless-text --test orbit_atlas
```

Try changing the pilot's stand-off distance in `Flight::navigate` from
`40.` to `85.`. Predict whether you will get a survey prompt. Run the first
command and watch which approach fails. The ship now brakes outside the
70 km survey zone. Set the distance to `55.`, replay the tests and compare
your stopping point against Aurelia's rings.
