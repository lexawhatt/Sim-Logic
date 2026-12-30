# Sun Court

[Getting started](../Getting-Started.md) / Rectangle Room

Guide the blue traveler to the golden sun. You will try a move on a copy of
the player's position and keep it only when the whole step is clear.

Run from the [development checkout](../Getting-Started.md#use-the-development-branch)
with the default `desktop` feature.

```sh
cargo run --locked --example rectangle_room
```

![A blue traveler starts at the lower left of a tiled courtyard. Three red walls separate it from a golden sun at the lower right.](../../examples/assets/gallery/rectangle_room.png)

## Find a clear path

1. Hold **D** or the **right arrow**. The traveler leaves its blue tile and
   stops at the first red wall. Keep holding right and press **W**. A diagonal
   step into the wall stops both directions.
2. Release right and keep holding **W**. Now you can move up. Cross the
   first flower mosaic at the top, the middle one at the bottom and the
   last one at the top. Use **WASD** or the **arrow keys**.
3. Walk onto the golden sun. A check mark appears and movement stops.
   Press **R** to return to the blue tile. You can restart at any time.
   **Escape** closes the window.

For a closer look at one collision, run the same controls in an empty room.
The standalone `--` separates Cargo's options from the example's arguments.

```sh
cargo run --locked --example rectangle_room -- --practice
```

## Predict where the traveler stops

Open [game.rs](../../examples/rectangle_room/game.rs). Find the four walls in
`build_application_with_time`. Each row gives a center x, center y, full width
and full height. The right wall is centered at x = 8 and measures 0.7 units
across. Its inner edge is at x = 7.65.

The player has a radius of 0.5. When its center reaches x = 7.15, the two
shapes touch. Touching counts as a collision, so the last accepted position
must be a little to the left of 7.15.

Now find `move_player`. It runs on each fixed tick, one step of game time.

1. `normalized_digital_axis` turns the held keys into a direction. A diagonal
   covers the same distance per tick as a straight move.
2. `translated_by(step)` returns a proposed transform. The traveler is
   still at the old position.
3. `has_overlap_with_circle` tests the proposed circle against the entities
   marked `Wall`. An overlap ends the function immediately.
4. `*transform = proposed` commits a clear step. Only then can the new
   position count as a win. Keeping the whole transform preserves small
   fractions of movement between ticks.

This tests the destination of each step. A very large step could jump across
a thin wall. Keep the step small for this exercise.

## Move a wall

In the practice room, change the last row of `walls` from
`(8.0, 0.0, 0.7, 12.0)` to `(4.0, 0.0, 0.7, 12.0)`. Rerun the practice command
and hold **D**. The traveler should stop just before x = 3.15, about halfway
to the old wall. Restore the row before running the tests.

The wall and its collider move together because they share one
`Transform2d`. In `build`, `with_matching_collider()` uses the size of each
shape to create its collider. The tiles, trees and shadows in
[scenery.rs](../../examples/rectangle_room/scenery.rs) have no colliders.
The [window code](../../examples/rectangle_room/main.rs) scales the view
when you resize it. Neither the tiles nor the window size affect your route.

## Replay the route without a window

```sh
cargo test --locked --no-default-features --test rectangle_room
```

Both [tests](../../tests/rectangle_room.rs) should pass. The practice test
chooses 100 ms ticks so one step covers `8 × 0.1 = 0.8` units. Eight steps
to the right reach x = 6.4. The first diagonal fits. The next would cross
the limit at 7.15, so x and y stay put. Releasing **D** lets **W** work again.

The courtyard test uses the ordinary game clock. It tries the shortcut,
follows the winding route, checks the win and restarts. On restart,
`teleport` sets both the old and new positions to the starting tile so the
traveler never appears to fly back through a wall.

Explore [movement and collision](../guides/Movement-and-Collision.md), or
try [Firefly Grove](Coin-Pickup.md) next. What should happen when the player
touches a coin instead of a wall?
