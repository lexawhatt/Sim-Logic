//! World-space atlas sprites. Pixel storage belongs to the Application.
use crate::{
    assets::ImageAssetId,
    identity::LogicEntity,
    screen::{ImageFilter, ImageRegion, ImageVisualError},
};
use bevy_ecs::prelude::Component;
use sim_engine::{Color, Layer, Vec2};
use std::{error::Error, fmt};

/// Invalid world-space sprite parameters. Rejected edits preserve the visual.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpriteError {
    /// Size must be positive and finite in world units.
    Size,
    /// Normalized pivot must be inside the unit square.
    Pivot,
    /// Counterclockwise angle in radians must be finite.
    Rotation,
    /// Straight linear RGBA must be normalized.
    Tint,
    /// Atlas region must fit the registered image.
    Region,
}
impl fmt::Display for SpriteError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "invalid world sprite {:?}", self)
    }
}
impl Error for SpriteError {}

/// Attach beside a [`crate::visual::Transform2d`]. The interpolated translation
/// locates the pivot. One atlas may be shared across Worlds, views and the HUD.
/// The default is a centered, white, unflipped sprite using the complete image.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct WorldSpriteVisual {
    image: ImageAssetId,
    region: Option<ImageRegion>,
    size: Vec2,
    pivot: Vec2,
    rotation: f32,
    flips: (bool, bool),
    tint: Color,
    filter: ImageFilter,
    layer: Layer,
    order: i32,
}

impl WorldSpriteVisual {
    /// Creates a sprite with a positive world-space extent and nearest sampling.
    pub fn new(image: ImageAssetId, size: Vec2) -> Result<Self, SpriteError> {
        if !size.is_finite() || size.x() <= 0. || size.y() <= 0. {
            return Err(SpriteError::Size);
        }
        Ok(Self {
            image,
            region: None,
            size,
            pivot: Vec2::splat(0.5),
            rotation: 0.,
            flips: (false, false),
            tint: Color::WHITE,
            filter: ImageFilter::Nearest,
            layer: Layer::DEFAULT,
            order: 0,
        })
    }
    /// Shared immutable atlas.
    pub const fn image(self) -> ImageAssetId {
        self.image
    }
    /// Top-left source rectangle in texels. None selects the entire atlas.
    pub const fn source_region(self) -> Option<ImageRegion> {
        self.region
    }
    /// Advances animation without changing texture identity.
    pub fn set_source_region(&mut self, region: Option<ImageRegion>) -> Result<(), SpriteError> {
        if let Some(r) = region {
            r.validate_image(self.image)
                .map_err(|_: ImageVisualError| SpriteError::Region)?;
        }
        self.region = region;
        Ok(())
    }
    /// Width and height in world units.
    pub const fn size(self) -> Vec2 {
        self.size
    }
    /// Normalized pivot relative to the top left.
    pub const fn pivot(self) -> Vec2 {
        self.pivot
    }
    /// Sets the pivot without moving the entity.
    pub fn set_pivot(&mut self, pivot: Vec2) -> Result<(), SpriteError> {
        if !(0.0..=1.0).contains(&pivot.x()) || !(0.0..=1.0).contains(&pivot.y()) {
            return Err(SpriteError::Pivot);
        }
        self.pivot = pivot;
        Ok(())
    }
    /// Counterclockwise radians around the pivot in Y-up space.
    pub const fn rotation(self) -> f32 {
        self.rotation
    }
    /// Changes the angle without moving the pivot.
    pub fn set_rotation(&mut self, angle: f32) -> Result<(), SpriteError> {
        if !angle.is_finite() {
            return Err(SpriteError::Rotation);
        }
        self.rotation = angle;
        Ok(())
    }
    /// Horizontal and vertical texture reflection.
    pub const fn flips(self) -> (bool, bool) {
        self.flips
    }
    /// Reflects texels while keeping geometry unchanged.
    pub fn set_flips(&mut self, horizontal: bool, vertical: bool) {
        self.flips = (horizontal, vertical);
    }
    /// Straight linear multiplier including opacity.
    pub const fn tint(self) -> Color {
        self.tint
    }
    /// Changes straight linear tint and opacity.
    pub fn set_tint(&mut self, color: Color) -> Result<(), SpriteError> {
        if !color.is_normalized() {
            return Err(SpriteError::Tint);
        }
        self.tint = color;
        Ok(())
    }
    /// Sampling for this placement.
    pub const fn filter(self) -> ImageFilter {
        self.filter
    }
    /// Selects texture sampling.
    pub fn set_filter(&mut self, filter: ImageFilter) {
        self.filter = filter;
    }
    /// World layer, shared with primitive filtering.
    pub const fn layer(self) -> Layer {
        self.layer
    }
    /// Within-layer sprite order, lowest first.
    pub const fn order(self) -> i32 {
        self.order
    }
    /// Draws after primitives on this layer, before any higher layer.
    /// Stable entity identity breaks equal sprite orders.
    pub fn set_order(&mut self, layer: Layer, order: i32) {
        self.layer = layer;
        self.order = order;
    }
}

/// One immutable placement shared by every camera in this extraction.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ResolvedWorldSprite {
    pub(crate) source: LogicEntity,
    pub(crate) position: Vec2,
    pub(crate) visual: WorldSpriteVisual,
}
impl ResolvedWorldSprite {
    /// Source entity in the published generation.
    pub const fn source(self) -> LogicEntity {
        self.source
    }
    /// Interpolated pivot position in world units.
    pub const fn position(self) -> Vec2 {
        self.position
    }
    /// Visual parameters at extraction time.
    pub const fn visual(self) -> WorldSpriteVisual {
        self.visual
    }
}
