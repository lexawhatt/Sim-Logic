# Changelog

User-visible changes to Sim;Logic. This project is pre-1.0; minor releases may
contain documented breaking changes.

## 0.4.0 - 2026-12-30

This release uses Sim;Engine 0.7.0 from crates.io. Cargo fetches it for
both the library and the examples. No Engine checkout is required.

- Added ordered fixed input, the last presented camera on mouse edges and
  optional profile replacement with exclusive button capture.
- Added interpolated World atlas sprites and a desktop preparation callback
  for a presentation camera, extra geometry and up to two filtered 2D views.
  See [World views](DOCUMENTATION/rendering/World-Views.md).

### Learning Sim;Logic

- Run [First light](examples/first_light.rs) with a keyboard or [First tick](examples/first_tick.rs)
  without a window. Both listings are checked against the beginner guide.
- [Explore the projects](examples/README.md). Orbital Crossing now supports a
  return trip. Sun Court adds a courtyard and keeps the original open room under
  `--practice`. Firefly Grove tracks nine pickups and supports restart. Motion
  Vectors adds a measured orbit and manual thrust experiments.
- Added [four playable games](examples/README.md#playable-games) with illustrated
  guides and headless tests. Rocket-jump in Rift Surge, dismantle a workshop
  in first person in Breakshift, fly between stars in Orbit Atlas or claim
  land against eleven rivals in Borderlines. Enable `audio` for sound effects.
- Switched the screen text demo and sample labels to English. Font, text
  composition and cursor tests still exercise multibyte input.

### Runtime changes and migration

- Update your dependency to `sim-logic = "0.4.0"`. A `0.3` requirement stays
  on the previous minor version. Remove local Engine patches and use the
  same crates.io source and exact version (`=0.7.0`) for direct Engine imports.
  Refresh your lockfile and check `cargo tree -i sim-engine`.
- Handle new World sprite extraction, desktop image preparation and callback
  error variants in exhaustive matches.
- Use `add_fixed_system_for` and the matching scoped registration methods for
  Systems tied to one World. Missing required Resources now reject a candidate
  before activation. Use `Option<Res<T>>` for optional data and derive
  `Resource` for World state. Duplicate bundle components return a typed error.
- Check frame outcomes, transitions and publication. Use
  `advance_frame_with_snapshot` for a fresh snapshot and `Res<LastTransition>`
  for the latest attempt inside a System. Frame reports and consuming builders
  now warn when discarded. Use `AppConfig::update_render_limits` to preserve
  unrelated limits.
- Interrupted frame delivery cancels stale pointer gestures. Input cancellation
  has reserved space during rebinding. Expired intents cannot consume newer
  presses. `FrameText` is empty in Startup. A poisoned command queue reports
  `StageAlreadyFailed` on subsequent submissions.
- A zero time scale pauses fixed delivery. Fractional nanoseconds carry across
  frames. Continuing after a failed fixed tick no longer replays old motion.
- `Transform2d` accumulates translation in f64 (24 bytes instead of 16 on
  x86-64). Rendering and overlap tests still use f32 coordinates. Tangency is
  symmetric and idle interpolation no longer marks stationary poses changed.
- Fully clipped HUD items need no GPU passes. `ContinueUi` excludes a rejected
  layer before checking the remaining frame budget. Match
  `DesktopRunError::WorldPass { error, logic_frame }` using named fields.
  Account for frame provenance on `DesktopSnapshot` and `WorldPassReport`.
  Include `location` or `..` when matching scoped System diagnostics, including
  `RunnerBuildError::MissingApplicationResource`. Check exhaustive matches on
  setup, component, command and transition errors.

## 0.3.0 - 2026-12-10

Uses published Sim;Engine 0.6.0. Adds opt-in transparent desktop surfaces and
a one-window overlay with explicitly installed KWin rules. Ordinary windows
remain opaque by default.

### Migration from 0.2

- Update the Logic requirement to `0.3.0`; `0.2` does not match this minor release.

- Use the same registry Engine 0.6.0 source for direct Engine dependencies and
  Logic. Engine 0.5 types are not interchangeable with 0.6 types.
- Exhaustive matches must handle `InputEvent::InteractionChanged`,
  `InputCancellationReason::InteractionChanged`, `WindowModeFailure::OverlayManaged`
  and the new desktop error variants. A mode change cancels held input without
  fabricating a native focus-loss event.
- Transparent rendering reserves one extra draw and three vertices, with a
  separate bounded alpha-attachment budget. Existing opaque budgets are unchanged.

### Added

- Creation-time alpha policy, storage limits and selected-alpha diagnostics.
- Display/Menu interaction intent, typed capability/submission/focus snapshots,
  cancellation of gestures/text/capture and explicit named-output failure.
- A bounded external interaction sender that wakes the native loop outside
  Systems, including when presentation is waiting. Shortcut registration stays
  with the application or platform adapter.
- `desktop_overlay`, an ordinary test application with importable KWin rules,
  and `external_commands`, a headless bounded-queue example.

See the [overlay guide](DOCUMENTATION/guides/Desktop-Overlay.md) for exact external
configuration and platform qualification limits.

## 0.2.0 - 2026-11-25

Uses published Sim;Engine 0.5.0. Adds bounded semantic text input, exact text
geometry and two-resolution rendering through the standard desktop host.

### Migration from 0.1

- Update consumer version requirements to `0.2.0`; a `0.1` requirement will not
  match this minor release. Remove development path patches when adopting the
  registry packages.
- Account for the new `InputEvent::Text` marker in exhaustive matches and use
  ordered semantic text events for character input. `BeginFrameRejection::Text`
  and new public desktop error variants also affect exhaustive matches.
- Use the same registry Engine 0.5.0 source identity across direct and Logic-mediated
  Engine dependencies. Engine 0.4 types are not interchangeable with 0.5 types.

### Added and changed

- Add opt-in Base/Detail rendering in the standard desktop host, per-layer
  resolution/effects, cuboid fog participation, transactional targets and recovery.
  Frozen pass/attachment limits, typed ContinueUi feedback, frame provenance and
  per-role GPU diagnostics preserve the existing input and screen composition path.

- Integrate published Sim;Engine 0.5.0 with an exact registry dependency.
  The earlier development path dependency is removed; no Engine checkout is required.
- Add bounded, ordered UTF-8/IME input, logical editor commands, explicit paste
  injection, frame-only delivery and modal keyboard ownership with cancellation.
  InputEvent gains a Text marker; exhaustive consumer matches must account for it.
- Expose managed-font CPU shaping/rasterization and bounded LTR surface layout
  with exact Engine pen carets, cluster-boundary errors and selection spans for application-owned pages.
- Document bounded background IO handoff, generation filtering and shutdown.

## 0.1.0 - 2026-09-26

Initial version, using the official Sim;Engine 0.4.2 release for rendering.

### Added

- A shared headless/desktop application runtime: one active World, ordered
  Startup, FixedUpdate and FrameUpdate Systems, bounded fixed-step catch-up,
  interpolation, pause, time scale and explicit exit requests.
- Approved components, provenance-checked entity handles, typed queries,
  deferred structural Commands, World/Application Resources and stage-local
  events. World factories prepare isolated candidates; replacement requests
  use runtime-issued intents and explicit arbitration.
- Typed keyboard and pointer input, click-time geometry, scrolling, focus-loss
  cancellation, cursor capture and window requests. Headless callers inject
  the same portable input events and inspect extraction without a GPU.
- Opt-in movement, velocity, acceleration and camera-follow helpers, plus
  circle/rectangle overlap queries independent of visual appearance.
- 2D world visuals, screen shapes and open styled paths, images, ordering,
  clipping, pointer buttons and a standalone keyboard-focus helper.
- Optional CPU fonts and headless text preparation, mixed-font labels and
  retained desktop glyph rendering. Exact unchanged screen snapshots and
  geometry runs can reuse CPU/GPU work, with explicit limits and diagnostics.
- A retained 3D bridge for host meshes and attributes, Opaque/Mask/Blend
  materials, lighting, fog, texture revisions, mipmaps, native rasterization,
  scene-owned dynamic updates and device recovery through Sim;Engine.
- Opt-in presentation-budget feedback, renderer timing/update reports,
  single-source audio output and the optional Ferris image helper.
- Small feature examples and larger voxel, territory, shooter and piano
  applications, with headless tests sharing their application setup.

### Documentation and packaging

- Short product README, focused usage guides and a repeatable package check.
- Explicit crate contents and docs.rs feature configuration; private working
  notes, saves, IDE settings and build products are excluded.
- Example entry points grouped under their own directories. Cargo example
  names and launch commands are unchanged.

### Known boundaries

- Sequential Systems, one active World/window, synchronous factories without
  runtime payloads; no general Faulted schedule or Behavior facade.
- No automatic physics, full UI layout system, model importer or audio voice
  manager. Domain rules stay in the consuming application.
- Arbitrary closed styled screen paths remain unsupported by Engine 0.4.2;
  circle and rectangle outlines are supported.
- Transparent 3D objects are sorted, but intersecting surfaces and triangle
  order within a transparent mesh are not solved by that sorting.
- Desktop verification covers Linux/Vulkan. Upstream Windows support is not
  a claim that Sim;Logic's host and examples have been qualified on Windows.
- Reuse counters and workload measurements are not a whole-application
  zero-allocation or universal frame-rate guarantee.
