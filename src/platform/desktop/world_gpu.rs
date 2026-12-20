//! Shared atlas batches and nonrecursive views of one published 2D snapshot.
use super::super::world_pass::{View, WorldPass, WorldPassReport};
use super::{DesktopImageError as Failure, ResourceCache, ScreenPresentationError};
use crate::{
    ExtractedFrame, assets::ImageAssetId, screen::ImageFilter, sprite::ResolvedWorldSprite,
};
use sim_engine::{
    Camera2d, Color, FrameBudget, FrameComposer, FrameComposerError, FramePassOptions, Image2d,
    ImageError, ImageSampling, ImageTexelRect, Layer, RenderTarget2d, RenderTargetBudget,
    RenderTargetLifecycleError, Scene, TexturedPolygon2d, WgpuRenderer, WorldSprite2d,
    WorldSpriteBatch2d,
};
use std::mem::size_of;

type Atlases = ResourceCache<ImageAssetId, Image2d>;
struct Batch {
    layer: Layer,
    atlas: ImageAssetId,
    sampling: ImageSampling,
    data: WorldSpriteBatch2d,
}
struct Remote {
    target: RenderTarget2d,
    polygon: TexturedPolygon2d,
}
#[derive(Default)]
pub(super) struct Resources {
    primitives: Vec<(Layer, Scene)>,
    batches: Vec<Batch>,
    placements: Vec<WorldSprite2d>,
    remote: Vec<Remote>,
    pub(super) report: WorldPassReport,
}

fn reserve<T>(items: &mut Vec<T>, additional: usize) -> Result<(), FrameComposerError> {
    items
        .try_reserve(additional)
        .map_err(|_| FrameComposerError::AllocationFailed {
            requested_bytes: size_of::<T>().saturating_mul(additional),
        })
}

fn instance(sprite: ResolvedWorldSprite, image: &Image2d) -> Result<WorldSprite2d, ImageError> {
    let visual = sprite.visual();
    let rect = match visual.source_region() {
        None => image.full_rect(),
        Some(r) => ImageTexelRect::new(r.x(), r.y(), r.width(), r.height())?,
    };
    let (x, y) = visual.flips();
    WorldSprite2d::new(
        rect,
        sprite.position(),
        visual.size(),
        visual.pivot(),
        visual.rotation(),
    )?
    .with_flips(x, y)
    .with_tint(visual.tint())
}

pub(super) fn sprite_runs(
    sprites: &[ResolvedWorldSprite],
) -> impl Iterator<Item = &[ResolvedWorldSprite]> {
    sprites.chunk_by(|a, b| {
        let (a, b) = (a.visual(), b.visual());
        a.layer() == b.layer() && a.image() == b.image() && a.filter() == b.filter()
    })
}

impl Resources {
    pub(super) fn active(&self) -> bool {
        !self.batches.is_empty() || !self.remote.is_empty()
    }

    pub(super) fn prepare(
        &mut self,
        renderer: &mut WgpuRenderer,
        frame: &ExtractedFrame,
        atlases: &Atlases,
        pass: Option<&WorldPass>,
        budget: FrameBudget,
        uploads: usize,
    ) -> Result<(), ScreenPresentationError> {
        self.report = WorldPassReport {
            texture_uploads: uploads,
            ..Default::default()
        };
        let views = pass.map_or(&[][..], |p| p.views.as_slice());
        let sprites = frame.resolved_world_sprites();
        let split = !views.is_empty() || !sprites.is_empty();
        self.primitives.clear();
        if split {
            // World extraction only emits depth-zero, unclipped primitives.
            // Stable insertion within each layer preserves mixed primitive order.
            let source = frame.world_scene();
            let scene_budget = source.budget().ok_or(Failure::InvalidDrawPlan)?;
            for commands in source.commands().chunk_by(|a, b| a.layer() == b.layer()) {
                let layer = commands[0].layer();
                let mut scene = Scene::with_budget(Color::TRANSPARENT, scene_budget)
                    .map_err(Failure::WorldGeometry)?;
                for command in commands {
                    scene
                        .try_push_to_layer(layer, command.command().clone())
                        .map_err(Failure::WorldGeometry)?;
                }
                reserve(&mut self.primitives, 1)?;
                self.primitives.push((layer, scene));
            }
        }
        let mut runs = 0;
        for group in sprite_runs(sprites) {
            let visual = group[0].visual();
            let atlas = visual.image();
            let image = atlases.get(atlas).ok_or(Failure::InvalidDrawPlan)?;
            self.placements.clear();
            reserve(&mut self.placements, group.len())?;
            for &sprite in group {
                self.placements
                    .push(instance(sprite, image).map_err(Failure::WorldImage)?);
            }
            let sampling = match visual.filter() {
                ImageFilter::Nearest => ImageSampling::Nearest,
                ImageFilter::Linear => ImageSampling::Linear,
            };
            let bytes = if let Some(batch) = self
                .batches
                .get_mut(runs)
                .filter(|b| b.atlas == atlas && b.data.capacity() == group.len())
            {
                batch.layer = visual.layer();
                batch.sampling = sampling;
                renderer
                    .update_world_sprite_batch(image, &mut batch.data, &self.placements)
                    .map_err(Failure::WorldImage)?
            } else {
                let data = renderer
                    .create_world_sprite_batch(image, &self.placements, group.len())
                    .map_err(Failure::WorldImage)?;
                let bytes = data.buffer_bytes();
                let batch = Batch {
                    atlas,
                    layer: visual.layer(),
                    sampling,
                    data,
                };
                if runs == self.batches.len() {
                    reserve(&mut self.batches, 1)?;
                    self.batches.push(batch);
                } else {
                    self.batches[runs] = batch;
                }
                bytes
            };
            self.report.sprite_upload_bytes = self.report.sprite_upload_bytes.saturating_add(bytes);
            runs += 1;
        }
        self.batches.truncate(runs);
        self.report.sprite_batches = runs;
        let size = renderer.size();
        let limit = pass
            .map_or(0, |p| p.target_limit)
            .min(budget.max_texture_bytes());
        if self.remote.iter().any(|v| v.target.size() != size) {
            self.remote.clear();
        }
        self.remote.truncate(views.len());
        while self
            .remote
            .iter()
            .map(|v| v.target.allocation_bytes())
            .sum::<usize>()
            > limit
        {
            self.remote.pop();
        }
        for (index, view) in views.iter().enumerate() {
            if self.remote.len() == index {
                let remaining = limit - self.report.target_bytes;
                let target = match renderer.create_render_target_with_budget(
                    size.0,
                    size.1,
                    RenderTargetBudget::new(remaining, remaining),
                ) {
                    Ok(target) => target,
                    Err(RenderTargetLifecycleError::BudgetExceeded { .. }) => break,
                    Err(error) => return Err(Failure::ViewTarget(error).into()),
                };
                let polygon = renderer
                    .create_textured_polygon(
                        &view.vertices,
                        Color::WHITE,
                        TexturedPolygon2d::MAX_VERTICES,
                    )
                    .map_err(Failure::WorldImage)?;
                reserve(&mut self.remote, 1)?;
                self.remote.push(Remote { target, polygon });
            } else {
                renderer
                    .update_textured_polygon(
                        &mut self.remote[index].polygon,
                        &view.vertices,
                        Color::WHITE,
                    )
                    .map_err(Failure::WorldImage)?;
            }
            let remote = &self.remote[index];
            let result = (|| -> Result<_, FrameComposerError> {
                let mut offscreen = renderer.begin_frame(frame.background(), budget)?;
                self.draw(&mut offscreen, frame, atlases, view.camera, Some(view))?;
                offscreen.render_to_target(&remote.target)
            })();
            match result {
                Ok(_) => {}
                Err(FrameComposerError::BudgetExceeded { .. }) => break,
                Err(error) => return Err(error.into()),
            }
            self.report.target_bytes += remote.target.allocation_bytes();
            self.report.views += 1;
            self.report.target_size = Some(size);
        }
        self.remote.truncate(self.report.views);
        self.report.omitted_views = views.len() - self.report.views;
        Ok(())
    }

    pub(super) fn omit_views(&mut self) {
        self.remote.clear();
        self.report.omitted_views += self.report.views;
        self.report.views = 0;
        self.report.target_bytes = 0;
        self.report.target_size = None;
    }

    pub(super) fn draw<'a>(
        &'a self,
        composer: &mut FrameComposer<'a>,
        frame: &'a ExtractedFrame,
        atlases: &'a Atlases,
        camera: Camera2d,
        view: Option<&View>,
    ) -> Result<(), FrameComposerError> {
        let mut options = FramePassOptions::new(0);
        if let Some(region) = view.and_then(|v| v.viewport) {
            options = options.with_viewport(region);
        }
        if self.batches.is_empty() && view.is_none() {
            return composer.draw_scene(frame.world_scene(), camera, options);
        }
        let visible = |layer: &Layer| view.is_none_or(|v| v.layers.contains(layer));
        let mut primitives = self.primitives.iter().peekable();
        for batch in &self.batches {
            while let Some((layer, scene)) = primitives.next_if(|(layer, _)| *layer <= batch.layer)
            {
                if visible(layer) {
                    composer.draw_scene(scene, camera, options)?;
                }
            }
            if visible(&batch.layer) {
                let image = atlases
                    .get(batch.atlas)
                    .ok_or(FrameComposerError::InvalidImageRegion)?;
                composer.draw_world_sprite_batch(
                    image,
                    &batch.data,
                    camera,
                    batch.sampling,
                    options,
                )?;
            }
        }
        for (layer, scene) in primitives {
            if visible(layer) {
                composer.draw_scene(scene, camera, options)?;
            }
        }
        Ok(())
    }

    pub(super) fn finish<'a>(
        &'a self,
        composer: &mut FrameComposer<'a>,
        pass: &'a WorldPass,
    ) -> Result<(), FrameComposerError> {
        let options = FramePassOptions::new(0);
        if pass.geometry.command_count() != 0 {
            composer.draw_scene(&pass.geometry, pass.camera, options)?;
        }
        for view in &self.remote {
            composer.draw_render_target_polygon(
                &view.target,
                &view.polygon,
                ImageSampling::Linear,
                options,
            )?;
        }
        Ok(())
    }
}
