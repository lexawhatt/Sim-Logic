# Borderlines

[Documentation](../README.md) / [Getting started](../Getting-Started.md) / Examples

Lead teal Veyra on the fictional Meridian Coast. Three rivals compete for
35 provinces. Connect **18 provinces** to your capital or capture the last
rival capital to win. You lose if Veyra falls or a rival links 18 first.

Run from the [development checkout](../Getting-Started.md#use-the-development-branch).
Keep the default desktop feature and enable text.

```sh
cargo run --locked --release --features text --example borderlines
```

![The Meridian Coast with Veyra selected, its neighboring provinces highlighted and the army orders on the right](../../examples/assets/gallery/borderlines.png)

## Take your first mill

1. **Find Veyra.** The gold counter marks your selection. A star marks
   each capital. A small gold square marks a steel mill. The clock waits
   for your first march, Play or Space.
2. **Point at Aster**, the sandy province immediately east of Veyra. Its
   garrison is 9. At 75%, you send 24 of Veyra's 34 troops. The footer
   shows what will happen if the defenders stay put.
3. **Click Aster or press Enter.** Watch the column move for two game
   seconds. Veyra keeps 10 troops. Aster turns teal, its new garrison
   is 15, and income rises from 7 to 11 steel per day.
4. **Press Space.** The clock stops. You can still issue orders. Press Q
   to spend 10 steel on eight recruits in Aster. The garrison rises to 23.
   Select Veyra and right-click Aster to send more troops from home.
5. **Resume with Space.** A day lasts six game seconds. Watch the thin
   strip below Day. When it fills, check your steel and mill garrisons.
   Rivals start issuing orders after two days.

## Give orders

| Control | Result |
| --- | --- |
| Left-click teal land | Select a province. The gold lines show legal crossings. |
| Left-click a neutral or enemy neighbor | Send an attack from the selection. |
| Right-click a friendly neighbor | Transfer troops to its garrison. |
| 50%, 75% or 100% | Choose the share of mobile troops to send. One defender always stays. |
| Recruit or Q | Spend 10 steel for 8 local troops. |
| Build mill or F | Spend 18 steel for a permanent mill. Each province can have one. |
| Play, Pause or Space | Start the clock, pause it or resume it. |
| 1, 2 or 3 | Select 1x, 2x or 4x speed. |
| Restart or R | Restore the original borders, armies, treasury and clock. |
| Esc | Exit. The campaign lives in memory for this run. |

Each province can send one column at a time. You can attack from several
provinces while other columns travel. To send half of 15 troops, first
reserve one, then take half of 14. Fractions round down, with a minimum
of one when troops are available.

An arriving column joins a friendly garrison. Otherwise it must beat the
current guard, including a **+4 defense bonus** at an active capital. On
success the difference becomes the new garrison. A tie leaves a defender.
A failed attack costs the entire column and reduces the garrison by the
number sent, down to a minimum of one. Taking a capital removes that faction's
marching armies and leaves its other provinces neutral.

## Cut a supply line

A province is supplied if you can trace a path through your own land to
your capital. Every supplied province produces one steel per day. Its mill
adds three steel and one local troop. An isolated province cannot recruit,
build or attack. It loses one troop per day until only one remains. You
can still transfer troops to friendly neighbors.

Look for a narrow strip joining two groups of enemy provinces. Capturing
that strip can stop several mills at once. The standings count only linked
provinces, so restoring one crossing can also win a campaign.

## Follow one order in Rust

Start at [main.rs](../../examples/borderlines/main.rs). Then trace the click
through these files.

1. [map.rs](../../examples/borderlines/map.rs) assigns each land pixel to
   a town. `Atlas::new` counts shared border pixels to build a table of
   neighbors. The game uses the same mask for drawing and picking.
2. [game.rs](../../examples/borderlines/game.rs) maps the pointer to that
   chart using the window size recorded with the click. `controls` runs
   once per frame, including when the campaign clock is stopped.
3. [campaign.rs](../../examples/borderlines/campaign.rs) subtracts troops
   at departure. Sim;Logic calls `simulate` every 50 ms of simulation.
   At 1x, `advance` moves the campaign clock one step. At 4x it runs four
   steps so arrivals and paydays keep their order. Each arrival checks
   ownership again. A conquest triggers a search outward from each capital.
4. [cartography.rs](../../examples/borderlines/cartography.rs) prepares the
   ocean and one transparent image per province at startup.
   [dashboard.rs](../../examples/borderlines/dashboard.rs) tints the images
   and positions army counters. [panels.rs](../../examples/borderlines/panels.rs)
   draws the order panel and previews.

## Experiment with the opening

Restart and choose 50% before attacking Aster. How many troops should
remain in Veyra? Check for **18 at home and 7 in Aster**. Then try 100%
and consider which neighbor can reach your capital.

For a code exercise, change the starting `percent` in `Campaign::new` from
75 to 50. Run the [campaign tests](../../tests/borderlines.rs) without a
display. Find the assertion that still expects 10 defenders, update it to
18 and run the tests again.

```sh
cargo test --locked --no-default-features --test borderlines
```

The tests also exercise cut supply lines, simultaneous rival orders, the
last capital and a legal route to 18 linked provinces. Restore 75 to replay
the opening pictured above.
