//! Bake the nautical chart just once. A province changes hands with a tint
//! change on one cropped, transparent image. No per-frame pixel uploads.

use super::super::{
    Action, TOP,
    map::{Atlas, COUNT, HEIGHT, SEA, WIDTH},
};
use sim_logic::prelude::*;

#[derive(Component, Clone, Copy)]
pub struct Region {
    pub id: Option<usize>,
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

pub fn chart(
    app: &mut Application<Action>,
    map: &Atlas,
) -> LogicResult<Vec<(Region, ScreenImageVisual)>> {
    let mut output = Vec::new();
    let mut add =
        |id: Option<usize>, x: usize, y: usize, w: usize, h: usize, pixels: &[u8]| -> LogicResult {
            let image = app.register_image_rgba8(w as u32, h as u32, pixels)?;
            let region = Region {
                id,
                x: x as f32,
                y: TOP + y as f32,
                width: w as f32,
                height: h as f32,
            };
            let mut visual = ScreenImageVisual::new(
                image,
                LogicalScreenPosition::new(region.x, region.y),
                LogicalScreenVector::new(region.width, region.height),
            )?;
            visual.set_layer(Layer::new(if id.is_none() { -2 } else { -1 }));
            output.push((region, visual));
            Ok(())
        };

    let mut bounds = [(WIDTH, HEIGHT, 0, 0); COUNT];
    let mut distance = vec![255_u8; WIDTH * HEIGHT];
    for (p, &id) in map.pixels.iter().enumerate() {
        if id != SEA {
            let (x, y) = (p % WIDTH, p / WIDTH);
            let b = &mut bounds[id as usize];
            *b = (b.0.min(x), b.1.min(y), b.2.max(x), b.3.max(y));
            distance[p] = 0;
        }
    }
    // A forward and backward chamfer sweep approximates distance from shore.
    for p in WIDTH + 1..distance.len() - WIDTH - 1 {
        for (d, cost) in [(1, 3), (WIDTH, 3), (WIDTH + 1, 4), (WIDTH - 1, 4)] {
            distance[p] = distance[p].min(distance[p - d].saturating_add(cost));
        }
    }
    for p in (WIDTH + 1..distance.len() - WIDTH - 1).rev() {
        for (d, cost) in [(1, 3), (WIDTH, 3), (WIDTH + 1, 4), (WIDTH - 1, 4)] {
            distance[p] = distance[p].min(distance[p + d].saturating_add(cost));
        }
    }

    let mut ocean = Vec::with_capacity(WIDTH * HEIGHT * 4);
    for (p, &d) in distance.iter().enumerate() {
        let (x, y) = (p % WIDTH, p / WIDTH);
        let shade = (220 - d.min(220)) / 6 + grain(p) / 32;
        let grid = (x % 70 == 0 || y % 70 == 0) && (x + y) % 7 < 4;
        let contour = matches!(d, 30..=33 | 65..=68 | 115..=117);
        let glow = shade
            + if contour {
                18
            } else if grid {
                13
            } else {
                0
            };
        let color = if d < 7 {
            [247, 224, 172, 255]
        } else {
            [12 + glow / 2, 38 + glow, 55 + glow, 255]
        };
        ocean.extend_from_slice(&color);
    }
    add(None, 0, 0, WIDTH, HEIGHT, &ocean)?;
    for (i, (left, top, right, bottom)) in bounds.into_iter().enumerate() {
        let w = right - left + 1;
        let h = bottom - top + 1;
        let mut pixels = vec![0; w * h * 4];
        for y in top..=bottom {
            for x in left..=right {
                let p = y * WIDTH + x;
                if map.pixels[p] != i as u8 {
                    continue;
                }
                let pixel = 4 * ((y - top) * w + x - left);
                let neighbor = |q| map.pixels[q] != i as u8;
                let tone = if neighbor(p - 1) || neighbor(p - WIDTH) {
                    86
                } else if neighbor(p + 1) || neighbor(p + WIDTH) {
                    147
                } else if neighbor(p - 2) || neighbor(p - WIDTH * 2) {
                    255
                } else {
                    let a = x as f32;
                    let b = y as f32;
                    let ridge =
                        (a / 32.0 + (b / 25.0).sin()).sin() + (b / 18.0 + (a / 23.0).sin()).cos();
                    let contour = if (ridge * 7.0).fract().abs() < 0.08 {
                        10
                    } else {
                        0
                    };
                    (224.0 + ridge * 9.0) as u8 + grain(p) / 20 - contour
                };
                pixels[pixel..pixel + 4].copy_from_slice(&[tone, tone, tone, 255]);
            }
        }
        add(Some(i), left, top, w, h, &pixels)?;
    }
    Ok(output)
}

fn grain(p: usize) -> u8 {
    let value = (p as u32).wrapping_mul(0x9e37_79b1);
    ((value ^ (value >> 13)).wrapping_mul(0x85eb_ca77) >> 24) as u8
}
