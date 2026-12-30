# Rift Surge

[Documentation](../README.md) / [Getting started](../Getting-Started.md) / Examples

A first-person arcade game built on Sim;Logic. Seal the rift by surviving
three waves of airborne machines. The first wave waits for you to move, dash
or fire. You can look around before the fight.

![Rift Surge, a first-person view of the foundry and its glowing turbine](../../examples/assets/gallery/rift_surge.png)

Run from the repository root. The default desktop host draws the arena.
The `text` feature draws the instruments using the bundled DejaVu Sans font.

```sh
cargo run --locked --release --features text --example rift_surge
```

## First sortie

1. **Hold F for half a second** without moving the crosshair. The gunner in
   front of you takes four hits. Your score should reach 200.
2. **Strafe with A and D.** The white blades rush you. Aim toward one and
   hold fire. A red square around the reticle gives the direction of an
   enemy outside your view or behind cover.
3. **Dash sideways through a volley.** Space spends 40 of your 100 energy.
   The thin lower-left bar refills as you move or stand. Run over a green
   cell when injured or below 65 energy. The cell restores up to 30 health,
   refills energy and becomes available again after 13 seconds.
4. **Reload between waves.** Save room to dodge in the next wave. Purple
   wardens fire three projectiles at once. A column can block them, and
   also blocks your shots. Defeat all 18 machines to seal the rift.

| Control | Action |
| --- | --- |
| WASD | Move relative to the camera. |
| Left mouse button | Request pointer capture and fire. Hold for continuous fire. |
| Mouse | Aim while the window has captured the pointer. |
| Arrows and F | Aim and fire with the keyboard. Useful if capture is unavailable. |
| Space | Dash along your movement direction, or forward when stationary. |
| R | Reload a partially used 24-round magazine. An empty magazine reloads automatically. |
| P | Pause and release the pointer. Press again to resume and click to recapture. |
| Enter | Restart from the first wave, including after defeat or victory. |
| Esc | Exit. |

Losing focus pauses an active match. The game uses a flat movement plane.
Pitch changes where you aim. It does not change your height.

## Read the implementation

- [app.rs](../../examples/rift_surge/app.rs) binds keys to actions. Fixed
  updates run at about 120 Hz. Frame updates read relative mouse motion and
  own pointer capture. The [main function](../../examples/rift_surge/main.rs)
  supplies a 960 × 540 window.
- [combat.rs](../../examples/rift_surge/combat.rs) keeps the match in one
  World Resource. Follow `Match::step` from movement through damage and
  wave advancement. The cannon resolves a hit immediately. Enemy orbs
  travel over several ticks, giving you time to dodge.
- [station.rs](../../examples/rift_surge/station.rs) and
  [models.rs](../../examples/rift_surge/models.rs) generate original indexed
  meshes with [vertex colors](../../examples/rift_surge/geometry.rs).
  The deck samples a light field once during construction.
  [scene.rs](../../examples/rift_surge/scene.rs) moves shared mesh instances
  and mounts the weapon in camera space.
- [hud.rs](../../examples/rift_surge/hud.rs) projects glow sprites from the
  same camera. The HUD reads damage, ammo and energy after the fixed ticks.
  Resizing the viewport leaves the combat rules unchanged.

## Try a rule change

In `combat.rs`, change `DASH_COST` from 40 to 60. The player can now dash once
on a full charge. Predict how many seconds it will take to regain the 20
energy needed for the next dash.
Check when the bar in `hud.rs` changes color and update the energy assertion in
[the tests](../../tests/rift_surge.rs).

```sh
cargo test --locked --no-default-features --test rift_surge
cargo test --locked --no-default-features --features headless-text --test rift_surge
```

The first command runs combat without a renderer. The second also builds
the application, feeds key events and verifies published 3D and HUD data,
pause, restart and pointer release on focus loss. Neither opens a window.
