//! Original longitude-latitude maps. The bodies are stationary, so sunlight
//! and the shadows cast by their rings can be evaluated once in model space.
use super::game::{Body, D3};
use sim_logic::prelude::*;
use std::f32::consts::{PI, TAU};

type Rgb = [f32; 3];
fn rgb(value: u32) -> Rgb {
    let [_, r, g, b] = value.to_be_bytes();
    [r as f32, g as f32, b as f32]
}
fn mix(a: Rgb, b: Rgb, amount: f32) -> Rgb {
    let t = amount.clamp(0., 1.);
    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
    ]
}
fn light(base: Rgb, color: Rgb, strength: f32) -> Rgb {
    [
        base[0] + color[0] * strength,
        base[1] + color[1] * strength,
        base[2] + color[2] * strength,
    ]
}
fn shade(base: Rgb, amount: f32) -> Rgb {
    [base[0] * amount, base[1] * amount, base[2] * amount]
}

// Deterministic lattice noise. Negative coordinates use the same integer grid.
pub fn sample(x: i32, y: i32) -> f32 {
    let v = (x as u32).wrapping_mul(0x9e37_79b9) ^ (y as u32).wrapping_mul(0x85eb_ca6b);
    let v = (v ^ (v >> 16)).wrapping_mul(0x7feb_352d);
    let v = (v ^ (v >> 15)).wrapping_mul(0x846c_a68b);
    ((v ^ (v >> 16)) >> 8) as f32 / 16_777_216.
}

fn noise(x: f32, y: f32) -> f32 {
    let (ix, iy) = (x.floor() as i32, y.floor() as i32);
    let smooth = |t: f32| t * t * (3. - 2. * t);
    let (u, v) = (smooth(x - ix as f32), smooth(y - iy as f32));
    let row = |j| sample(ix, j) * (1. - u) + sample(ix + 1, j) * u;
    row(iy) * (1. - v) + row(iy + 1) * v
}

fn turbulence(mut x: f32, mut y: f32) -> f32 {
    let mut sum = 0.;
    let mut gain = 0.53;
    for _ in 0..5 {
        sum += gain * noise(x, y);
        (x, y) = (x * 1.63 + y * 1.21 + 19.2, y * 1.63 - x * 1.21 - 11.3);
        gain *= 0.5;
    }
    sum
}

fn bytes(c: Rgb, a: f32) -> [u8; 4] {
    [
        c[0] as u8,
        c[1] as u8,
        c[2] as u8,
        (a.clamp(0., 1.) * 255.) as u8,
    ]
}
fn image(w: usize, h: usize, pixels: Vec<u8>) -> LogicResult<TextureVisual3d> {
    let source = TextureAsset3d::rgba8(w as u32, h as u32, pixels, 32 << 20)?;
    Ok(TextureVisual3d::new(source).with_filter(ImageFilter::Linear))
}
fn paint(w: usize, h: usize, texel: impl Fn(f32, f32) -> [u8; 4]) -> Vec<u8> {
    let mut pixels = Vec::with_capacity(w * h * 4);
    for y in 0..h {
        for x in 0..w {
            pixels.extend_from_slice(&texel(
                (x as f32 + 0.5) / w as f32,
                (y as f32 + 0.5) / h as f32,
            ));
        }
    }
    pixels
}

pub fn sky() -> LogicResult<TextureVisual3d> {
    // A dark dust lane traverses a tilted galactic plane. Resolve the clouds
    // on a cheaper grid, then add individual stars at full resolution.
    let w = 3584;
    let h = w / 2;
    let mut pixels = vec![0; w * h * 4];
    for y in (0..h).step_by(2) {
        let (b, a) = (PI * (0.5 - y as f32 / h as f32)).sin_cos();
        for x in (0..w).step_by(2) {
            let (u, v) = (TAU * (x as f32 / w as f32 - 0.5)).sin_cos();
            let plane = b - u * a * 0.53 + 0.115 * v;
            let mut color = rgb(0x02040a);
            if plane.abs() < 0.86 {
                let (s, t) = (u * a * 5.7 + v * 2.3 + 11., b * 5.7 + v * 1.9 + 42.);
                let cloud = turbulence(s, t);
                let ridge = turbulence(3.7 * s + cloud * 2.8, 3.7 * t + cloud);
                let filament = turbulence(11. * s + ridge * 2., 11. * t + ridge * 2.);
                let p = plane + (cloud - 0.5) * 0.35 + (ridge - 0.5) * 0.1;
                let density = (-p * p * 21.).exp();
                let dust = (ridge * 1.2 + cloud * 0.85 + filament * 0.4 - 0.71).max(0.);
                let tone = mix(rgb(0x8a668f), rgb(0x34598e), 0.5 + u * 1.3);
                color = light(color, tone, density * dust * dust * 0.95);
                color = light(
                    color,
                    rgb(0xe7b690),
                    density * (ridge - 0.45).max(0.) * filament,
                );
                color = shade(color, 1. - 0.74 * (-p.abs() * 43.).exp());
            }
            let pixel = bytes(color, 1.);
            for k in [0, 1, w, w + 1] {
                let p = (x + y * w + k) * 4;
                pixels[p..p + 4].copy_from_slice(&pixel);
            }
        }
    }
    for i in 0..67_000 {
        let u = sample(i, 17);
        let v = if i < 35_000 {
            (sample(i, 73) * 2. - 1.).asin() / PI + 0.5
        } else {
            let theta = (u - 0.5) * TAU;
            0.5 - (theta.sin() * 0.53 - 0.115 * theta.cos()).atan() / PI
                + (sample(i, 19) + sample(i, 20) - 1.) * 0.115
        };
        let star = mix(rgb(0x95bdff), rgb(0xffcd99), sample(i, 22));
        let brightness = sample(i, 21).powi(5);
        let size = if i % 503 == 0 {
            6
        } else if i % 17 == 0 {
            2
        } else {
            0
        };
        for dy in -size..=size {
            for dx in -size..=size {
                let x = ((u * w as f32) as i32 + dx).rem_euclid(w as i32);
                let y = (v * h as f32) as i32 + dy;
                if !(0..h as i32).contains(&y) {
                    continue;
                }
                let r = (dx as f32).hypot(dy as f32);
                let power = if size == 6 {
                    1.8 * (-1.3 * r).exp() + 0.15 * (-r * 0.32).exp()
                } else {
                    (0.17 + brightness) * (-r * 1.64).exp()
                };
                let p = (x as usize + y as usize * w) * 4;
                for k in 0..3 {
                    pixels[p + k] = (pixels[p + k] as f32 + star[k] * power) as u8;
                }
            }
        }
    }
    image(w, h, pixels)
}

pub fn tint(id: usize) -> Color {
    let [r, g, b] = match id {
        0 | 10 | 12 => [255, 175, 91],
        1 | 6 | 11 => [159, 161, 186],
        4 | 15 => [255, 214, 155],
        5 => [235, 165, 255],
        9 => [162, 200, 255],
        14 => [255, 128, 73],
        _ => [100, 192, 255],
    };
    Color::rgb8(r, g, b)
}

pub fn body(id: usize, object: Body, sun: D3) -> LogicResult<TextureVisual3d> {
    let w = if id == 0 {
        1536
    } else if object.star {
        1024
    } else {
        768
    };
    let (dark, mid, high) = match id {
        0 => (0x120e19, 0xb2603d, 0xffdfaf),
        2 => (0x030c23, 0x105499, 0x74cdd1),
        3 | 8 => (0x07172c, 0x467b9e, 0xd2f2ff),
        5 => (0x0f1027, 0x684c98, 0xffb4d9),
        7 => (0x001622, 0x056c78, 0x8af9ca),
        10 => (0x140711, 0x641e14, 0xea603d),
        12 => (0x12091a, 0xa9432c, 0xecc48e),
        13 => (0x03091a, 0x155072, 0x9ab96f),
        _ => (0x090913, 0x666168, 0xc7bca8),
    };
    let (dark, mid, high) = (rgb(dark), rgb(mid), rgb(high));
    let texture = paint(w, w / 2, |u, v| {
        let (x, z) = ((u - 0.5) * TAU).sin_cos();
        let (y, radial) = ((0.5 - v) * PI).sin_cos();
        let (x, z) = (x * radial, -z * radial);
        let seed = id as f32 * 9.7;
        let s = x * 3.4 + z * 1.91 + seed;
        let t = y * 3.6 + z * 0.51;
        let weather = turbulence(s, t);
        let fleck = turbulence(s * 6.4 + weather * 1.9, t * 6.7 - weather);
        let detail = turbulence(s * 34. + fleck * 2.2, t * 30. + weather * 4.);
        if object.star {
            let colors = match id {
                9 => (0x6babff, 0xf4feff),
                14 => (0xe4581c, 0xffd659),
                _ => (0xf78a32, 0xfff8e5),
            };
            return bytes(
                mix(
                    rgb(colors.0),
                    rgb(colors.1),
                    fleck * 0.7 + detail * 0.91 - 0.13,
                ),
                1.,
            );
        }
        let light_angle = x * sun.0 as f32 + y * sun.1 as f32 + z * sun.2 as f32;
        let base = if matches!(id, 0 | 5 | 12) {
            let lat = y + (weather - 0.5) * 0.042 + (fleck - 0.5) * 0.023;
            let storm = ((x + 0.23) * 5.).hypot((y + 0.18) * 14.);
            let bands = lat * 55. + 2.3 * (-storm * storm).exp();
            let swirls = 0.5
                + 0.23 * bands.sin()
                + 0.17 * (bands * 0.34).cos()
                + 0.09 * (lat * 231. + detail).sin()
                + 0.08 * (lat * 501. + fleck).cos()
                + 0.25 * (detail - 0.5);
            mix(mix(mid, high, swirls), mid, (1. - storm) * 2.)
        } else if matches!(id, 1 | 6 | 11) {
            let mut rock = mix(
                mid,
                high,
                weather * 1.7 + fleck * 0.65 + detail * 0.9 - 1.16,
            );
            for level in [6., 18., 43.] {
                let a = x * level + 7.4 * z;
                let b = y * level + z * 3.3;
                let seed = sample(a.floor() as i32, b.floor() as i32);
                let r = (a.rem_euclid(1.) - 0.5).hypot(b.rem_euclid(1.) - 0.5);
                let basin = if seed > 0.35 { 0. } else { seed };
                if r < basin {
                    rock = shade(rock, 0.58 + 0.53 * a.rem_euclid(1.));
                } else if r < basin + 0.025 {
                    rock = shade(rock, 1.31);
                }
            }
            rock
        } else {
            let islands = weather + 0.19 * fleck + 0.09 * detail;
            let ground = mix(
                shade(mid, 0.72 + 0.4 * weather),
                high,
                (islands - 0.64) * 13.,
            );
            let clouds = turbulence(x * 7. + z * 2.4 + weather, y * 11. + z * 1.3);
            mix(
                ground,
                rgb(0xf3faff),
                (clouds + fleck * 0.16 + detail * 0.08 - 0.62) * 4.,
            )
        };
        let mut illumination = light_angle.max(0.).sqrt();
        if object.rings && sun.1.abs() > 0.01 {
            let distance = -y / sun.1 as f32;
            let r = (x + distance * sun.0 as f32).hypot(z + distance * sun.2 as f32);
            if distance > 0. && (1.24..2.06).contains(&r) {
                illumination *= if (1.4..1.77).contains(&r) { 0.36 } else { 0.68 };
            }
        }
        let mut color = mix(dark, base, illumination);
        if id == 10 {
            color = light(
                color,
                rgb(0xff711e),
                (1. - (fleck - 0.52).abs() * 24.).max(0.) * 1.4,
            );
        }
        bytes(color, 1.)
    });
    image(w, w / 2, texture)
}

pub fn rings(sun: D3) -> LogicResult<TextureVisual3d> {
    let pixels = paint(1024, 256, |u, v| {
        let r = 1.24 + u * 0.82;
        let (x, z) = (v * TAU).sin_cos();
        let along = (-x * sun.0 as f32 - z * sun.2 as f32) * r;
        let shadow = if along > 0. && r * r - along * along < 1. {
            0.16
        } else {
            1.
        };
        let grain =
            0.5 + 0.23 * (u * 62.).sin() + 0.16 * (u * 230.).sin() + 0.09 * (u * 580.).cos();
        let alpha = if (0.58..0.65).contains(&u) || (0.89..0.92).contains(&u) {
            0.07
        } else if (0.23..0.58).contains(&u) {
            0.91
        } else {
            0.34 + 0.42 * grain
        };
        bytes(
            shade(mix(rgb(0xb68b63), rgb(0xffecd5), grain), shadow),
            alpha,
        )
    });
    Ok(image(1024, 256, pixels)?.with_mipmaps(true))
}

pub fn glow(star: bool) -> LogicResult<TextureVisual3d> {
    let size = 512;
    let pixels = paint(size, size, |u, v| {
        let (x, y) = (2. * u - 1., 2. * v - 1.);
        let r = x.hypot(y);
        let alpha = if star {
            let flare = (-y.abs() * 145. - x.abs() * 3.8).exp() * 0.45;
            1.48 * (-r * 15.).exp() + 0.34 * (-r * 4.8).exp() + flare
        } else {
            let d = (r * 1.25 - 1.).abs();
            0.99 * (-d * 145.).exp() + 0.27 * (-d * 22.).exp()
        };
        falloff(alpha * (1. - r).clamp(0., 0.06) / 0.06)
    });
    image(size, size, pixels)
}

// Split dim emissions between RGB and alpha to preserve twilight gradients
// at the end of the eight-bit transparency range.
fn falloff(intensity: f32) -> [u8; 4] {
    let alpha = intensity.clamp(0., 1.).sqrt();
    bytes([255. * alpha.sqrt(); 3], alpha)
}

pub fn corona() -> LogicResult<TextureVisual3d> {
    let pixels = paint(768, 768, |u, v| {
        let (x, y) = (u * 2. - 1., v * 2. - 1.);
        let r = x.hypot(y);
        if !(0.61..1.).contains(&r) {
            return [0; 4];
        }
        let (a, b) = (x / r, y / r);
        let distance = (r * 1.58 - 1.).max(0.);
        let gas = turbulence(a * 18. + r, b * 18. - r);
        let strands = turbulence(a * 92. + 3. * gas, b * 92. + 4. * r);
        let plume = (gas * strands * 3.9).powi(2);
        falloff(0.84 * (-distance * 46.).exp() + 0.47 * plume * (-distance * 11.).exp())
    });
    image(768, 768, pixels)
}
