# Sim;Logic examples

[Home](../README.md) / [Handbook](../DOCUMENTATION/README.md) / Projects

Run the commands below from the [Sim;Logic source directory](../DOCUMENTATION/Getting-Started.md#use-the-development-branch).
Cargo fetches the matching Engine from crates.io.
For a new Cargo project, use the [single-file introduction](../DOCUMENTATION/Getting-Started.md#first-light).
The source links open the files to read first.

[First steps](#first-steps) · [Interactive lessons](#interactive-lessons) · [Playable games](#playable-games) · [Game rules](#game-rules) · [Windows and input](#windows-and-input) · [Drawing](#drawing) · [Full applications](#full-applications)

## First steps

| Source | Run | What to look for |
| --- | --- | --- |
| [First light](first_light.rs) | `cargo run --locked --example first_light` | Hold D to reach the ring. Double the speed. |
| [First tick](first_tick.rs) | `cargo run --locked --no-default-features --example first_tick` | Check a position of 0.08 after one step. |
| [Two worlds](two_worlds.rs) | `cargo run --locked --no-default-features --example two_worlds` | Find the frame where the results screen first sees the score. |

## Interactive lessons

Follow the lessons in order or start with a picture. Each lesson has a
playable scene and a separate way to verify its rules without a window.
In each directory, start in `main.rs` for the window and `game.rs` for the rules.

| [01 · Orbital Crossing](../DOCUMENTATION/examples/Moving-Ball.md) | [02 · Sun Court](../DOCUMENTATION/examples/Rectangle-Room.md) |
| --- | --- |
| ![Ringed planet over a purple valley](assets/gallery/moving_ball.png) | ![The courtyard puzzle](assets/gallery/rectangle_room.png) |
| `cargo run --locked --example moving_ball` | `cargo run --locked --example rectangle_room` |
| [Movement and pause](moving_ball/game.rs) · Press Enter to switch skies. | [Proposed moves](rectangle_room/game.rs) · Find a path to the sun. |
| **[03 · Firefly Grove](../DOCUMENTATION/examples/Coin-Pickup.md)** | **[04 · Motion Vectors](../DOCUMENTATION/examples/Acceleration-Vectors.md)** |
| ![A fox surrounded by nine gold coins](assets/gallery/coin_pickup.png) | ![Two measured vectors and a trail](assets/gallery/acceleration_vectors.png) |
| `cargo run --locked --example coin_pickup` | `cargo run --locked --example acceleration_vectors` |
| [Events and commands](coin_pickup/game.rs) · Collect one coin and watch the counter. | [Acceleration and velocity](acceleration_vectors/game.rs) · Release the keys and watch the body coast. |

## Playable games

Each game uses the desktop and text features. These commands build optimized
binaries. The first build may take several minutes. Press Esc to exit.
The linked guides include a test you can run without a graphics device.
For [sound effects](../DOCUMENTATION/guides/Audio-Output.md#sound-effects-in-the-games),
change `--features text` to `--features text,audio`.

| Guide | Run | Where to change the rules |
| --- | --- | --- |
| [Rift Surge](../DOCUMENTATION/examples/Rift-Surge.md) | `cargo run --locked --release --features text --example rift_surge` | [Combat](rift_surge/combat.rs) · Change the magazine size and time a reload. |
| [Breakshift](../DOCUMENTATION/examples/Breakshift.md) | `cargo run --locked --release --features text --example breakshift` | [Demolition](breakshift/model.rs) · Change the blast radius and compare cargo losses. |
| [Orbit Atlas](../DOCUMENTATION/examples/Orbit-Atlas.md) | `cargo run --locked --release --features text --example orbit_atlas` | [Flight](orbit_atlas/game.rs) · Change the speed scale, then compare a planet approach with interstellar flight. |
| [Borderlines](../DOCUMENTATION/examples/Borderlines.md) | `cargo run --locked --release --features text --example borderlines` | [Campaign](borderlines/campaign.rs) · Compare a small opening attack with a large one. Watch the reserve grow back. |

## Game rules

| Source | Run | Try this |
| --- | --- | --- |
| [Camera follow](camera_follow/game.rs) | `cargo run --locked --example camera_follow` | Move past a landmark and change the camera offset. |
| [Projectile arena](projectile_arena/game.rs) | `cargo run --locked --example projectile_arena` | Use Space to shoot. Trace a hit from projectile to score. |
| [Persistent score](persistent_score/game.rs) | `cargo run --locked --example persistent_score` | Press Space twice, then Enter. Check what survives replacement. |
| [Click to place](click_to_place/main.rs) | `cargo run --locked --example click_to_place` | Left-click to place, resize, then right-click to clear. |

## Windows and input

| Source | Run | Try this |
| --- | --- | --- |
| [Input cancellation](input_cancellation/main.rs) | `cargo run --locked --no-default-features --example input_cancellation` | Separate cancelled releases from ordinary ones in the log. |
| [Worker commands](external_commands/main.rs) | `cargo run --locked --no-default-features --example external_commands` | Find the overflow check in the bounded queue. |
| [Buttons](ui_buttons/main.rs) | `cargo run --locked --features text --example ui_buttons` | Start a press inside, release outside and check the count. |
| [Text entry](text_entry/main.rs) | `cargo run --locked --features text --example text_entry` | Type, then press F8 for a sample paste. F12 exits. |
| [Interface lab](interface_lab/main.rs) | `cargo run --locked --features text --example interface_lab` | Change focus with Tab. Press Enter to activate. |
| [Desktop overlay](desktop_overlay/main.rs) | `cargo run --locked --features text --example desktop_overlay -- "$LOGIC_OVERLAY_OUTPUT"` | [Set up KWin and the output name first](../DOCUMENTATION/guides/Desktop-Overlay.md). |

## Drawing

| Source | Run | Try this |
| --- | --- | --- |
| [Screen HUD](screen_hud/game.rs) | `cargo run --locked --example screen_hud` | Press Space and check which light still pulses. |
| [Image board](image_board/game.rs) | `cargo run --locked --example image_board` | Toggle the moving image's crop with Space. |
| [Text labels](text_labels/scene.rs) | `cargo run --locked --features text --example text_labels` | Pause the clock and follow the moving label. |
| [World views](world_views/main.rs) | `cargo run --locked --example world_views` | Pause with Space and zoom with Q or E. Compare all cameras. |
| [Layered view](layered_view/main.rs) | `cargo run --locked --features text --example layered_view` | Press F3 to reject a layer and F4 to restore it. |

## Full applications

Run larger applications in release mode. Each guide explains the controls
and points to the code responsible for the first interaction.

| Guide | Run | Start here |
| --- | --- | --- |
| [Iron Maze](../DOCUMENTATION/examples/Iron-Maze.md) | `cargo run --locked --release --example iron_maze` | [Movement, raycasting and targets](iron_maze/main.rs) |
| [Frontier](../DOCUMENTATION/examples/Territory-Wars.md) | `cargo run --locked --release --example territory_wars` | [Territory, bots and camera](territory_wars/main.rs) |
| [Piano roll](../DOCUMENTATION/examples/Piano-Roll.md) | `cargo run --locked --release --features audio --example piano_roll -- --silent` | [Edit a note and switch views](piano_roll/main.rs) |
| [Twin Fields](../DOCUMENTATION/examples/Voxel-Sandbox.md) | `cargo run --locked --release --features text --example voxel_sandbox` | [Explore the voxel world](voxel_sandbox/main.rs) |

Even silent playback requires the [audio build dependencies](../DOCUMENTATION/guides/Audio-Output.md).
Read [saving](../DOCUMENTATION/examples/Voxel-Sandbox.md#saving) before replacing a voxel save.
