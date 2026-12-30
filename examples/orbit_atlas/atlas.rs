//! Bake a single straight-alpha sRGB sheet at startup. No per-frame textures.
//! Each sphere uses the depth of its visible hemisphere for lighting and clouds.

pub const WIDTH: usize = 2048;
pub const HEIGHT: usize = 1600;
pub type Region = (usize, usize, usize, usize);
pub const SKY: Region = (0, 0, 1200, 680);
pub const HULL: Region = (1216, 16, 192, 128);
pub const PLUME: Region = (1424, 16, 184, 80);
pub const BEACON: Region = (1620, 16, 72, 72);
pub const SPARK: Region = (1710, 16, 48, 48);
pub const POINT: Region = (1770, 16, 24, 24);
pub const SOLID: Region = (1800, 20, 4, 4);
pub const RADAR: Region = (1216, 176, 256, 256);
pub const EMBLEM: Region = (1480, 176, 100, 100);
pub const TAG: Region = (1590, 176, 384, 56);
pub const FADE: Region = (1490, 300, 28, 160);
pub const MOON: Region = (1540, 300, 144, 144);
pub const RIPPLE: Region = (1700, 300, 300, 300);

pub fn surface(id: usize) -> Region {
    ((id % 4) * 496, 704 + (id / 4) * 296, 480, 288)
}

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

struct Sheet(Vec<u8>);
impl Sheet {
    fn put(&mut self, x: usize, y: usize, color: Rgb, alpha: f32) {
        let i = (x + y * WIDTH) * 4;
        self.0[i..i + 4].copy_from_slice(&[
            color[0] as u8,
            color[1] as u8,
            color[2] as u8,
            (alpha.clamp(0., 1.) * 255.) as u8,
        ]);
    }

    fn paint(&mut self, rect: Region, pixel: impl Fn(f32, f32) -> (Rgb, f32)) {
        let (x, y, width, height) = rect;
        for j in 0..height {
            for i in 0..width {
                let u = i as f32 + 0.5 - width as f32 * 0.5;
                let v = j as f32 + 0.5 - height as f32 * 0.5;
                let (color, alpha) = pixel(u, v);
                self.put(x + i, y + j, color, alpha);
            }
        }
    }

    // Add a star to the opaque background. A few bright ones have diffraction rays.
    fn star(&mut self, x: i32, y: i32, radius: i32, color: Rgb) {
        for v in -radius..=radius {
            for u in -radius..=radius {
                let (a, b) = (x + u, y + v);
                if !(0..1200).contains(&a) || !(0..680).contains(&b) {
                    continue;
                }
                let d = (u * u + v * v) as f32;
                let k = if radius > 3 && (u == 0 || v == 0) {
                    0.33
                } else {
                    0.
                };
                let s = (1. - d.sqrt() / (radius as f32 + 1.)).max(0.);
                let glow = s.powi(4) + s * k;
                let p = (a as usize + WIDTH * b as usize) * 4;
                for (channel, amount) in color.iter().enumerate() {
                    self.0[p + channel] = (self.0[p + channel] as f32 + amount * glow) as u8;
                }
            }
        }
    }
}

fn nebula(sheet: &mut Sheet) {
    // The densest clouds follow a tilted dust lane. Domain warping breaks it
    // into folds, bright ion fronts and dark filaments around the binary star.
    sheet.paint(SKY, |x, y| {
        let (u, v) = (x / 195. + 12.1, y / 174. + 7.);
        let cloud = turbulence(u, v);
        let detail = turbulence(u * 2.7 + 2.1 * cloud, v * 2.7 - cloud * 1.9);
        let fold = turbulence(u * 5.3 - detail * 2.2, v * 4.1 + cloud * 3.1);
        let lane = ((y + x * 0.53 + (cloud - 0.5) * 330. + (detail - 0.5) * 100.) / 132.).abs();
        let density = (-lane * lane).exp();
        let base = mix(rgb(0x03091d), rgb(0x181753), cloud * 0.75);
        let cyan = (x * 0.002 + 0.54 + (cloud - 0.5) * 1.35).clamp(0., 1.);
        let hue = mix(rgb(0xb449db), rgb(0x158dbf), cyan);
        let filament = (1. - ((fold + detail * 0.34) - 0.69).abs() * 6.).max(0.);
        let dust = (detail * 1.45 + fold * 0.7 - 0.52).max(0.);
        let mut c = light(base, hue, (0.21 + density * 0.83) * dust * dust);
        c = light(c, rgb(0x8d98de), filament * density * dust * 0.48);
        let darkness = (0.58 - detail).max(0.) * (1.65 - (fold - 0.5).abs());
        c = shade(c, 1. - darkness * density);
        // Warm sun, cool falloff. Keep the centre free for the player's ship.
        let (sx, sy) = (x + 259., y + 81.);
        let r = sx.hypot(sy);
        c = light(c, rgb(0x954bca), 0.46 * (-r / 127.).exp());
        c = light(c, rgb(0xff8264), 1.52 * (-r / 22.).exp());
        c = light(c, rgb(0xffcc8c), (-sy.abs() / 1.5 - sx.abs() / 58.).exp());
        c = mix(c, rgb(0xfffbde), (11.5 - r).clamp(0., 1.));
        let grain = sample((x + 600.) as i32, (y + 340.) as i32) * 7. - 3.;
        (light(c, [1.; 3], grain), 1.)
    });
    for i in 0..4200 {
        let x = (sample(i, 9) * 1200.) as i32;
        let y = (sample(i, 12) * 680.) as i32;
        let brightness = sample(i, 7).powi(4);
        let color = mix(rgb(0x95baff), rgb(0xffcd9c), sample(i, 8));
        let radius = if i % 223 == 0 {
            5
        } else if brightness > 0.72 {
            1
        } else {
            0
        };
        sheet.star(x, y, radius, shade(color, 0.1 + 0.73 * brightness));
    }
    for i in 0..1400 {
        let x = sample(i, 31) * 1200.;
        let y = 340. - (x - 600.) * 0.48 + (sample(i, 32) + sample(i, 33) - 1.) * 170.;
        sheet.star(
            x as i32,
            y as i32,
            0,
            shade(rgb(0xb1c4ff), sample(i, 34) * 0.65),
        );
    }
}

fn globe(sheet: &mut Sheet, id: usize) {
    // Deep shadow, lit surface, high clouds and the colour of the atmosphere.
    let (dark, mid, bright, rim) = [
        (0x2c1736, 0xd9562c, 0xffdc91, 0xffb765),
        (0x071638, 0x1264af, 0x4ed4f0, 0x68eaff),
        (0x1b2342, 0x667eaf, 0xdee9ff, 0x9eb9ff),
        (0x291247, 0x8f44cb, 0xffb6cf, 0xe9a3ff),
        (0x002447, 0x06859e, 0x76f8bb, 0x45ffdc),
        (0x142247, 0x879acf, 0xe2fbff, 0x8de5ff),
        (0x220b2a, 0xa6282c, 0xffbb3c, 0xff6740),
        (0x341934, 0xaf6745, 0xffdb92, 0xffb982),
        (0x0d2743, 0x117c84, 0xa6db71, 0x5bffe3),
    ][id];
    let (dark, mid, bright, rim) = (rgb(dark), rgb(mid), rgb(bright), rgb(rim));
    let gas = matches!(id, 0 | 3 | 7);
    let ringed = matches!(id, 0 | 4 | 7);
    let angle: f32 = [-0.25, 0.24, -0.4, 0.43, -0.57, 0.2, -0.3, 0.35, -0.5][id];
    let (sin, cos) = angle.sin_cos();
    sheet.paint(surface(id), |x, y| {
        let (u, v) = ((x * cos + y * sin) / 104., (y * cos - x * sin) / 104.);
        let r = u.hypot(v);
        let distance = (r - 1.).abs();
        let edge = (-distance * 16.).exp();
        let mut color = rim;
        let mut alpha = 0.43 * edge + 0.12 * (-distance * 7.).exp();
        let equator = u.hypot(v / 0.286) * 1.07;
        let ring = ringed && (1.18..2.22).contains(&equator);
        if r <= 1. {
            let z = (1. - r * r).sqrt();
            let lighting = (-x * 0.0072 - y * 0.0052 + z * 0.27).clamp(-1., 1.);
            let seed = id as f32 * 17.;
            let weather = turbulence(2.2 * u + seed + z, 2.7 * v + z * 0.4);
            let cracks = turbulence(9. * u + weather * 2.6, 9. * v + seed + z * 1.6);
            let mut surface = if gas {
                let latitude = v + 0.15 * z + (weather - 0.5) * 0.09;
                let storm = ((u + 0.25) * 4.5).hypot((latitude - 0.16) * 13.);
                let band = latitude * 45. + 0.7 * cracks + 2.3 * (-storm * storm).exp();
                let fine = (latitude * 230. + weather * 5. + 3. * cracks).sin();
                let stripes = band.sin() * 0.16 + (band * 0.37).cos() * 0.23 + fine * 0.083;
                let tone = (0.46 + stripes + (cracks - 0.5) * 0.4).clamp(0., 1.);
                let clouds = mix(mid, bright, tone);
                mix(clouds, mid, (1. - storm) * 2.)
            } else {
                let coast = (weather + cracks * 0.31 - 0.65) * 12.;
                let ocean = mix(dark, mid, 0.78 + cracks * 0.28);
                let land = mix(mid, bright, 0.25 + cracks * 0.84);
                let terrain = mix(ocean, land, coast);
                let clouds = turbulence(5. * u + 3. * weather, 9. * v + z * 2. + seed);
                mix(terrain, rgb(0xf7fffd), (clouds - 0.56) * 3.2)
            };
            if ringed && v < 0. && (1.22..2.18).contains(&u.hypot((v - 0.2 * z) / 0.32)) {
                surface = shade(surface, 0.76);
            }
            color = mix(dark, surface, (lighting + 0.19) * 1.1);
            color = light(color, bright, (lighting - 0.5).max(0.) * 0.52);
            if id == 6 {
                color = light(
                    color,
                    rgb(0xff611d),
                    (1. - (cracks - 0.54).abs() * 21.).max(0.) * 1.45,
                );
            }
            let backlight = 0.28 + 0.74 * lighting.max(0.);
            color = light(color, rim, edge * backlight);
            color = light(color, rgb(0xf4fcff), (-distance * 79.).exp() * backlight);
            alpha = 1.;
        }
        // The nearer side of the inclined ring is in front of the sphere.
        if ring && (r > 1. || v > 0.) {
            // Average radial samples over a texel. Compression is greatest
            // near the short axis, where unfiltered bands would shimmer.
            let footprint = (0.011 + 0.024 * v.abs() / (0.286 * equator)) / 6.;
            let mut opacity = 0.;
            let mut strength = 0.;
            for i in 0..6 {
                let t = equator + (i as f32 - 2.5) * footprint;
                let bands = 0.64 + 0.21 * (t * 54.).sin() + 0.1 * (t * 172.).cos();
                let coverage = if (1.36..1.74).contains(&t) {
                    0.8 + 0.12 * bands
                } else if (1.22..1.36).contains(&t)
                    || (1.81..1.98).contains(&t)
                    || (2.04..2.18).contains(&t)
                {
                    bands * 0.7
                } else {
                    0.
                };
                opacity += coverage / 6.;
                strength += bands / 6.;
            }
            let lit = mix(bright, rgb(0xffecd4), strength * 0.76);
            let shadow = if u > 0.4 {
                1. - (-v * 4.).clamp(0., 0.55)
            } else {
                1.
            };
            let dust = shade(lit, shadow * (0.61 + 0.54 * strength));
            if r > 1. {
                color = dust;
                alpha = opacity;
            } else {
                color = mix(color, dust, opacity);
            }
        }
        (color, alpha)
    });
}

// Top-down survey corvette. Mirror the airframe, then light the port and
// starboard sides differently so the cockpit reads against a bright planet.
fn spacecraft(sheet: &mut Sheet) {
    sheet.paint(HULL, |x, y| {
        let (u, v) = (x, y.abs());
        let mut c = rgb(0x32daff);
        let mut alpha = (-((u + 65.) / 22.).powi(2) - ((v - 25.) / 15.).powi(2)).exp();
        let mut plate = |points: &[(f32, f32)], paint| {
            let mut inside = false;
            let mut last = points[points.len() - 1];
            for &(a, b) in points {
                let (p, q) = last;
                if (b > v) != (q > v) && u < (p - a) * (v - b) / (q - b) + a {
                    inside = !inside;
                }
                last = (a, b);
            }
            if inside {
                c = rgb(paint);
                alpha = 1.;
            }
        };
        plate(
            &[(-77., 57.), (-56., 11.), (60., 6.), (-5., 40.), (-60., 56.)],
            0x08182b,
        );
        plate(
            &[(-70., 54.), (-42., 18.), (35., 14.), (-12., 38.)],
            0x8496b4,
        );
        plate(
            &[(-70., 54.), (-18., 17.), (39., 13.), (-15., 36.)],
            0xe7f3ff,
        );
        plate(
            &[(-65., 51.), (-15., 27.), (15., 19.), (-12., 32.)],
            0xe4692f,
        );
        plate(
            &[(-53., 39.), (-8., 18.), (11., 16.), (-25., 32.)],
            0x2a4263,
        );
        plate(
            &[(-74., 58.), (-47., 47.), (-29., 46.), (-61., 57.)],
            0x5eefff,
        );
        plate(
            &[(-65., 36.), (-64., 14.), (-6., 8.), (28., 13.), (-19., 35.)],
            0x09203c,
        );
        plate(
            &[(-59., 34.), (-55., 15.), (25., 15.), (-23., 30.)],
            0x50688b,
        );
        plate(
            &[(-46., 29.), (-48., 17.), (8., 15.), (-24., 27.)],
            0xeaf5ff,
        );
        plate(
            &[(-59., 31.), (-52., 31.), (-51., 19.), (-59., 19.)],
            0x7dc0d8,
        );
        plate(
            &[(-74., 29.), (-62., 33.), (-62., 17.), (-74., 21.)],
            0x28eeff,
        );
        plate(
            &[(-70., 27.), (-62., 29.), (-62., 20.), (-70., 22.)],
            0xffffff,
        );
        plate(
            &[(-58., -1.), (-36., 19.), (8., 21.), (61., 13.), (91., -1.)],
            0x0b1b35,
        );
        plate(
            &[(-54., -1.), (-31., 16.), (6., 18.), (60., 11.), (86., -1.)],
            0x93b4cb,
        );
        plate(
            &[(-38., -1.), (-19., 8.), (-12., 16.), (42., 13.), (84., -1.)],
            0xe9f6ff,
        );
        plate(
            &[
                (-26., -1.),
                (-17., 5.),
                (-11., 11.),
                (6., 15.),
                (15., 11.),
                (11., -1.),
            ],
            0xf3722d,
        );
        plate(&[(1., -1.), (14., 13.), (37., 9.), (56., -1.)], 0x11304d);
        plate(&[(9., -1.), (17., 9.), (36., 6.), (50., -1.)], 0x0a91bf);
        plate(&[(12., -1.), (20., 4.), (32., 3.), (45., -1.)], 0x85ebf7);
        plate(&[(50., -1.), (59., 7.), (84., -1.)], 0xffb654);
        plate(
            &[(-55., -1.), (-46., 9.), (-27., 9.), (-18., -1.)],
            0x284363,
        );
        plate(
            &[(-56., -1.), (-55., 6.), (-45., 6.), (-40., -1.)],
            0x63edff,
        );
        if y > 0. {
            c = shade(c, 0.76);
        }
        (c, alpha)
    });
    sheet.paint(PLUME, |x, y| {
        let f = ((x + 92.) / 184.).clamp(0., 1.);
        let spread = y.abs() / (2. + 9. * f);
        let heat = f.powf(1.6) * (-spread * spread).exp();
        let haze = 0.5 * f * (-spread * 0.8).exp();
        (
            mix(rgb(0x1381ff), rgb(0xe5ffff), heat * 1.7),
            heat * 2.9 + haze,
        )
    });
}

fn instruments(sheet: &mut Sheet) {
    let white = [255.; 3];
    sheet.paint(SOLID, |_, _| (white, 1.));
    sheet.paint(POINT, |x, y| (white, 10.5 - x.hypot(y)));
    sheet.paint(SPARK, |x, y| {
        let r = x.hypot(y);
        let flare = (-(x * y).abs() * 0.6 - r * 0.19).exp();
        (white, 0.44 * (-r * 0.22).exp() + flare + 1.5 - r.min(1.5))
    });
    sheet.paint(BEACON, |x, y| {
        let chevron = x + y.abs() * 0.94;
        let edge = (y.abs() - 28.).max(chevron - 26.).max(3. - chevron);
        let shadow = edge < 4.;
        if edge <= 0. {
            (white, 1.)
        } else {
            (rgb(0x06142b), if shadow { 0.7 } else { 0. })
        }
    });
    sheet.paint(FADE, |_, y| {
        (rgb(0x030919), 0.99 * ((80. - y) / 160.).powf(1.13))
    });
    sheet.paint(TAG, |x, y| {
        let r = (x.abs() - 164.).max(0.).hypot(y);
        (rgb(0x071023), 0.86 * (27. - r).clamp(0., 1.))
    });
    sheet.paint(EMBLEM, |x, y| {
        let u = 0.9 * x - 0.436 * y;
        let v = 0.9 * y + 0.436 * x;
        let line = (u.hypot(3.5 * v) - 49.).abs();
        let disc = x.hypot(y);
        let star = x.abs().sqrt() + y.abs().sqrt() < 5.3;
        let ring = (disc - 34.).abs() < 2.3 && (v.abs() > 14. || u < 0.);
        if star {
            (rgb(0xffdc8c), 1.)
        } else {
            (
                rgb(0x67ecf7),
                if ring || line < 3. && (disc > 34. || v > 0.) {
                    1.
                } else {
                    0.
                },
            )
        }
    });
    sheet.paint(RADAR, |x, y| {
        let r = x.hypot(y);
        let axis = x.abs().min(y.abs()) < 0.8;
        let tick = (y.atan2(x) * 16.).sin().abs() < 0.15 && r > 105.;
        if r > 120. {
            return (white, 0.);
        }
        if (r - 117.).abs() < 1.4 || tick {
            return (rgb(0x84dcec), 0.62);
        }
        if (r - 77.).abs() < 0.9 || (r - 37.).abs() < 0.9 || axis {
            return (rgb(0x4989a3), 0.48);
        }
        (rgb(0x071327), 0.82)
    });
    sheet.paint(RIPPLE, |x, y| {
        let angle = y.atan2(x);
        let r = x.hypot(y);
        let arc = (angle * 4.).cos() > -0.42;
        let dash = (angle * 48.).cos() > 0.8;
        let opacity = if arc {
            0.8
        } else if dash {
            0.6
        } else {
            0.
        };
        (white, opacity * (2.3 - (r - 144.).abs()).clamp(0., 1.))
    });
    sheet.paint(MOON, |x, y| {
        let r = x.hypot(y) / 62.;
        if r > 1. {
            return (rgb(0x74bded), 0.33 * (-28. * (r - 1.)).exp());
        }
        let z = (1. - r * r).sqrt();
        let terrain = turbulence(x / 11., y / 11.);
        let light = (-x * 0.014 - y * 0.007 + z * 0.27).clamp(0., 1.);
        let c = mix(rgb(0x1b1834), rgb(0xefe6d5), light * (0.42 + terrain));
        (c, 1.)
    });
}

pub fn pixels() -> Vec<u8> {
    let mut sheet = Sheet(vec![0; WIDTH * HEIGHT * 4]);
    nebula(&mut sheet);
    for id in 0..super::game::TOTAL {
        globe(&mut sheet, id);
    }
    spacecraft(&mut sheet);
    instruments(&mut sheet);
    sheet.0
}
