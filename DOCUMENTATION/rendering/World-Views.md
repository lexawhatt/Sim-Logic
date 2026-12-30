# World sprites and additional 2D views

[Documentation](../README.md) / Rendering

Show a scene through three cameras while the game advances just once.
From the [development checkout](../Getting-Started.md#use-the-development-branch)
run this with the default `desktop` feature.

```bash
cargo run --locked --example world_views
```

Look for the rectangular inset on the left and the tilted view on the
right. Press Space to freeze the animation. While paused, pan the primary
camera with the arrows, zoom with Q/E and left-click in the main view to
mark a World point. Pan again. The mark moves with the scene and the HUD
stays in the corner. Enter replaces the World. Escape exits.

Read [game.rs](../../examples/world_views/game.rs) for animation and the
paused editor camera, then [main.rs](../../examples/world_views/main.rs) for
drawing. In `pass.add_view`, change the last layer from `Layer::DEFAULT` to
`Layer::FOREGROUND`. The red markers should now also appear in the left
inset. Only the filter for that camera changed.

The example uses only public Logic APIs. If you depend on Engine directly,
use the same sibling Engine 0.7.0 path as Logic. If insets disappear at high
resolutions, check [the target budget and omission report](#limits-and-diagnostics).

## One snapshot, multiple cameras

Keep simulation in [shared systems](../../examples/world_views/game.rs).
The headless runner and the desktop adapter execute the same systems.
The ordinary `run_desktop` path still draws the primary World and HUD.
For extra drawing use `run_desktop_with_pass(initial, config, prepare)`.
The callback receives a `DesktopSnapshot` and an empty `WorldPass` for each
eligible frame. A committed replacement supplies the new generation.
Occluded or stale snapshots never reach the callback. Preparation runs before
GPU submission, so it does not imply a successful present. An error stops the
loop. Put simulation side effects in Systems.

- Read the active generation, interpolated camera and resolved placements from
  `snapshot.frame`. For custom components, read `snapshot.runner` and use
  `snapshot.frame.interpolation_alpha()` with the same previous/current pair.
  Component inspection includes disabled entities. Resolved placements exclude them.
- Use `snapshot.viewport` in logical pixels and `snapshot.physical_size` for
  actual pixels. `snapshot.scale_factor` converts logical distances to pixels.
- `pass.set_camera(camera)` changes only this presentation. Store an editor
  camera in an Application Resource, change it in FrameUpdate while paused,
  and stop overriding it to resume play. Pick with the camera in the original
  [mouse edge](../guides/Pointer-Input.md#delayed-input-and-aim).
- Use `pass.geometry()` for a bounded Engine scene in world units. It follows
  the primary World and any managed 3D target. The host then composites
  secondary views in request order and draws the screen HUD once.

`pass.add_view` takes a camera, a logical viewport region inside the surface
and an inclusive layer range. It uses local projection within that rectangle.
`pass.add_mapped_view` maps a full-size camera to a convex polygon. Supply
`ImageVertex2d` vertices in boundary order with explicit normalized UVs.
Its boundary may extend outside the screen. Engine validates convexity during
preparation. A third request returns `ViewError::Limit` without changing the
first two. Neither view contains screen UI, custom geometry, 3D or nested views.
No additional simulation ticks run.

## World-space atlas placements

Register straight-alpha RGBA8 pixels once and attach `WorldSpriteVisual` beside
a `Transform2d`. Positive size is in world units. The interpolated translation
locates a normalized top-left-relative pivot, centered by default. Rotation is
counterclockwise in Y-up world space. Flips only reflect texture coordinates.
Use a top-left texel `ImageRegion` for animation and normalized straight linear
RGBA for tint and opacity. Invalid edits preserve the last valid value.

Primitives precede sprites on the same layer. Sprite order uses the integer
order and then stable entity identity. Adjacent placements with the same layer,
atlas and filter form one batch. A material change splits runs without reordering
translucent placements. The same batches serve all cameras. The desktop cache
shares immutable textures with screen images across World replacement. Device
recovery rebuilds GPU storage from the CPU assets.

## Limits and diagnostics

Enable `RenderLimits::with_max_world_sprites` and set `FrameLimits` for the
required sources, vertices, textures and draws. The default World sprite and
screen image limits are independently zero. The example provides working limits.
One batch needs one source and six vertices per sprite. Distinct primitive layers
can add sources when interleaved with sprites. The game geometry scene starts
with the World scene budget.

Each secondary composition has the same Engine frame limits as the primary.
These are per submission. A secondary target always uses the full physical
surface size, even for a small region. The combined nominal target cap is
64 MiB by default, further restricted by the frame texture limit. Set
`pass.set_target_limit(bytes)` to reduce or raise the cap. Size changes retire
old targets before allocation. The host reuses CPU boundary storage for two
requests. Each callback starts with no active views, the snapshot camera,
fresh geometry and the default target limit. A storage or offscreen frame budget refusal
omits that view and remaining views. If the final composition exceeds budget,
the host retries once without secondary views before presenting. An over-budget
primary frame follows the normal presentation error policy.

Read `DesktopRunReport::world_pass()` for the latest batch count, uploaded
instance bytes, target sizes and omissions. Match its `frame_index` and
`generation` to the callback's `DesktopSnapshot::frame_index` and
`frame.world_generation()`. When `presented` is true, the first `views`
requests were drawn in insertion order. A surface skip leaves `presented`
false. A subsequent logic-only frame can leave the previous composition
report in place. `additional_views()`, `omitted_views()` and `image_uploads()`
accumulate across completed compositions. If the callback fails,
`DesktopRunError::WorldPass { error, logic_frame }` carries the original
error and the completed logical report for that exact frame. These counters
do not measure latency or total device memory. The public [headless tests](../../tests/world_views.rs)
exercise pause, picking, animation and replacement without a GPU.

For a single camera following a player, see [camera following](../guides/Movement-and-Collision.md#follow-a-moving-entity).
For a panel shared by every view, draw [one screen HUD](Screen-HUD.md).
