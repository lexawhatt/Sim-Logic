//! Optional CPU preparation between successful extraction and desktop presentation.
use crate::{ExtractedFrame, headless::HeadlessRunner, input::Action};
use sim_engine::{Camera2d, Color, Layer, LogicalScreenPosition, LogicalViewport, Vec2};
pub use sim_engine::{ImageVertex2d, LogicalViewportRegion, Scene};
use std::{error::Error, fmt, ops::RangeInclusive};

/// Borrowed for one callback. Both references describe the same active World.
/// There is no mutable runner, renderer, window or present handle here.
pub struct DesktopSnapshot<'a, A: Action> {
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
    pub(super) views: Vec<View>,
    pub(super) target_limit: usize,
    viewport: LogicalViewport,
}

impl WorldPass {
    pub(super) fn new(
        frame: &ExtractedFrame,
        viewport: LogicalViewport,
    ) -> Result<Self, sim_engine::SceneError> {
        let budget = frame
            .world_scene()
            .budget()
            .unwrap_or(crate::render::DEFAULT_WORLD_SCENE_BUDGET);
        Ok(Self {
            camera: frame.camera(),
            geometry: Scene::with_budget(Color::TRANSPARENT, budget)?,
            views: Vec::new(),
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
    fn push(
        &mut self,
        camera: Camera2d,
        viewport: Option<LogicalViewportRegion>,
        layers: RangeInclusive<Layer>,
        vertices: &[ImageVertex2d],
    ) -> Result<(), ViewError> {
        if self.views.len() >= 2 {
            return Err(ViewError::Limit);
        }
        if layers.is_empty() {
            return Err(ViewError::Layers);
        }
        if !(3..=sim_engine::TexturedPolygon2d::MAX_VERTICES).contains(&vertices.len()) {
            return Err(ViewError::Boundary);
        }
        self.views
            .try_reserve(1)
            .map_err(|_| ViewError::Allocation)?;
        let mut boundary = Vec::new();
        boundary
            .try_reserve_exact(vertices.len())
            .map_err(|_| ViewError::Allocation)?;
        boundary.extend_from_slice(vertices);
        self.views.push(View {
            camera,
            viewport,
            layers,
            vertices: boundary,
        });
        Ok(())
    }
}

pub(super) type Prepare<A> =
    Box<dyn FnMut(DesktopSnapshot<'_, A>, &mut WorldPass) -> crate::LogicResult>;

/// Retained resources and work for the latest completed 2D composition.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct WorldPassReport {
    /// Number of submitted World sprite runs for the primary camera.
    pub sprite_batches: usize,
    /// Instance data sent to the renderer, excluding immutable atlas pixels.
    pub sprite_upload_bytes: usize,
    /// Immutable atlas textures newly created this frame, including shared HUD images.
    pub texture_uploads: usize,
    /// Number of secondary targets included in the main composition.
    pub views: usize,
    /// Requested secondary views skipped due to a budget limit.
    pub omitted_views: usize,
    /// Nominal retained bytes for secondary targets.
    pub target_bytes: usize,
    /// Physical width and height per active target, or None with no views.
    pub target_size: Option<(u32, u32)>,
}
