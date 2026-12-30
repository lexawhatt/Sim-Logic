//! Decorative shapes only. The wall and player colliders live in game.rs.
//! Layers below zero are under the walls. The traveler sits on layer 100.
use super::{Block, Player, PlayerAction, Round};
use sim_logic::prelude::*;
use std::f32::consts::TAU;

#[derive(Component, Clone, Copy)]
struct FaceDetail(Vec2);

#[derive(Component, Clone, Copy)]
struct VictoryStroke(Vec2);

fn follow_player(
    player: Single<&Transform2d, With<Player>>,
    mut details: Query<(&FaceDetail, &mut Transform2d), Without<Player>>,
) -> LogicResult {
    // Match both endpoints, including the instant jump back to the start.
    for (detail, mut pose) in details.iter_mut() {
        pose.teleport(player.previous_translation() + detail.0)?;
        pose.set_translation(player.translation() + detail.0)?;
    }
    Ok(())
}

fn show_victory(
    round: Res<Round>,
    mut strokes: Query<(&VictoryStroke, &mut LineVisual)>,
) -> LogicResult {
    for (stroke, mut line) in strokes.iter_mut() {
        // A line with zero length is omitted during extraction.
        line.set_vector(if round.won { stroke.0 } else { Vec2::ZERO })?;
    }
    Ok(())
}

#[derive(Default)]
pub(super) struct Artwork {
    disks: Vec<(Transform2d, CircleVisual)>,
    tiles: Vec<(Transform2d, RectangleVisual)>,
    face: Vec<(FaceDetail, Transform2d, CircleVisual)>,
    burst: Vec<(VictoryStroke, Transform2d, LineVisual)>,
}

pub(super) fn courtyard(
    app: &mut Application<PlayerAction>,
    start: Vec2,
    sun: Vec2,
    walls: &[Block],
) -> LogicResult<Artwork> {
    app.approve_components::<(FaceDetail, VictoryStroke)>()?;
    app.add_fallible_fixed_system(follow_player);
    app.add_fallible_fixed_system(show_victory);

    let mut art = Artwork::default();
    art.island()?;
    for &wall in walls {
        art.coping(wall)?;
    }
    for side in [-1.0, 1.0] {
        for y in [-6.0, 6.0] {
            art.orange_tree(Vec2::new(11.0 * side, y), 1.0)?;
        }
        art.orange_tree(Vec2::new(9.65 * side, 0.1), 0.72)?;
        art.orange_tree(Vec2::new(5.6 * side, 2.28), 0.62)?;
    }
    art.orange_tree(Vec2::new(0.0, -2.7), 0.62)?;
    art.traveler(start)?;
    art.sun(sun)?;
    Ok(art)
}

fn color(rgb: u32) -> Color {
    let [_, r, g, b] = rgb.to_be_bytes();
    Color::rgb8(r, g, b)
}

fn spoke(index: i32, count: i32) -> Vec2 {
    let angle = TAU * index as f32 / count as f32;
    Vec2::new(angle.cos(), angle.sin())
}

impl Artwork {
    pub(super) fn spawn(&self, world: &mut WorldBuilder) -> Result<(), WorldBuildError> {
        for &disk in &self.disks {
            world.spawn(disk)?;
        }
        for &tile in &self.tiles {
            world.spawn(tile)?;
        }
        for &detail in &self.face {
            world.spawn(detail)?;
        }
        for &line in &self.burst {
            world.spawn(line)?;
        }
        Ok(())
    }

    fn disk(&mut self, layer: i32, center: Vec2, radius: f32, rgb: u32) -> LogicResult {
        let mut circle = CircleVisual::new(radius, color(rgb))?;
        circle.set_layer(Layer::new(layer));
        self.disks.push((Transform2d::new(center)?, circle));
        Ok(())
    }

    fn tile(&mut self, layer: i32, center: Vec2, size: Vec2, radius: f32, rgb: u32) -> LogicResult {
        let mut tile = RectangleVisual::rounded(size, color(rgb), radius)?;
        tile.set_layer(Layer::new(layer));
        self.tiles.push((Transform2d::new(center)?, tile));
        Ok(())
    }

    fn island(&mut self) -> LogicResult {
        // Broken reflections on the water around the terrace.
        for i in 0..124 {
            let x = ((i * 79) % 263) as f32 * 0.1 - 13.1;
            let y = ((i * 107) % 149) as f32 * 0.1 - 7.4;
            let edge = if i % 2 == 0 {
                Vec2::new(x, y.signum() * (6.6 + y.abs() * 0.11))
            } else {
                Vec2::new(x.signum() * (11.6 + x.abs() * 0.13), y)
            };
            let width = 0.2 + (i % 7) as f32 * 0.11;
            let tint = [0x36aab0, 0x126d86, 0x74d9c6][i % 3];
            self.tile(-90, edge, Vec2::new(width, 0.07), 0.04, tint)?;
        }
        for (layer, x, y, w, h, rgb) in [
            (-80, 0.24, -0.47, 23.5, 13.25, 0x155271),
            (-79, 0.0, -0.28, 23.22, 13.2, 0x743449),
            (-78, 0.0, 0.0, 23.22, 13.2, 0xffb477),
            (-77, 0.0, 0.0, 22.5, 12.6, 0xe7a372),
        ] {
            self.tile(layer, Vec2::new(x, y), Vec2::new(w, h), 0.34, rgb)?;
        }
        // Tiny variations in the glaze break up the floor grid.
        let glaze = [
            0xffd598, 0xffdba5, 0xffd8a1, 0xffcf95, 0xffdba5, 0xffd69b, 0xffdba5,
        ];
        for row in 0..12 {
            for column in 0..22 {
                let center = Vec2::new(column as f32 - 10.5, row as f32 - 5.5);
                let tint = glaze[(row * 17 + column * 5 + row * column) % glaze.len()];
                self.tile(-70, center, Vec2::splat(0.966), 0.06, tint)?;
                if (column + row) % 3 == 0 {
                    self.disk(-69, center + Vec2::new(0.32, -0.32), 0.035, 0xe9ad78)?;
                }
            }
        }
        // Three mosaic rosettes mark the gaps between the walls.
        for (x, y) in [(-5.6, 4.2), (0.0, -4.4), (5.6, 4.2)] {
            let center = Vec2::new(x, y);
            self.disk(-60, center, 0.83, 0xeb9d69)?;
            self.disk(-59, center, 0.76, 0xffebba)?;
            for i in 0..8 {
                self.disk(-58, center + spoke(i, 8) * 0.46, 0.17, 0xe89362)?;
            }
            self.disk(-57, center, 0.23, 0xdf7551)?;
        }
        Ok(())
    }

    fn coping(&mut self, (x, y, w, h): Block) -> LogicResult {
        let center = Vec2::new(x, y);
        let size = Vec2::new(w, h);
        // A low sun from the upper left. The red wall itself is on layer 0.
        let shadow = center + Vec2::new(0.28, -0.43);
        self.tile(-40, shadow, size, 0.11, 0xc27663)?;
        self.tile(-39, center - Vec2::Y * 0.17, size, 0.09, 0x843a46)?;
        let axis = if w > h { Vec2::X } else { Vec2::Y };
        let count = w.max(h).round() as i32;
        let span = w.max(h) / count as f32;
        let cap = if w > h {
            Vec2::new(span, h)
        } else {
            Vec2::new(w, span)
        };
        for i in 0..count {
            let offset = (i as f32 + 0.5) * span - w.max(h) * 0.5;
            let at = center + axis * offset;
            let tint = [0xf47e50, 0xe96b48, 0xfa8853][i as usize % 3];
            self.tile(
                1,
                at + Vec2::Y * 0.07,
                cap - Vec2::new(0.06, 0.16),
                0.08,
                0xffb163,
            )?;
            self.tile(
                2,
                at + Vec2::new(0.02, 0.02),
                cap - Vec2::new(0.11, 0.25),
                0.07,
                tint,
            )?;
        }
        Ok(())
    }

    fn orange_tree(&mut self, at: Vec2, size: f32) -> LogicResult {
        for (layer, x, y, radius, rgb) in [
            (10, 0.18, -0.2, 0.86, 0x713449),
            (11, 0.0, 0.0, 0.85, 0x194958),
            (12, -0.43, -0.13, 0.51, 0x167069),
            (12, 0.46, 0.08, 0.45, 0x167069),
            (13, 0.0, -0.24, 0.51, 0x208363),
            (13, -0.08, 0.44, 0.53, 0x208363),
            (14, -0.35, 0.19, 0.48, 0x4bb66c),
            (14, 0.27, 0.33, 0.37, 0x4bb66c),
            (15, -0.31, 0.44, 0.28, 0x91d763),
        ] {
            self.disk(layer, at + Vec2::new(x, y) * size, radius * size, rgb)?;
        }
        for (x, y) in [(-0.45, 0.04), (0.22, 0.46), (0.23, -0.27)] {
            let fruit = at + Vec2::new(x, y) * size;
            self.disk(16, fruit - Vec2::Y * 0.06 * size, 0.17 * size, 0xa54b36)?;
            self.disk(17, fruit, 0.16 * size, 0xff922e)?;
            self.disk(
                18,
                fruit + Vec2::new(-0.04, 0.06) * size,
                0.075 * size,
                0xffde64,
            )?;
        }
        Ok(())
    }

    fn traveler(&mut self, start: Vec2) -> LogicResult {
        // A blue-and-ivory launch tile stays behind when the player moves.
        for (layer, radius, rgb) in [
            (-30, 0.95, 0x90505a),
            (-29, 0.88, 0xfff3ce),
            (-28, 0.78, 0x306099),
            (-27, 0.7, 0x68e1d1),
        ] {
            self.disk(layer, start, radius, rgb)?;
        }
        for (layer, x, y, radius, rgb) in [
            (90, 0.05, -0.11, 0.49, 0x543557),
            (101, 0.0, 0.05, 0.42, 0x1672ed),
            (102, -0.11, 0.17, 0.27, 0x42c9ff),
            (103, 0.04, -0.04, 0.31, 0xfff8ed),
            (104, -0.05, -0.01, 0.065, 0x17255a),
            (104, 0.18, -0.01, 0.065, 0x17255a),
            (104, -0.2, 0.31, 0.07, 0xffffff),
        ] {
            let offset = Vec2::new(x, y);
            let mut disk = CircleVisual::new(radius, color(rgb))?;
            disk.set_layer(Layer::new(layer));
            self.face
                .push((FaceDetail(offset), Transform2d::new(start + offset)?, disk));
        }
        Ok(())
    }

    fn sun(&mut self, sun: Vec2) -> LogicResult {
        for (layer, radius, rgb) in [
            (-30, 1.28, 0xb55338),
            (-29, 1.2, 0xfff6c6),
            (-28, 1.12, 0x86384c),
            (-27, 1.02, 0x542651),
            (-22, 0.53, 0xff9825),
            (-21, 0.45, 0xffdd42),
            (-20, 0.32, 0xfff6be),
        ] {
            self.disk(layer, sun, radius, rgb)?;
        }
        for i in 0..12 {
            let ray = spoke(i, 12);
            self.disk(-25, sun + ray * 0.72, 0.135, 0xffc12f)?;
            self.disk(-24, sun + ray * 0.83, 0.08, 0xffea72)?;
            let mut line = LineVisual::new(Vec2::ZERO, 5.0, color(0xfffdf0))?;
            line.set_layer(Layer::new(120));
            self.burst.push((
                VictoryStroke(ray * 0.49),
                Transform2d::new(sun + ray * 1.42)?,
                line,
            ));
        }
        // Draw a high-contrast check over the sun when the player arrives.
        for (x, y, dx, dy) in [(-0.55, 0.0, 0.37, -0.4), (-0.18, -0.4, 0.78, 0.88)] {
            for (layer, width, rgb) in [(121, 15.0, 0x122f52), (122, 8.0, 0x83ffe1)] {
                let mut line = LineVisual::new(Vec2::ZERO, width, color(rgb))?;
                line.set_layer(Layer::new(layer));
                self.burst.push((
                    VictoryStroke(Vec2::new(dx, dy)),
                    Transform2d::new(sun + Vec2::new(x, y))?,
                    line,
                ));
            }
        }
        Ok(())
    }
}
