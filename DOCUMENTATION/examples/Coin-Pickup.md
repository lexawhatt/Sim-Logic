# Firefly Grove

[Getting started](../Getting-Started.md) / Coin Pickup

Guide the fox through the clearing. A coin disappears when you touch it.
Trace that one pickup from the first contact to the number in the corner.

![A fox between nine gold coins in a moonlit forest. The counter reads zero out of nine.](../../examples/assets/gallery/coin_pickup.png)

Run this in the [development checkout](../Getting-Started.md#use-the-development-branch)
with the default `desktop` feature.

```sh
cargo run --locked --example coin_pickup
```

## Play a round

1. Hold **D** or the **right arrow** until you touch the nearest coin, then
   release it. The counter should read **1/9**. Stay there for a moment.
   It should still read **1/9**.
2. Use **WASD** or the **arrow keys** to visit the other coins in any order.
   At **9/9**, the fox stops and **CLEAR** appears.
3. Press **R** to return to the center with all nine coins and a fresh score.
   You can restart mid-round too. **Esc** closes the window.

## Follow one coin through a tick

Open [game.rs](../../examples/coin_pickup/game.rs). Start at
`build_application_with_time`. The World factory creates a fox at the origin,
a coin at each position in `COINS` and a shared `Score`. Below the factory,
four Systems run in order on each fixed tick.

| System | What happens |
| --- | --- |
| `move_player` | Reads held directions, moves the fox and keeps it inside the clearing. |
| `detect_pickups` | Checks the fox's circle against entities marked `Coin`. Each hit queues a removal and sends a `CoinCollected` event worth one point. |
| `apply_score` | Reads those events and adds their points to the World's score. |
| `scenery::animate` | Selects the new counter image and shows the win banner when the score reaches nine. |

Why does standing still give only one point? The event reaches the reader
in that same tick and expires at the end of the stage. The queued
`despawn` takes effect when the stage commits, so the next tick has no coin
there to detect. The score changes directly. If a stage fails, check the
frame report before assuming a queued removal succeeded.

[main.rs](../../examples/coin_pickup/main.rs) fits the clearing to the window.
[scenery.rs](../../examples/coin_pickup/scenery.rs) chooses rectangles from a
single image drawn by [pixels.rs](../../examples/coin_pickup/pixels.rs).
The fox, coins, digits and labels all use that image, so you can run this
example without the `text` feature.

## Try a larger pickup radius

Run the [headless tests](../../tests/coin_pickup.rs) once before editing.

```sh
cargo test --locked --no-default-features --test coin_pickup
```

In the first test, the fox moves one unit per tick. The first coin is two
units to the right. After one tick the centers are one unit apart. The two
radii add up to `0.5 + 0.3 = 0.8`, so the first tick misses and the second
collects the coin.

Change `COIN_RADIUS` in `game.rs` from `0.3` to `0.6`. Predict which tick
will collect it, then rerun the test. The first check now reports one
removal instead of zero. Run the windowed game and try approaching a coin
with short taps. Its artwork stays the same size. Restore `0.3` and rerun the tests
to finish.

Next, [move a score between two Worlds](../Getting-Started.md#move-a-score-between-two-worlds).
