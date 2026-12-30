//! The two landscapes and balls are painted once at startup. All positions
//! in the artwork below are texels, with the top left at (0, 0).

use super::{Control, SIZE};
use sim_logic::prelude::*;

#[derive(Clone, Copy)]
pub enum Sky {
    Dusk,
    Afterglow,
}

pub fn limits() -> RenderLimits {
    // Two sprite draws. A 480 x 270 sky and a 256 x 128 ball sheet fit in 1 MiB.
    RenderLimits::default()
        .with_max_world_sprites(2)
        .with_frame_limits(FrameLimits::new(2, 2, 12, 65536, 1 << 20, 2))
}

pub fn sprites(
    app: &mut Application<Control>,
    sky: Sky,
) -> LogicResult<(WorldSpriteVisual, WorldSpriteVisual)> {
    let mut pixels = Vec::with_capacity(480 * 270 * 4);
    for y in 0..270 {
        for x in 0..480 {
            let [r, g, b] = landscape(sky, x, y);
            pixels.extend_from_slice(&[r, g, b, 255]);
        }
    }
    let image = app.register_image_rgba8(480, 270, &pixels)?;
    let mut backdrop = WorldSpriteVisual::new(image, SIZE)?;
    backdrop.set_order(Layer::BACKGROUND, 0);

    pixels.clear();
    for y in -64..64 {
        for paused in [false, true] {
            for x in -64..64 {
                pixels.extend_from_slice(&orb(sky, x, y, paused));
            }
        }
    }
    let sheet = app.register_image_rgba8(256, 128, &pixels)?;
    let mut ball = WorldSpriteVisual::new(sheet, Vec2::splat(4.0))?;
    ball.set_filter(ImageFilter::Linear);
    show_pause(&mut ball, false)?;
    Ok((backdrop, ball))
}

pub fn show_pause(ball: &mut WorldSpriteVisual, paused: bool) -> LogicResult {
    let left = if paused { 128 } else { 0 };
    ball.set_source_region(Some(ImageRegion::new(left, 0, 128, 128)?))?;
    Ok(())
}

type Ink = [u8; 3];

fn mix(a: Ink, b: Ink, amount: f32) -> Ink {
    let t = amount.clamp(0.0, 1.0);
    std::array::from_fn(|i| (f32::from(a[i]) * (1.0 - t) + f32::from(b[i]) * t) as u8)
}

// Repeatable star positions and rock shapes, independent of the frame clock.
fn noise(x: i32, y: i32) -> f32 {
    let seed = (x as u32).wrapping_mul(2654435761) ^ (y as u32).wrapping_mul(2246822519);
    let value = (seed ^ (seed >> 16)).wrapping_mul(3266489917);
    value as f32 / u32::MAX as f32
}

fn landscape(sky: Sky, column: i32, row: i32) -> Ink {
    let (night, middle, horizon, light) = match sky {
        Sky::Dusk => (
            [12, 12, 48],
            [71, 48, 138],
            [252, 125, 175],
            [113, 236, 255],
        ),
        Sky::Afterglow => (
            [34, 14, 52],
            [151, 43, 96],
            [255, 189, 101],
            [255, 206, 106],
        ),
    };
    let x = match sky {
        Sky::Dusk => column,
        Sky::Afterglow => 479 - column,
    };
    let y = row as f32;
    let grain = noise(x, row);
    let mut color = if row < 195 {
        let height = y + 4.0 * grain + 6.0 * (x as f32 * 0.02).sin();
        let mut sky = mix(night, middle, height / 109.0);
        sky = mix(sky, horizon, (height - 109.0) / 86.0);
        if grain > 0.996 && row < 151 {
            sky = mix(sky, [255, 242, 255], noise(row, x));
        }
        for (sx, sy) in [(50, 41), (146, 76), (226, 29), (272, 85), (445, 93)] {
            let dx = (sx - x).abs();
            let dy = (sy - row).abs();
            if (dx == 0 && dy <= 3) || (dy == 0 && dx <= 2) {
                sky = mix(sky, [255; 3], 1.0 - (dx + dy) as f32 * 0.24);
            }
        }
        // A falling star with a tapered trail.
        let tail = x as f32 - 80.0;
        if (0.0..60.0).contains(&tail) {
            let distance = (y + tail * 0.44 - 62.0).abs();
            let fade = 1.0 - tail / 60.0;
            sky = mix(sky, light, fade * (1.0 - distance / 2.0));
            if tail.hypot(y - 62.0) < 1.8 {
                sky = [255; 3];
            }
        }
        planet(sky, x as f32 - 350.0, y - 76.0, horizon)
    } else {
        // Thin horizontal streaks reflect the planet in the lake.
        let wave = noise(x / 7, row);
        let offset = (wave - 0.5) * 88.0 + (y - 195.0) * 1.2;
        let reflection = (x as f32 - 350.0 + offset).abs();
        let water = mix(middle, night, (y - 195.0) / 64.0);
        let glint = (1.0 - reflection / 93.0) * wave;
        mix(water, horizon, glint.max(0.15 * wave))
    };

    // Three depths of stepped cliffs frame a gap in the middle.
    for (i, width, base, rock) in [
        (0, 8, 183.0, mix(middle, horizon, 0.44)),
        (1, 17, 205.0, middle),
        (2, 28, 243.0, night),
    ] {
        let edge = ((x - 240).abs() as f32 / 245.0).powi(2);
        let cell = (x + 23 * i) / width;
        let ledge = noise(cell, i);
        let shoreline = if i == 1 {
            48.0 * (1.0 - 2.0 * edge).max(0.0)
        } else {
            0.0
        };
        let height = base + 16.0 * i as f32 + shoreline
            - edge * (48.0 + ledge * 108.0)
            - ledge * 16.0
            - noise(x / 3, i + 20) * 5.0;
        if y > height && (row < 195 || i > 0) {
            color = if (x + 23 * i) % width < 3 {
                mix(rock, horizon, 0.22)
            } else {
                rock
            };
        }
    }
    // Signal towers with coloured windows on the near shore.
    for (cx, top, width) in [
        (22, 110, 10),
        (62, 131, 6),
        (94, 165, 3),
        (403, 178, 5),
        (444, 138, 8),
    ] {
        let dx = (x - cx).abs();
        if row >= top && dx <= width && row <= 247 {
            color = if dx == width && x < cx {
                middle
            } else if dx < width - 2 && (row - top) % 11 < 2 && row < top + 60 {
                light
            } else {
                night
            };
        }
        if row < top && row >= top - 23 && dx <= (row - top + 23) / 12 {
            color = night;
        }
        if dx + (row - top + 23).abs() <= 1 {
            color = light;
        }
    }
    color
}

fn planet(sky: Ink, x: f32, y: f32, sunset: Ink) -> Ink {
    let distance = (x * x + y * y).sqrt();
    let mut color = mix(sky, sunset, 0.34 * (1.0 - (distance - 58.0) / 24.0));
    if distance < 58.0 {
        let bands = ((y + x * 0.23) * 0.25).sin();
        let shadow = mix(
            [32, 16, 78],
            [113, 48, 150],
            0.52 + y / 122.0 + bands * 0.04,
        );
        let crescent = ((x - 13.0).powi(2) + (y - 8.0).powi(2)).sqrt();
        color = mix(shadow, sunset, (crescent - 49.0) / 14.0);
        color = mix(color, [255, 244, 208], (crescent - 63.0) / 8.0);
        if distance > 56.8 {
            color = mix(color, [255, 237, 206], 0.6);
        }
    }
    // Project a tilted belt of dust. Its far half disappears behind the disk.
    let u = (x * 0.94 - y * 0.34) * 1.07;
    let v = x * 0.34 + y * 0.94;
    let ring = (u * u + (v * 6.0).powi(2)).sqrt();
    if v >= 0.0 || distance >= 58.0 {
        let amount = match ring as i32 {
            78..=89 => 0.5,
            93..=107 => 0.8,
            111..=114 => 0.45,
            _ => 0.0,
        };
        color = mix(color, [255, 223, 204], amount);
    }
    color
}

fn orb(sky: Sky, x: i32, y: i32, paused: bool) -> [u8; 4] {
    let (deep, bright) = match sky {
        Sky::Dusk => ([15, 58, 236], [57, 241, 255]),
        Sky::Afterglow => ([229, 42, 8], [255, 192, 28]),
    };
    let radius = ((x * x + y * y) as f32).sqrt();
    let mut body = mix(deep, bright, 0.48 - (x + 2 * y) as f32 / 86.0);
    let mut alpha = 255;
    if radius > 25.0 {
        body = bright;
        alpha = (155.0 * ((64.0 - radius) / 39.0).max(0.0).powi(3)) as u8;
    } else if radius > 22.5 || (x + 9).pow(2) + (y + 10).pow(2) < 19 {
        body = [237, 255, 255];
    } else if radius > 20.5 {
        body = bright;
    }
    if paused && (3..=8).contains(&x.abs()) && y.abs() <= 10 {
        body = [18, 12, 65];
    }
    [body[0], body[1], body[2], alpha]
}
