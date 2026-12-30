//! Optional CPU preparation between successful extraction and desktop presentation.
use crate::{ExtractedFrame, headless::HeadlessRunner, input::Action};
use sim_engine::{Camera2d, Color, Layer, LogicalScreenPosition, LogicalViewport, Vec2};
pub use sim_engine::{ImageVertex2d, LogicalViewportRegion, Scene};
use std::{error::Error, fmt, ops::RangeInclusive};

/// Borrowed for one callback. Both references describe the same active World.
/// There is no mutable runner, renderer, window or present handle here.
pub struct DesktopSnapshot<'a, A: Action> {
    /// Index of the logical frame which published this snapshot.
    pub frame_index: u64,
    /// Canonical components and resources after both update stages.
    pub runner: &'a HeadlessRunner<A>,
    /// Resolved visuals, generation, primary camera and interpolation alpha.
    pub frame: &'a ExtractedFrame,
    /// Top-left logical pixels of the current surface.
    pub viewport: LogicalViewport,
    /// Physical surface dimensions in pixels.
    pub physical_size: (u32, u32),
    /// Physical pixels per logical pixel.
    pub scale_factor: f64,
}

/// Invalid view request. The existing requests remain intact.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ViewError {
    /// At most two secondary views may be submitted per frame.
    Limit,
    /// The inclusive layer range is reversed.
    Layers,
    /// Rectangular viewport must fit inside the logical surface.
    Viewport,
    /// Boundary count or coordinates cannot be represented.
    Boundary,
    /// Could not reserve bounded request storage.
    Allocation,
}
impl fmt::Display for ViewError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "invalid additional view: {:?}", self)
    }
}
impl Error for ViewError {}

pub(super) struct View {
    pub camera: Camera2d,
    pub viewport: Option<LogicalViewportRegion>,
    pub layers: RangeInclusive<Layer>,
    pub vertices: Vec<ImageVertex2d>,
}

/// Per-frame drawing requests. Logic owns the render targets, submission and
/// final present. Additional views render only the original World primitives
/// and sprites, without the game pass, screen UI or 3D layers.
pub struct WorldPass {
    pub(super) camera: Camera2d,
    pub(super) geometry: Scene,
    // Only the active prefix is executable. Inactive slots keep bounded
    // boundary storage between frames, including temporary view omissions.
    slots: Vec<View>,
    active: usize,
    pub(super) target_limit: usize,
    viewport: LogicalViewport,
}

impl WorldPass {
    pub(super) fn new(
        frame: &ExtractedFrame,
        viewport: LogicalViewport,
        previous: Option<Self>,
    ) -> Result<Self, sim_engine::SceneError> {
        let budget = frame
            .world_scene()
            .budget()
            .unwrap_or(crate::render::DEFAULT_WORLD_SCENE_BUDGET);
        Ok(Self {
            camera: frame.camera(),
            geometry: Scene::with_budget(Color::TRANSPARENT, budget)?,
            slots: previous.map(|pass| pass.slots).unwrap_or_default(),
            active: 0,
            target_limit: 64 << 20,
            viewport,
        })
    }
    /// Overrides only this presentation, including the camera reported for
    /// subsequent clicks. Does not modify the active camera or advance time.
    pub fn set_camera(&mut self, camera: Camera2d) {
        self.camera = camera;
    }
    /// Adds game geometry after primary World content and before mapped views
    /// and the HUD. Uses the application's World scene budget.
    pub fn geometry(&mut self) -> &mut Scene {
        &mut self.geometry
    }
    /// Caps total nominal secondary target bytes. Defaults to 64 MiB, also
    /// constrained by the frame texture limit. Excess views are omitted.
    pub fn set_target_limit(&mut self, bytes: usize) {
        self.target_limit = bytes;
    }

    /// Projects into a logical screen region at native pixel density. Camera
    /// projection uses the region's own dimensions. Both layer endpoints count.
    pub fn add_view(
        &mut self,
        camera: Camera2d,
        region: LogicalViewportRegion,
        layers: RangeInclusive<Layer>,
    ) -> Result<(), ViewError> {
        let min = region.origin().to_vec2();
        let max = min + Vec2::new(region.viewport().width(), region.viewport().height());
        if min.x() < 0.
            || min.y() < 0.
            || max.x() > self.viewport.width()
            || max.y() > self.viewport.height()
            || max.x() <= min.x()
            || max.y() <= min.y()
        {
            return Err(ViewError::Viewport);
        }
        let vertex = |x, y| {
            ImageVertex2d::new(
                LogicalScreenPosition::new(x, y),
                Vec2::new(x / self.viewport.width(), y / self.viewport.height()),
            )
            .map_err(|_| ViewError::Boundary)
        };
        self.push(
            camera,
            Some(region),
            layers,
            &[
                vertex(min.x(), min.y())?,
                vertex(max.x(), min.y())?,
                vertex(max.x(), max.y())?,
                vertex(min.x(), max.y())?,
            ],
        )
    }

    /// Maps a full-surface remote camera onto a convex logical-pixel boundary.
    /// UVs address the full target. Engine validates convexity before submission.
    pub fn add_mapped_view(
        &mut self,
        camera: Camera2d,
        layers: RangeInclusive<Layer>,
        vertices: &[ImageVertex2d],
    ) -> Result<(), ViewError> {
        self.push(camera, None, layers, vertices)
    }
    pub(super) fn views(&self) -> &[View] {
        &self.slots[..self.active]
    }

    fn push(
        &mut self,
        camera: Camera2d,
        viewport: Option<LogicalViewportRegion>,
        layers: RangeInclusive<Layer>,
        vertices: &[ImageVertex2d],
    ) -> Result<(), ViewError> {
        if self.active >= 2 {
            return Err(ViewError::Limit);
        }
        if layers.is_empty() {
            return Err(ViewError::Layers);
        }
        if !(3..=sim_engine::TexturedPolygon2d::MAX_VERTICES).contains(&vertices.len()) {
            return Err(ViewError::Boundary);
        }
        if self.active == self.slots.len() {
            self.slots
                .try_reserve_exact(1)
                .map_err(|_| ViewError::Allocation)?;
            self.slots.push(View {
                camera,
                viewport,
                layers: layers.clone(),
                vertices: Vec::new(),
            });
        }
        let slot = &mut self.slots[self.active];
        slot.vertices.clear();
        slot.vertices
            .try_reserve_exact(vertices.len())
            .map_err(|_| ViewError::Allocation)?;
        slot.vertices.extend_from_slice(vertices);
        slot.camera = camera;
        slot.viewport = viewport;
        slot.layers = layers;
        self.active += 1;
        Ok(())
    }
}

pub(super) type Prepare<A> =
    Box<dyn FnMut(DesktopSnapshot<'_, A>, &mut WorldPass) -> crate::LogicResult>;

/// Retained resources and work for the latest completed 2D composition.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct WorldPassReport {
    /// Index of the completed composition's logical frame, absent before the first.
    pub frame_index: Option<u64>,
    /// World which supplied all cameras and sprites for that frame.
    pub generation: Option<crate::identity::WorldGeneration>,
    /// Whether the surface drew this composition. A skipped surface is false.
    pub presented: bool,
    /// Number of submitted World sprite runs for the primary camera.
    pub sprite_batches: usize,
    /// Instance data sent to the renderer, excluding immutable atlas pixels.
    pub sprite_upload_bytes: usize,
    /// Immutable atlas textures newly created this frame, including shared HUD images.
    pub texture_uploads: usize,
    /// Number of secondary targets included in the main composition.
    /// These are always the first `views` requests in insertion order.
    pub views: usize,
    /// Requested secondary views skipped due to a budget limit.
    pub omitted_views: usize,
    /// Nominal retained bytes for secondary targets.
    pub target_bytes: usize,
    /// Physical width and height per active target, or None with no views.
    pub target_size: Option<(u32, u32)>,
}

#[cfg(all(test, target_os = "linux"))]
#[path = "world_pass_gpu.rs"]
pub(super) mod gpu;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::prelude::*;

    #[test]
    fn warmed_view_slots_reuse_boundaries_without_replaying_old_requests() -> LogicResult {
        let mut app = Application::<u8>::new(AppConfig::default())?;
        let camera = ActiveCamera2d::centered(1.0)?;
        let world = app.register_world("camera", move |world| {
            world.spawn(camera)?;
            Ok(())
        })?;
        let runner = app.build_headless(world)?;
        let snapshot = runner.extracted_frame().ok_or("snapshot")?;
        let viewport = LogicalViewport::new(64.0, 64.0)?;
        let region = LogicalViewportRegion::new(LogicalScreenPosition::new(0.0, 0.0), viewport)?;
        let mut pass = WorldPass::new(snapshot, viewport, None)?;
        let other = Camera2d::new(Vec2::splat(4.0), 2.0)?;
        pass.set_camera(other);
        pass.set_target_limit(0);
        pass.geometry()
            .try_line(Vec2::ZERO, Vec2::splat(8.0), 1.0, Color::WHITE)?;
        for _ in 0..2 {
            pass.add_view(other, region, Layer::BACKGROUND..=Layer::FOREGROUND)?;
        }
        assert_eq!(
            pass.add_view(other, region, Layer::DEFAULT..=Layer::DEFAULT),
            Err(ViewError::Limit)
        );
        let addresses = [
            pass.views()[0].vertices.as_ptr(),
            pass.views()[1].vertices.as_ptr(),
        ];
        for count in [0, 1, 2] {
            pass = WorldPass::new(snapshot, viewport, Some(pass))?;
            assert_eq!(pass.camera, snapshot.camera());
            assert_eq!(pass.target_limit, 64 << 20);
            assert_eq!(pass.geometry().command_count(), 0);
            assert!(pass.views().is_empty());
            for _ in 0..count {
                pass.add_view(snapshot.camera(), region, Layer::DEFAULT..=Layer::DEFAULT)?;
            }
            assert_eq!(pass.views().len(), count);
            for (i, view) in pass.views().iter().enumerate() {
                assert_eq!(view.vertices.as_ptr(), addresses[i]);
                assert_eq!(view.camera, snapshot.camera());
                assert_eq!(view.layers, Layer::DEFAULT..=Layer::DEFAULT);
            }
        }
        Ok(())
    }
}
