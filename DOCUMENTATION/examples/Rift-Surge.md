# Rift Surge

[Documentation](../README.md) / [Getting started](../Getting-Started.md) / Examples

Jump across lava, launch yourself onto a gallery and fire rockets down
into a pack of machines. Clear three waves to seal the rift. This
first-person arena runs its movement and combat on a fixed clock, so you
can test a rocket jump without opening a window.

![Rift Surge, a first-person view of the foundry and its glowing turbine](../../examples/assets/gallery/rift_surge.png)

Run from the repository root. The default desktop host draws the arena.
The `text` feature draws the instruments using the bundled DejaVu Sans font.

```sh
cargo run --locked --release --features text --example rift_surge
```

To play with [sound effects](../../examples/rift_surge/sounds.rs), enable
`audio` as well. Linux builds with this feature need the
[audio prerequisites](../guides/Audio-Output.md). Append `-- --silent`
to the following command to mute the effects.

```sh
cargo run --locked --release --features text,audio --example rift_surge
```

## Your first three runs

The machines wait for you to move, jump or shoot. The arrow keys let
you look around before you start. Press **Enter** to reset between runs.

1. **Compare two shots.** Hold F for half a second without aiming away
   from the gunner ahead. Four cannon hits give you 200 points. Restart
   and tap G. Watch the rocket cross the room before the score changes.
   Aim at the ground between two enemies to catch both in one blast.
2. **Jump the left trench.** From the starting view, hold A and Space
   for about 0.6 seconds and let go. The cannon turns gold, its magazine
   refills and both weapons deal double damage for 2.5 seconds. Each kill
   during that time restores up to 12 health. Running through the lava
   costs 15 health per burn. Going around either end is safe.
3. **Try a rocket jump.** Hold the down arrow until you are looking
   straight down. Tap G, then look up. The blast costs 8 health
   and lifts you higher than a normal jump. Angle the shot behind you
   for a forward push.

![After clearing the trench, the yellow timer shows how much double damage time remains. The jump pad is on the left.](../../examples/assets/gallery/rift_surge_jump.png)

## Find the high ground

Each side has a bright jump pad between two pillars. Step onto a pad and
release the movement keys. It will throw you onto the raised gallery.
From there, look down and aim at the ground beneath a group of enemies.
Pick up a green cell when injured or below 65 energy. It restores up to
30 health and all rocket energy, then returns after 13 seconds.

Hold Space while moving to jump again as soon as you land. While in
the air, turn and strafe into a new direction to gain speed. Watch for
purple wardens firing three projectiles at once. A red dot near the
reticle points toward an enemy behind cover or outside your view.

| Control | Action |
| --- | --- |
| WASD | Move relative to the camera and steer in the air. |
| Space | Jump. Hold to chain jumps. |
| Mouse or arrows | Aim. Either mouse button requests pointer capture. |
| Left button or F | Fire the cannon. Hold for continuous fire. |
| Right button or G | Launch a rocket for 25 energy. The thin lower-left bar refills over time. |
| R | Reload a partially used 24-round magazine. An empty magazine reloads automatically. |
| P | Pause and release the pointer. Press again to resume and click to recapture. |
| Enter | Restart, including after defeat or victory. |
| Esc | Exit. |

Losing focus pauses an active match.

## Read the implementation

- [app.rs](../../examples/rift_surge/app.rs) binds keys to actions. Fixed
  updates run at about 120 Hz. Frame updates read relative mouse motion and
  own pointer capture. The [main function](../../examples/rift_surge/main.rs)
  supplies a 960 × 540 window.
- [combat.rs](../../examples/rift_surge/combat.rs) keeps the match in one
  World Resource. Follow `Match::step` from movement through damage and
  wave advancement. In `travel`, horizontal velocity carries across jumps
  while gravity changes vertical speed. In `explode`, the distance from
  the blast determines both the launch impulse and damage to enemies.
- [station.rs](../../examples/rift_surge/station.rs) and
  [models.rs](../../examples/rift_surge/models.rs) generate original indexed
  meshes with [vertex colors](../../examples/rift_surge/geometry.rs).
  The deck samples a light field once during construction. Its grates and
  the crossing test share `TRENCHES`, `BANK` and `END`.
  [scene.rs](../../examples/rift_surge/scene.rs) moves shared mesh instances
  and mounts the weapon in camera space. Follow the needle transform to
  see how the dial on the barrel tracks the magazine during recoil.
- [hud.rs](../../examples/rift_surge/hud.rs) projects glow sprites from the
  same camera. The HUD reads damage, ammo and energy after the fixed ticks.
  Resizing the viewport leaves the combat rules unchanged.

## Try a rule change

In `combat.rs`, lower the jump pad's launch speed from 18 to 12. Predict
whether the player will clear the 3.2-unit gallery under 28 units of
gravity. Run [the tests](../../tests/rift_surge.rs) and inspect the
measured peak in the pad test. Restore the original speed and rerun.

```sh
cargo test --locked --no-default-features --test rift_surge
cargo test --locked --no-default-features --features headless-text --test rift_surge
```

The first command runs combat without a renderer. The second also builds
the application, feeds key events and verifies published 3D and HUD data,
pause, restart and pointer release on focus loss. Neither opens a window.
