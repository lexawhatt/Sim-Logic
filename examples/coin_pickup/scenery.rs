//! Presentation only. All sprites share one image, including the score digits.
#[path = "pixels.rs"]
mod pixels;

use super::{PlayerAction, Score};
use sim_logic::prelude::*;

pub(super) fn configure(config: &mut AppConfig) {
    config.update_render_limits(|limits| {
        limits
            .with_max_world_sprites(48)
            .with_frame_limits(FrameLimits::new(8, 128, 4096, 1 << 20, 2 << 20, 64))
    });
}

#[derive(Component, Clone, Copy)]
pub(super) enum Picture {
    Fox,
    Coin(usize),
    Firefly(usize),
    Counter,
    Banner,
}

impl Picture {
    // The top 180 rows of the atlas contain the clearing. Animation frames,
    // digits and the win banner occupy the remaining rows.
    fn region(self, phase: usize, points: u32, walking: bool) -> LogicResult<ImageRegion> {
        let (x, y, width, height) = match self {
            Self::Fox => (
                180 + if walking { 28 * (1 + phase % 2) } else { 0 },
                180,
                28,
                28,
            ),
            Self::Coin(index) => (30 * ((phase + index * 2) % 6), 180, 30, 30),
            Self::Firefly(index) => {
                let glow = [0, 1, 2, 3, 2, 1][(phase + index * 5) % 6];
                (264 + 14 * glow, 180, 14, 14)
            }
            Self::Counter => {
                let n = points as usize;
                (48 * (n % 5), 210 + 20 * (n / 5), 48, 20)
            }
            Self::Banner => (
                if points as usize == super::COINS.len() {
                    0
                } else {
                    140
                },
                250,
                136,
                42,
            ),
        };
        Ok(ImageRegion::new(x as u32, y as u32, width, height)?)
    }
}

pub(super) struct Art {
    pub fox: (Picture, WorldSpriteVisual),
    coin: WorldSpriteVisual,
    camera: ActiveCamera2d,
    border: WorldBackground,
    clearing: WorldSpriteVisual,
    decorations: Vec<(Transform2d, Picture, WorldSpriteVisual)>,
}

impl Art {
    pub fn coin(&self, index: usize) -> (Picture, WorldSpriteVisual) {
        (Picture::Coin(index), self.coin)
    }

    pub fn plant(&self, world: &mut WorldBuilder) -> Result<(), WorldBuildError> {
        world.insert_resource(self.border)?;
        world.spawn(self.camera)?;
        world.spawn((Transform2d::default(), self.clearing))?;
        for decoration in &self.decorations {
            world.spawn(*decoration)?;
        }
        Ok(())
    }
}

pub(super) fn load(app: &mut Application<PlayerAction>) -> LogicResult<Art> {
    app.approve_component::<Picture>()?;
    let image = app.register_image_rgba8(320, 292, &pixels::atlas())?;
    let sprite = |region: ImageRegion, order| -> LogicResult<WorldSpriteVisual> {
        // Ten texels per world unit, with the camera centered on the clearing.
        let size = Vec2::new(region.width() as f32, region.height() as f32) / 10.;
        let mut visual = WorldSpriteVisual::new(image, size)?;
        visual.set_source_region(Some(region))?;
        visual.set_order(Layer::DEFAULT, order);
        Ok(visual)
    };

    let mut decorations = Vec::new();
    let mut place = |picture: Picture, x: f32, y: f32, order| -> LogicResult {
        let position = Transform2d::from_xy((x - 160.) / 10., (90. - y) / 10.)?;
        decorations.push((
            position,
            picture,
            sprite(picture.region(0, 0, false)?, order)?,
        ));
        Ok(())
    };
    for (i, (x, y)) in [
        (26., 73.),
        (49., 50.),
        (72., 108.),
        (99., 59.),
        (115., 119.),
        (130., 74.),
        (146., 49.),
        (195., 56.),
        (208., 100.),
        (246., 74.),
        (266., 53.),
        (294., 80.),
        (270., 130.),
        (213., 146.),
        (68., 139.),
        (47., 123.),
        (177., 117.),
        (137., 149.),
    ]
    .into_iter()
    .enumerate()
    {
        place(Picture::Firefly(i), x, y, 1)?;
    }
    place(Picture::Counter, 33., 17., 4)?;
    place(Picture::Banner, 160., 89., 5)?;

    Ok(Art {
        camera: ActiveCamera2d::centered(30.)?,
        border: WorldBackground::new(Color::rgb8(8, 19, 35))?,
        clearing: sprite(ImageRegion::new(0, 0, 320, 180)?, 0)?,
        coin: sprite(Picture::Coin(0).region(0, 0, false)?, 2)?,
        fox: (Picture::Fox, sprite(Picture::Fox.region(0, 0, false)?, 3)?),
        decorations,
    })
}

pub(super) fn animate(
    time: FixedTime,
    score: Res<Score>,
    mut sprites: Query<(&Picture, &Transform2d, &mut WorldSpriteVisual)>,
) -> LogicResult {
    let phase = (time.tick_index() / 7) as usize;
    for (picture, pose, mut sprite) in &mut sprites {
        let step = pose.translation() - pose.previous_translation();
        if matches!(picture, Picture::Fox) && step.x() != 0. {
            sprite.set_flips(step.x() < 0., false);
        }
        let region = picture.region(phase, score.points, step != Vec2::ZERO)?;
        if sprite.source_region() != Some(region) {
            sprite.set_source_region(Some(region))?;
        }
    }
    Ok(())
}
