# Borderlines

[Documentation](../README.md) / [Getting started](../Getting-Started.md) / Examples

You are the teal patch in the middle of the Meridian Coast. Eleven rivals
are about to expand. Claim **55% of the land** before any one of them
does. Losing your last cell also ends the game.

Run from the [development checkout](../Getting-Started.md#use-the-development-branch).

```sh
cargo run --locked --release --features text --example borderlines
```

For optional effects run
`cargo run --locked --release --features text,audio --example borderlines`.
Append `-- --silent` to mute that build.

![Starting positions. The teal arrow points east into open land and the slider is set to send 416 troops.](../../examples/assets/gallery/borderlines_opening.png)

## Play the first ten seconds

1. Find **YOU**. The number inside your border is your reserve. You start
   with 1,040 troops. The slider starts at 40%, so the next click sends 416.
2. Click pale land to the right of the arrow or press **Enter**. Your free
   reserve drops to 624. Teal cells advance toward the target in a wave.
   Every new cell costs one troop on unclaimed land.
3. Click another stretch of pale land to spread toward it. Watch your
   income rise beside the reserve. The number inside each rival's border
   is how many troops they have kept at home.
4. Press **Space** to study the map. Find a weak rival sharing an edge
   with you. Click anywhere inside their color and resume with Space.
   Your troops push from the shared front toward your click.
5. Right-click to bring back any unspent troops. Try leaving more in
   reserve next time and see how long your border holds.

![Thirteen seconds into play, the teal reserve has reached 4,108 troops and the slider is at 60%.](../../examples/assets/gallery/borderlines.png)

## Controls

| Input | Effect |
| --- | --- |
| Click pale land | Expand toward the pointer from your current frontier. |
| Click a touching rival | Attack that color. A diagonal corner alone does not count. |
| Click during a wave | Redirect the unspent troops and add a new share of your reserve. |
| Drag the gold slider | Set the next order from 5% to 95% in five-point steps. |
| 1, 2, 3, 4 | Set 20%, 40%, 60% or 80%. |
| Right-click | Recall the active wave. |
| Enter | Start with an eastward wave. |
| Space | Start, pause or resume. You can issue orders while paused. |
| R | Restart with the original coast, borders and balances. |
| Esc | Exit. |

## Why hold troops back?

Every second you gain 12 troops plus one for every four cells you hold
and one for every 25 troops in reserve. Each part rounds down. Growth
stops at six troops per cell. The rivals start moving after three seconds
and earn one troop per six cells. This gives your exposed central position
a small production advantage. Sending a large wave gives you a chance to
claim more land, but reduces your next reserve bonus and weakens defense.

An enemy cell costs two troops plus the defender's whole troops per cell,
up to six extra. For example, a rival with 900 troops across 300 cells
costs five troops per cell to dislodge. The game checks that cost again
on the next pulse. Watch for rivals who have just sent most of their
reserve elsewhere.

The leaderboard and your progress bar measure land. Lakes and sea do
not count. A wave cannot cross water, skip a rival or jump inland.

## Trace a click through the code

Start at [main.rs](../../examples/borderlines/main.rs) and follow the
same opening as above.

1. [game.rs](../../examples/borderlines/game.rs) converts the recorded
   pointer position to a grid index. It uses the viewport at the time of
   the click, including the margins of a resized window.
2. [map.rs](../../examples/borderlines/map.rs) defines the coast. A flood
   fill keeps only the mainland reachable from your start. Each five-pixel
   square has four possible neighbors.
3. [campaign.rs](../../examples/borderlines/campaign.rs) checks the shared
   border and withdraws troops in `send`. Every 50 ms, `advance` moves
   the clock one pulse. `push_front` collects legal cells before taking any
   of them. This keeps a single pulse from racing across the entire map.
4. [dashboard.rs](../../examples/borderlines/dashboard.rs) groups adjacent
   cells of one color into horizontal strips. The labels follow the
   territory as it grows. [cartography.rs](../../examples/borderlines/cartography.rs)
   creates the permanent coastline and relief at startup.
   [panels.rs](../../examples/borderlines/panels.rs) draws the controls.

## Try a different opening

Restart, tap **1** and press **Enter**. Predict the size of the wave before
looking at the slider. You should send **208** troops and leave **832**.
Restart again and try **4**. Which opening gives you more land after one
second? Which leaves more troops available for defense?

For a code experiment, change the reserve bonus in `Campaign::income`
from `balance / 25` to `balance / 50`. Compare the initial income with the
original **+122/s**. Restore the original value, then run the
[replays and rule checks](../../tests/borderlines.rs) without a window.

```sh
cargo test --locked --no-default-features --test borderlines
```
