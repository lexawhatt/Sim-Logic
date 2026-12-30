# Screen images and immutable assets

[Documentation](../README.md) / Rendering

Draw the same picture five ways without loading five copies. From the
[development checkout](../Getting-Started.md#use-the-development-branch),
run the image board with the default `desktop` feature.

```bash
cargo run --locked --example image_board
```

Move the bottom picture with WASD or arrows. Press Space to stretch its
upper half over the same destination. Enter opens a second World that uses
the same pixels. Escape exits. Compare the first two pictures at the top.
The first has crisp edges and the second uses linear filtering.

In [game.rs](../../examples/image_board/game.rs), `quadrant_pixels` builds
one 8 by 8 RGBA image. In `update_board`, change the crop from
`ImageRegion::new(0, 0, 8, 4)` to `ImageRegion::new(0, 4, 8, 4)`.
Space should now show the blue and yellow lower half. Only the movable copy
changes. The four arguments are left, top, width and height in source pixels.

An **asset** owns the decoded pixels for the lifetime of the Application.
A **visual** names that asset and describes one placement in a World. To
display five copies, register one image and allow five screen images through
`with_max_screen_images(5)`. Registering the pixels alone leaves the placement
limit at zero. [The headless tests](../../tests/screen_images/example.rs)
exercise the same example logic.

Use [a World sprite](World-Views.md#world-space-atlas-placements) instead
when the picture should follow a World position as the camera pans.
For files, decode the pixels in your application before registration. The
optional [Ferris helper](#ferris-easter-egg) decodes only its built-in PNG.

## Rotation and clipping

`set_rotation(radians)` rotates clockwise about the destination rectangle's
center. Position and size always describe the unrotated rectangle; angles are
reduced to `0..TAU`. This uses Engine's existing per-draw camera transform:
source pixels are not recreated, and the World camera remains untouched.

`set_clip(ScreenClip)` clips in fixed logical screen pixels, independently of
rotation or movement. `contains_pointer` inverse-transforms the point and tests
the destination rectangle plus clip; transparent texels do not change hit
geometry. Eligibility and painter-order routing remain caller decisions.
The [interface lab](../../examples/interface_lab/main.rs) exercises this path.

## A complete headless image

Screen-image extraction is disabled by default. Enable its source count and
set the presentation budget explicitly; registering pixels alone does not
change those limits. To add labels to the same HUD, see
[composing render limits](Text.md#combine-image-and-label-budgets).

With defaults disabled, this program registers a two-by-two image, selects
its right column, and checks the extracted result without a window. On
desktop the host prepares the GPU image when it is first needed.

```rust
use std::time::Duration;
use sim_logic::prelude::*;

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Action {}

fn main() -> LogicResult {
    let mut config = AppConfig::default();
    config.set_image_asset_limits(ImageAssetLimits::new(1, 2, 2, 16));
    config.set_render_limits(
        RenderLimits::default()
            .with_max_screen_images(1)
            .with_frame_limits(FrameLimits::new(2, 1, 12, 4096, 16, 1)),
    );
    let mut app = Application::<Action>::new(config)?;
    let pixels = [
        255, 0, 0, 255,   0, 255, 0, 255,
        0, 0, 255, 255,   255, 255, 255, 128,
    ];
    let image = app.register_image_rgba8(2, 2, &pixels)?;
    let camera = ActiveCamera2d::centered(1.0)?;
    let mut visual = ScreenImageVisual::new(
        image,
        LogicalScreenPosition::new(-8.0, 24.0),
        LogicalScreenVector::new(64.0, 128.0),
    )?;
    visual.set_source_region(Some(ImageRegion::new(1, 0, 1, 2)?))?;
    visual.set_tint(Color::rgba(1.0, 1.0, 1.0, 0.75))?;

    let initial = app.register_world("image", move |world| {
        world.spawn(camera)?;
        world.spawn(visual)?;
        Ok(())
    })?;
    let mut runner = app.build_headless(initial)?;
    let viewport = LogicalViewport::new(800.0, 600.0)?;
    let report = match runner.advance_frame(FrameRequest::new(Duration::ZERO, &[], viewport)) {
        FrameOutcome::Advanced(report) => report,
        FrameOutcome::Rejected(error) => return Err(error.into()),
    };
    assert!(report.failure().is_none(), "{:?}", report.failure());
    let frame = runner.extracted_frame().ok_or("snapshot is missing")?;
    let drawn = frame.resolved_screen_images().first().ok_or("image is missing")?;
    assert_eq!(drawn.image(), image);
    assert_eq!(drawn.source_region(), Some(ImageRegion::new(1, 0, 1, 2)?));
    assert_eq!(runner.image_asset_count(), 1);
    assert_eq!(runner.image_asset(image).ok_or("asset is missing")?.pixels(), pixels);
    assert_eq!(runner.components::<Transform2d>().count(), 0);
    Ok(())
}
```

Use the [getting-started dependency setup](../Getting-Started.md) to run this in
a separate project with `default-features = false`. For desktop presentation,
enable the default feature and replace the headless driver with
`app.run(initial)?;`. The camera is still required to validate the World scene,
even when all visible content uses screen coordinates.

The sample's `FrameLimits` allows two sources (the World scene and one image),
one image command/draw, twelve vertices, 4096 upload bytes, and sixteen
referenced texture bytes. These limits describe this tiny example. Add space
for additional content rather than assuming the defaults will grow with it.

## Pixels, ownership, and source regions

`register_image_rgba8(width, height, pixels)` takes exactly
`width * height * 4` bytes. Rows run from top to bottom, and each row runs from
left to right. RGB bytes use sRGB encoding; alpha is straight, so RGB has not
already been multiplied by alpha. The registration copies the slice into
Application-owned storage. Later changes to the caller's buffer have no effect.

Images are immutable after registration. Equal registrations produce distinct
handles; reusing one `ImageAssetId` shares the same asset among visuals and
World factories. Handles belong to their issuing Application and are not file
paths or persistent save identifiers. An enabled visual using another
Application's image fails candidate preparation. A live enabled invalid image
reference causes extraction to keep the last complete World-plus-screen
snapshot. Disabled entities are not inspected; enabling one makes its image
subject to validation on the next extraction.

`ImageRegion::new(x, y, width, height)` selects exact source texels. Its extents
must be positive and its bounds must fit the registered image.
`set_source_region(None)` restores the full image. Changing the source does
not change destination size. `set_image` keeps the current region and rejects
a smaller replacement if that region would no longer fit; the old visual
remains intact on failure.

Sampling defaults to `ImageFilter::Nearest`. Use `set_filter(ImageFilter::Linear)`
to blend neighboring texels while scaling. Tint defaults to white and uses
normalized straight-linear `Color`, multiplying the sampled color. The image
bytes and tint therefore use different RGB encodings intentionally. Invalid
geometry, tint, region, or draw-order depth leaves the previous value intact.

## Placement and ordering

Position is the destination's top-left corner in logical screen pixels, with
x increasing rightward and y downward. Size is a positive logical width and
height. Finite negative and offscreen positions are valid; desktop drawing
clips them while retaining the correct source mapping. World camera motion
does not move the image, and no `Transform2d` is required.

FrameUpdate may change image geometry directly and use `FrameViewport` for
layout during resize or pause, just like [screen panels](Screen-HUD.md).
The visual supplies no automatic hit testing, input capture, or layout tree.
Disabled entities do not contribute extracted images.

Images and rectangles share layer, finite draw-order depth, and stable entity
identity ordering. Lower layer/depth draws first; a rectangle precedes an
image when both belong to the same entity with exactly equal ordering values.
All screen content follows World content. The desktop host preserves mixed
rectangle/image order instead of grouping all images at the end.

Each image placement currently uses one compositor source. Contiguous
rectangle groups between images use their own sources. This is a bounded
image-placement API, not a large sprite or text batching system. Sharing an
asset avoids duplicate image storage but does not combine its placements
into one draw. Applications with no images keep the existing screen-scene path.

## Limits and memory

| Setting | What it bounds |
| --- | --- |
| `ImageAssetLimits` | Registered image count, each image's dimensions, and total retained CPU pixel capacity. |
| `RenderLimits::with_max_screen_images` | Enabled image visuals inspected during extraction; the default is zero. |
| `FrameLimits` | Composed sources, commands, vertices, uploads, referenced texture bytes, and draw calls. |

Default asset limits allow 64 images, each at most 4096 by 4096 texels, with
64 MiB total retained pixel capacity. Zero limits are valid. Registration
checks dimensions, overflow, exact byte length, count, and retained capacity
before publishing a new entry. Registry metadata is separately bounded by
entry count. The caller's spare Vec capacity is not retained or charged.

`HeadlessRunner::image_pixel_bytes()` reports retained registry pixel capacity;
`image_asset_count()` includes registered images that are not currently drawn.
`image_asset(id)` provides read-only dimensions and pixels, or `None` for a
foreign handle.

Desktop preparation retains an additional Engine CPU recovery copy and a GPU
texture for each prepared image. The registry's pixel limit is therefore not
a limit on total process memory or GPU memory. Frame texture accounting covers
the full registered images referenced by that frame, even when a visual draws
only a source region. Scene budgets still apply to their individual scenes.

Mixed ordering retains one aggregate rectangle scene for validation and
separate scenes for its contiguous rectangle runs. Run storage is reused while
the partition lengths stay unchanged. Changed lengths replace old storage,
and a failed composition drops private run storage before retrying. This
keeps historical run peaks from accumulating across changed orders; it does
not promise allocation-free repartitioning or an exact Vec capacity.

The desktop cache reuses unchanged images and is cleared when its renderer is
replaced or recovered; the Application's CPU asset remains available for
preparation again. An upload failure is reported with its source image.
`DesktopRunError::ImagePreparation` includes that error and the completed
logic-frame report. Composition-budget errors remain presentation errors.
Earlier successful cache uploads may remain if a later presentation step
fails, but the host does not present a partially composed frame.

Headless extraction checks CPU state and ordering. Screenshots can show a
particular rendered result; neither a screenshot nor a headless test proves
allocation-free GPU presentation or a frame-rate guarantee.

The [CPU allocation fixture](../../benches/headless_runtime/images.rs) measures
64 images sharing one asset and 128 rectangles in stable mixed order. It
changes positions and colors, checks the result every frame, and requires
zero allocator calls across 100 frames after warm-up. Run it with
`cargo bench --no-default-features --bench headless_runtime -- --images-only`.
This measures the headless path, not uploads, rendering, or changed partitions.

## Ferris Easter egg

Enable the optional `easter-eggs` Cargo feature to use the library's
`draw_crab` helper. It prepares a normal `ScreenImageVisual` with transparent
Ferris artwork; it does not spawn an entity or draw immediately.

The [bounded native test](../internals/Releasing.md#native-acceptance-is-separate)
checks three presented frames and one upload. The interactive program below
keeps running until the window closes.

<!-- features: desktop,easter-eggs -->
```rust,no_run
use sim_logic::prelude::*;

fn main() -> LogicResult {
    let mut config = AppConfig::default();
    config.set_render_limits(
        RenderLimits::default()
            .with_max_screen_images(1)
            .with_frame_limits(FrameLimits::new(2, 1, 6, 4096, 1024 * 1024, 1)),
    );
    let mut app = Application::<u8>::new(config)?;
    let crab = draw_crab(&mut app, LogicalScreenPosition::new(24.0, 24.0), 230.0)?;
    let camera = ActiveCamera2d::centered(1.0)?;
    let initial = app.register_world("ferris", move |world| {
        world.spawn(camera)?;
        world.spawn(crab)?;
        Ok(())
    })?;
    app.run(initial)?;
    Ok(())
}
```

Use the [dependency setup](../Getting-Started.md) with
`features = ["easter-eggs"]` and the default `desktop` feature for this program.
For headless use, disable default features and replace `app.run(initial)?`
with `app.build_headless(initial)?`. The sample budgets one crab, not the
two-by-two image used earlier on this page; additional placements need their
own frame allowance. Image, entity and frame limits never grow automatically.

Call during Application setup. Width must be positive and finite; height
preserves the 460:307 proportions. Sampling is linear; position, tint, layer,
copies and entity visibility use the ordinary image controls described above.
Geometry is checked before image work; failed registration leaves existing
assets intact and does not cache an invalid handle.

The first successful call decodes the embedded 40,445-byte PNG and registers
564,880 pixel bytes. Later calls reuse that Application's handle, even at full
registry capacity, and the asset survives World replacement. The first decode
needs a temporary pixel buffer plus decoder memory before registration copies
the pixels. Desktop copies and total-memory caveats are covered under
[limits and memory](#limits-and-memory). No decoding runs each frame.

With `easter-eggs` disabled, the helper, decoder dependency and embedded image
are absent from the build. No runtime files or downloads are needed.
Ferris artwork is by Karen Rustad Tölva and has a
[CC0 dedication](https://rustacean.net/).
