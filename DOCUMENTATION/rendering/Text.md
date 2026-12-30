# Screen text

[Documentation](../README.md) / Rendering

Draw a greeting and a live counter from the same font. In the
[development checkout](../Getting-Started.md#use-the-development-branch),
keep the default `desktop` feature and add `text` for windowed labels.

```bash
cargo run --locked --features text --example text_labels
```

Look for `Hello, world!  Привет, мир!` and the changing seconds counter.
Space pauses the counter while the green line keeps moving. Resume
before pressing Enter to change Worlds. Escape exits.

Open [scene.rs](../../examples/text_labels/scene.rs). In `update`, compare
`Label::Counter`, which changes the string, with `Label::Moving`, which
changes only position and tint. Change the latter's `75.0` to `25.0` to
shorten the travel distance without changing the letters.

To display a label, register a font, set [the label limits](#fonts-and-limits)
and spawn a `ScreenTextVisual` with that font and a position. Sim;Engine
**shapes** the string by choosing glyphs and their positions, then rasterizes
those glyphs into pixels for drawing. A valid font can still lack a particular
glyph. The [text entry example](../guides/Text-Entry.md#native-probe) shows
how to keep user input intact while displaying a replacement symbol.

The [example](../../examples/text_labels/main.rs) includes licensed DejaVu
Sans. Supply trusted TTF/OTF bytes for your own application and follow the
font's license. The library does not discover or download a default font.

## A complete headless label

This program reads a font supplied by the caller, prepares a Cyrillic label,
and inspects the extracted result without creating a window or GPU. Run it
with `--no-default-features --features headless-text`. This profile includes
managed labels, shaping, metrics, and extraction without compiling wgpu or winit.
The existing `text` feature includes this CPU path plus Engine's GPU text bridge;
use it with the default desktop feature for native drawing. `text` without
default features still compiles GPU dependencies, as before. Desktop plus only
`headless-text` reports `TextFeatureRequired` when asked to present a
visible label.
For CPU font loading/shaping/rasterization primitives alone, use
`--no-default-features --features fonts`. That separate feature does not
enable labels, desktop hosting or GPU dependencies.

In a sibling application, add `features = ["headless-text"]` to the
[headless dependency](../Getting-Started.md#use-the-development-branch).
Copy this program into `src/main.rs` and run
`cargo run -- ../Sim-Logic/tests/assets/text/DejaVuSans.ttf`. The test checks a
nonzero advance and the exact text. Omitting the font path returns an error.

<!-- run-with: tests/assets/text/DejaVuSans.ttf -->
```rust,no_run
use std::time::Duration;
use sim_logic::prelude::*;

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Action {}

fn main() -> LogicResult {
    let font_path = std::env::args().nth(1).ok_or("pass a trusted TTF/OTF path")?;
    let mut config = AppConfig::default();
    config.set_text_limits(TextLimits::new(1, 8 * 1024 * 1024));
    config.set_render_limits(
        RenderLimits::default()
            .with_max_screen_texts(1)
            .with_max_screen_text_bytes(256)
            .with_max_screen_text_glyphs(64)
            .with_frame_limits(FrameLimits::new(
                2, 64, 64 * 6, 64 * 1024, 4 * 1024 * 1024, 2,
            )),
    );
    let mut app = Application::<Action>::new(config)?;
    let font = app.register_font(std::fs::read(font_path)?, TextSettings::new(24.0)?)?;
    let mut label = ScreenTextVisual::new(
        font,
        "Привет, мир!",
        LogicalScreenPosition::new(400.0, 64.0),
    )?;
    label.set_alignment(TextAlignment::Center)?;
    let camera = ActiveCamera2d::centered(1.0)?;
    let initial = app.register_world("text", move |world| {
        world.spawn(camera)?;
        world.spawn(label.clone())?;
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
    let text = frame.resolved_screen_texts().first().ok_or("label is missing")?;
    assert_eq!(text.text(), "Привет, мир!");
    assert!(text.metrics().advance() > 0.0);
    assert_eq!(runner.text_font_count(), 1);
    Ok(())
}
```

For a desktop application, retain the default feature and use
`app.run(initial)?` instead of the headless driver. The World camera is still
required even when all visible content is in screen coordinates. Text sources
are disabled by default; registering a font does not silently enlarge source
or frame limits.

## Combine image and label budgets

The [combined HUD test](../../tests/combined_budget.rs) places one 1x1 RGBA
image and the labels `AB` and `Я` on one screen. DejaVu Sans produces three
glyphs from these four UTF-8 bytes. To run the test from the repository root,
use `cargo test --locked --no-default-features --features headless-text --test combined_budget`.

Use `update_render_limits` to preserve settings made by another module.
`set_render_limits` replaces the entire value. Calling a `with_...` method
returns a new value, so keep its result.

```rust
use sim_logic::prelude::*;

fn main() {
    let mut config = AppConfig::default();
    config.set_image_asset_limits(ImageAssetLimits::new(1, 1, 1, 4));
    config.update_render_limits(|limits| limits.with_max_screen_images(1));
    config.set_text_limits(TextLimits::new(1, 8 * 1024 * 1024));
    config.update_render_limits(|limits| {
        limits.with_max_screen_texts(2)
            .with_max_screen_text_bytes(4)
            .with_max_screen_text_glyphs(3)
    });
    config.update_render_limits(|limits| {
        limits.with_frame_limits(FrameLimits::new(8, 64, 50_000, 8 << 20, 8 << 20, 64))
    });
    assert_eq!(config.render_limits().max_screen_images(), 1);
    assert_eq!(config.render_limits().max_screen_texts(), 2);
}
```

Reduce just one limit in the working setup. For the font-byte case the test
uses the actual file length as the initial limit.

| Reduced allowance | Stage | Error |
| --- | --- | --- |
| 0 image assets | Registration | `ImageLimitExceeded` |
| 0 texels in either dimension | Registration | `DimensionsExceeded`, requested 1 by 1 |
| 3 pixel bytes | Registration | `PixelByteLimitExceeded` |
| 0 fonts | Registration | `FontLimitExceeded` |
| One byte below the font length | Registration | `FontByteLimitExceeded` |
| 0 screen images | Initial extraction | `ScreenImageLimitExceeded` |
| 1 screen text | Initial extraction | `ScreenTextLimitExceeded` |
| 3 UTF-8 bytes | Initial extraction | `ScreenTextBytesLimitExceeded`, requested 4 |
| 2 glyphs | Initial extraction | `ScreenTextGlyphLimitExceeded`, requested 3 |

### Add a background and admit the composed frame

The [desktop admission test](../../src/platform/desktop/composition_tests.rs)
adds a square-corner rectangle behind the same image and labels. Run
`cargo test --locked --features text --lib combined_hud_distinguishes_geometry_and_composition_limits`.
This checks the desktop calculations before allocating GPU resources.

Allow at least one rectangle and one command in the
[screen scene](Screen-HUD.md#drawing-order-and-limits). The rectangle needs
12 estimated vertices. Lowering the scene allowance to 11 produces
`ScreenScene(BudgetExceeded)` for `TessellatedVertices` during extraction.

With Streaming geometry, an opaque surface and text batching, the empty
World, rectangle, image and two adjacent labels produce four passes. The
labels share one clip, font atlas and draw. This is the exact Logic preflight
for that layout. Lowering any column by one gives a composition
`BudgetExceeded` naming that resource.

| Resource | Required | Rejected limit | Cost |
| --- | ---: | ---: | --- |
| Passes | 4 | 3 | World, rectangle, icon, text |
| Commands | 3 | 2 | The empty World adds no commands |
| Vertices | 36 | 35 | 12 for geometry, 6 for the icon, 18 for three glyphs |
| UploadBytes | 960 | 959 | 12 streaming vertices at 80 bytes each |
| TextureBytes | 4,194,308 | 4,194,307 | One 1024 by 1024 RGBA atlas plus a 4-byte icon |
| DrawCalls | 3 | 2 | Geometry, icon, text |

Keep headroom in the application as shown above. Engine checks additional
work such as uniform uploads during submission. A successful preflight alone
does not prove presentation.

## Coordinates, changes, and ordering

`position` is the label's **baseline anchor**, not its top-left corner. Screen
x increases to the right and y increases downward, in logical pixels. Moving
the World camera does not move the label. Negative/offscreen coordinates are
allowed if their arithmetic remains representable; the renderer clips them.

Alignment uses typographic advance, including trailing spaces. `Left` starts
at the anchor, `Center` places half the advance on each side, and `Right` ends
at the anchor. `baseline_origin()` reports the resulting drawing origin.
Metrics describe the font's advance, ascent, descent, and line spacing, not
exact visible-pixel bounds. A glyph can extend beyond its advance.

Use `set_text`, `set_font`, `set_position`, `set_alignment`, `set_tint`,
`set_layer`, and `set_draw_order_depth` to change a label. Tint starts white and
uses normalized straight-linear RGBA. Invalid text, budgets, or geometry leave
the entire previous visual unchanged. Equal UTF-8 text is a no-op. A clone
shares immutable storage; changing one clone does not change another.

Text joins [panels](Screen-HUD.md) and [images](Screen-Images.md) in the same
screen draw plan. Lower layer/depth draws first; stable entity identity breaks
ties. On the same entity with identical layer and depth, the order is
rectangle, line, circle, open path, image, then text. Other entities still
follow normal entity order.
All screen content follows World content. Disabled entities contribute no
text source. Visibility does not capture input or provide hit testing.

## Reusing shaping state

For several changing labels sharing one font, borrow a shaping session from
that registration. It keeps the parsed shaping face and at most one cached
plan instead of rebuilding them for every label. The session lives with the
caller; it is not a global cache or a self-referencing ECS component.

```rust,no_run
use sim_logic::prelude::*;

fn update_labels(font: &TextFont) -> LogicResult {
    let mut session = font.shaping_session()?;
    let mut label = ScreenTextVisual::new_with_session(
        &mut session,
        "Blocks: 100",
        LogicalScreenPosition::new(20.0, 40.0),
    )?;
    let previous = label.clone();
    label.set_text_with_session(&mut session, "Blocks: 101")?;
    assert_eq!(previous.text(), "Blocks: 100");
    assert_eq!(label.text(), "Blocks: 101");
    session.clear_scratch(); // Existing labels remain valid.
    Ok(())
}
```

`set_text_with_session` checks the exact font registration even when text is
unchanged. The session's size, direction and budgets are fixed by that font.
Failed updates preserve the old label and all published clones. Changed lines
still own new UTF-8/glyph storage: retaining immutable snapshots is not the same
as updating an exclusive Engine `ShapedLine` in place. This helper therefore
does not promise zero allocations for changing labels.

## Fonts and limits

`TextFont` is an opaque application registration, not a filename or save-file
key. Clones share parsed font bytes. Equal registrations remain distinct, and
handles survive World replacement within the issuing Application. Extraction
rejects a handle from another Application. Keeping a handle after application
shutdown retains its shared font bytes until the last clone is dropped.

One registration fixes a logical em size and shaping direction. For another
size of the same face, use `app.register_font_style(&existing_font, settings)`.
It shares the parsed face and source bytes without copying or parsing again,
but creates an independent style/atlas identity. It consumes a registration
slot, not additional source-byte budget. `shares_face_with` checks this sharing;
separately loading identical bytes still creates separate sources.

```rust,no_run
use sim_logic::prelude::*;

fn register_fonts<A: Action>(
    app: &mut Application<A>,
) -> LogicResult<(TextFont, TextFont, TextFont)> {
    let body = app.register_font(
        std::fs::read("assets/IBMPlexSans-Regular.ttf")?, TextSettings::new(18.0)?,
    )?;
    let heading = app.register_font_style(&body, TextSettings::new(28.0)?)?;
    let logo = app.register_font(
        std::fs::read("assets/SpaceGrotesk-Regular.ttf")?, TextSettings::new(48.0)?,
    )?;
    // Pass body, heading, or logo to each ScreenTextVisual::new call.
    Ok((body, heading, logo))
}
```

The names above are caller-supplied assets, not bundled fonts. Use trusted
static TTF/OTF faces; font discovery, variable-axis selection, and fallback
are not implemented. One font per label does not mean one font per application.

`TextSettings` accepts Engine's CPU `FontBudget` and `TextLayoutBudget` in both
profiles. `TextAtlasLimits` / `TextRunLimits` with `with_atlas_limits` configure
the same retained-atlas/run limits without GPU types. With `text`, existing
`with_atlas_budget(sim_engine::TextAtlasBudget)` remains available. CPU run-byte
accounting is checked against the pinned Engine in a parity test; updating
Engine requires keeping that test green. Per-style atlas/run bytes are not
deduplicated merely because styles share a font face.

| Setting | What it bounds |
| --- | --- |
| `TextLimits` | Style registration count and distinct loaded source-font Vec capacities. Defaults: 8 registrations and 32 MiB. |
| `TextSettings::font_budget()` | Source capacity and declared font glyph count for one registration. |
| `TextSettings::layout_budget()` | Each label's UTF-8 bytes and shaped glyph count; raster work per glyph. Defaults: 4096 bytes and 1024 glyphs per label. |
| `TextSettings::atlas_limits()` | Fixed physical atlas dimensions, cached glyph count, and retained run limits. Default atlas: 1024 by 1024 RGBA, 4 MiB CPU plus 4 MiB GPU when realized. |
| `RenderLimits::with_max_screen_texts` | Active extracted text sources, including empty labels. Default: zero. |
| `with_max_screen_text_bytes` / `with_max_screen_text_glyphs` | Aggregate UTF-8 input bytes and shaped glyph work per snapshot. Each placement counts separately. Defaults: zero. |
| `FrameLimits` | Composed sources, commands, vertices, uploads, referenced textures, and draw calls. |

Whitespace keeps logical advance and counts toward conservative glyph work,
even when it produces no visible quad. `retained_text_bytes()` reports actual
UTF-8 plus shaped-glyph capacity as a conservative upper bound on text storage;
use the more precise name `retained_layout_bytes()` for that same measurement.
Unlike the old 0.3 integration, it is not String capacity alone: Engine now owns
the string inside its retained layout and exposes the combined allocation.
The snapshot UTF-8 allowance still counts text length. CPU source bytes, parser
metadata, prepared strings, renderer recovery copies, and GPU storage are
different quantities. These
limits are not a total-process memory or untrusted-font execution guarantee.

The headless snippet's frame budget allows one World source, one text source,
and one default atlas. Add room for other labels, interleaved rectangle runs,
images, and 3D targets. Registering more fonts does not automatically enlarge
referenced texture limits.

## Caching, failures, and DPI

Constructing a label or changing its text/font runs Engine's CPU shaper.
The label now retains the complete `ShapedLine`, including its UTF-8 string,
glyph positions and exact font/style provenance, without a duplicate Logic
string. `shaped_line()` exposes it by immutable reference. Extraction clones
shared prepared values; it does not shape every frame.
Moving, aligning, tinting, and ordering reuse the same text storage. There is
no cache of every string the application has ever displayed.

Desktop presentation keeps a retained Engine run per live visible entity and
an atlas per used font registration. Unchanged lines reuse their buffers;
changed lines use Engine's capacity-preserving `update_from_shaped`. Placement
and tint never rewrite the shared source glyph layout. At display
scale 1.0, `prepare_from_shaped` and `update_from_shaped` borrow the exact line
already prepared by Logic, so GPU preparation does not repeat shaping.

The desktop bridge groups adjacent labels with the same font registration into
Engine glyph batches by default, at most 256 labels per group. It never moves
text across an image, geometry run, different font or hidden label. The
existing painter order and each label's fixed clip remain intact. Adjacent
equal clips share a draw; changing clips can require several draws in a group.

Unchanged groups reuse their exact snapshot without upload. Changing position,
tint or text updates that group's instance buffer; a clip-only change updates
its spans without an instance upload. This trades additional retained snapshot
memory and changed-group uploads for fewer frame items/draws. Deleting or
reordering labels can repartition subsequent groups; it is not a per-glyph
dirty-region updater. Source text runs remain retained separately.

For a paired baseline or the individual-run route, call
`desktop_config.set_text_batching(false)` before `run_desktop`. In that route,
placement/tint stay per-draw values. Both routes use Engine's validated APIs;
grouped snapshots bake placement into glyph destinations, while individual
runs keep a separate placement. Neither bypasses Engine precision errors.
This choice is independent of `set_screen_mode`, which controls geometry.

`DesktopRunReport::last_text_updates()` separates source-run preparation time
from batch-update time. It reports group reuse/creation/update counts, actual
glyphs, clip-span draws and batch upload/retention bytes. These bytes exclude
the original runs, atlases, shared font/layout storage, frame uniforms and
driver allocations. They are not total text memory or GPU timing.

There is one explicit DPI boundary: canonical labels prepare at scale 1.0,
while Engine checks the exact DPI of a prepared line against its atlas. At
other scales the desktop bridge prepares a temporary matching-DPI CPU line
before handing it to the atlas; it never rewrites provenance to bypass the
check. This fallback occurs only on changed text/font or resource rebuild.
Unchanged runs skip it completely. Eliminating this additional shaping at
non-unit DPI would require a separate Engine layout/raster-style contract;
it is not claimed by this integration.

Font registrations bound the number of retained atlases. The frozen active
label limit and each font's run budget bound retained label buffers, including
their reusable capacity. Retention can exceed the current string lengths;
the snapshot UTF-8/glyph allowances do not describe the whole desktop cache.
Each active group additionally retains comparison records and Engine instance
storage. Its glyph ceiling rounds the creation count up to a power of two.
The bridge replaces a changed group when it outgrows that ceiling, or when
the old ceiling exceeds both 64 glyphs and four times the current raster
glyph count. This keeps a long label moving across groups from leaving a
large instance buffer in every slot. Byte limits include all 256 possible
clip spans. Allocation is fallible; old/new resources can overlap during
replacement and GPU retirement. Dropped groups do not retain string history.
Empty strings and `ScreenClip::Empty` allocate no atlas or run. Unused atlases may remain for reuse
until DPI/device invalidation or application shutdown.

CPU extraction publishes the complete World-plus-screen snapshot only after
validation. A rejected candidate or failed extraction does not publish a
partial text overlay. Rasterization and GPU preparation can still fail after
CPU validation: for example, a glyph may not fit the atlas at the current DPI.
The desktop runner returns a contextual text preparation error and presents
no partially composed frame. Earlier cache warming or successful individual
run/batch uploads are not rolled back. This is not a recoverable UI error dialogue.

Changing DPI rebuilds desktop text resources for the new physical glyph size;
logical metrics and canonical application state do not change. Renderer
replacement invalidates GPU caches and rebuilds from retained CPU sources.
Old DPI variants and retired entity runs do not accumulate. The fixed atlas
does not grow or evict glyphs automatically; atlas exhaustion is an explicit
Engine error. Reused CPU layout is not a claim that every GPU frame allocates
zero memory.

## Current boundaries

This is single-line, single-font text. Engine supplies kerning, ligatures,
combining offsets, and one directional shaping run. It does not provide
mixed-direction paragraph layout, automatic wrapping, fallback fonts, rich
text, text selection, editing, buttons, or a layout tree. Newlines and control
characters are rejected. Missing glyphs report an error instead of silently
changing fonts. `set_clip(ScreenClip)` adds an independent fixed-screen clip
without reshaping. See [screen clip scopes](Screen-HUD.md#rounded-cards-animated-vectors-and-clips).

See [CPU tests](../../src/text/tests.rs),
[prepared-label/session tests](../../tests/text_preparation.rs), and
[headless runtime tests](../../tests/screen_text.rs) for executable contracts.

The CPU benchmark separates allocation counting from timing:

```bash
cargo bench --no-default-features --features text --bench screen_text
```

It covers 0, 1, 100 and 1000 labels, unchanged text, movement/tint, and changed
strings. This measures frame systems and CPU extraction, not GPU presentation.
The warmed unchanged/movement cases assert zero CPU allocations. Changed text
still allocates during shaping and preparation; it is measured, not exempted
from the result. To compare Engine shaping with Logic label preparation alone:

```bash
cargo bench --no-default-features --features text --bench screen_text -- --shaping-probe
```

## Text on application-owned surfaces

`TextPreparationSession::shape_line` now exposes an owned CPU shaping snapshot,
including UTF-8 cluster offsets, glyph positions and metrics. It is independent
of screen widgets and retains shared immutable font storage. Use
`TextFont::rasterize_glyph(glyph_id, scale)` for linear alpha coverage and physical
baseline bearings. The application can pack those bitmaps into its own image,
convert coverage to straight-alpha RGBA and map it onto a 3D page using the
existing texture/mesh APIs. Page meshes and UV projection remain application code.

`sim_logic::text::layout_surface_text` provides a bounded Latin/Cyrillic page
helper. Select `TextDirection::Ltr` explicitly in `TextSettings`. It wraps at
ASCII spaces and newlines and preserves document byte ranges. Inputs are
limited to 4096 bytes and 128 lines. Oversized words reject instead of clipping.
Candidate shaping has bounded quadratic work; rebuild when the document changes.
This helper does not implement bidi paragraphs, hyphenation or grapheme editing.

Each immutable `SurfaceTextLine` exposes `source()`, `baseline()` and `shaped()`.
`caret_at(document_byte)` and `caret_x(document_byte)` use Engine's exact pen
positions, excluding glyph placement offsets. `selection(document_range)` borrows
whole shaped clusters in visual order without allocating; `selection_bounds`
returns a horizontal pen highlight using the line's typographic top/height.
Empty selections have zero width. Split multiline selections at source ranges.

Only formed-cluster boundaries are insertion points. Ligature and combined-mark
interiors return `SurfaceTextError::Geometry` with Engine's structured error and
the document `source_start`; add that start to the error's line-relative offsets.
Offsets outside the wrapped line reject separately. Reversed selection ranges
reject. No implicit snapping or invented interior carets are used. These are
shaping clusters, not a promise of Unicode grapheme editing behavior.

The borrowed Engine caret/cluster retains its original line, font and style;
its byte offsets are line-relative. `ShapedLine::clusters()`, `caret_at()` and
`selection()` are available through the public `fonts` reexports, including for
single RTL runs prepared with `TextPreparationSession::shape_line`. RTL visual
order differs from logical source order. The page wrapping helper stays LTR;
it does not silently treat an RTL run as a bidi paragraph.

Migration from the initial unpublished dev helper: replace `cluster_origin_x`
with `caret_x`, `cluster_bounds` with `selection_bounds`, and public line fields
with accessors. The approximate glyph-origin implementation has been removed.

Shaped snapshots survive session scratch clearing and GPU recovery. Raster
bitmaps are caller-owned. A caller-owned atlas must key its cache by exact font,
style, glyph and raster scale, cap aggregate pixels and packing metadata, and
invalidate UV mappings when repacked. Account for both old and replacement atlas
storage during transactional updates; per-glyph raster limits do not bound a
whole page cache. No desktop atlas borrowing or GPU atlas snapshot API is implied.
