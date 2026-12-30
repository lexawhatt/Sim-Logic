# Orbital Crossing

[Documentation](../README.md) / [Getting started](../Getting-Started.md) / Examples

Fly a blue ball across a valley, freeze it in midair and switch to an
orange sky. You will change one number and check the effect with an exact
10 ms step.

Run this from the [development checkout](../Getting-Started.md#use-the-development-branch)
with the default `desktop` feature.

```sh
cargo run --locked --example moving_ball
```

| Blue world | Orange world |
| --- | --- |
| ![Blue orb over the valley](../../examples/assets/gallery/moving_ball.png) | ![Orange orb after switching worlds](../../examples/assets/gallery/moving_ball_sunset.png) |

## Try a round trip

| What to do | What to look for |
| --- | --- |
| Hold D or the right arrow, then release it. | The ball moves right and stops. Try W, A and S or the other arrows. |
| Tap Space. Press and release Enter. | Two pause bars appear inside the ball. The sky stays violet. |
| Tap Space again, then tap Enter. | The ball turns orange and starts a little right of center. The planet is now on the left. |
| Tap Enter again. | A new blue ball appears at the center, even if you left it at the edge. |
| Press Esc. | The window closes, even during pause. The terminal reports two World switches. |

## Trace one press of D

Open [game.rs](../../examples/moving_ball/game.rs) at `build`. The
[window code](../../examples/moving_ball/main.rs) calls this function first.

1. `bind_wasd_and_arrows` gives D and the right arrow the same name,
   `Control::Right`. The movement rule can handle both keys in one place.
2. In `add_world`, find `world.spawn((Ball, start, orb, movement))?`.
   This creates one object. `Ball` marks it as the player, `start` holds
   its position, `orb` is the picture and `movement` supplies the controls
   and speed.
3. `app.add_digital_movement2d_system()` tells the game to move objects
   with that movement rule on each fixed tick. A tick takes 0.010 seconds
   of game time. At 8 units per second, one tick to the right adds
   `8 * 0.010 = 0.08` to the ball's x coordinate.
4. `stay_on_screen` runs next. It reads the new position and limits x to
   the range from -14 to 14. Hold D long enough to see the ball stop.

The valley and ball are two pictures called *sprites*.
[scenery.rs](../../examples/moving_ball/scenery.rs) paints them when the
application starts. The landscape has no movement rule, so it stays still.

## Change the speed and test your prediction

Run the [lesson test](../../tests/moving_ball.rs) once before editing.
It supplies key presses and elapsed time without opening a window.

```sh
cargo test --locked --no-default-features --test moving_ball
```

Near the top of `game.rs`, find `SPEED` and change its value from `8.0`
to `12.0`. How far should the ball travel in one tick? Run the test again.
The first distance check still expects `0.08`, so the test should fail.

Change all three `0.08` values in the test to `0.12` and rerun it. The first
step moves farther, the paused step preserves that position and the first
upward step in the orange World uses the new speed too. Run the windowed
example again to feel the difference.

## Why Space works during pause

A **World** holds the current objects. `build` registers a recipe for each
World, then connects them in both directions. The loop over `(from, to)`
registers an Enter handler for each starting World. Only the active World's
handler runs. It asks for a fresh copy of the destination on a fixed tick.

Pausing stops those ticks. A tap of Enter during pause never reaches the
fixed update, even after you resume.
The `pause_and_exit` function runs once per frame, including paused frames,
so you can resume or quit. If a fixed tick replaces the World, the frame
handler waits until the next frame. Try the keys one at a time.

Next, [Sun Court](Rectangle-Room.md) adds walls. Predict what happens
when you hold two directions and only one would carry you through a wall.
