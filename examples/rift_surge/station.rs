//! Static geometry of the foundry. The same pylon centres drive collision.
use super::{
    combat::{BANK, END, GALLERY, HALF, LEDGE, MAX_Z, MIN_Z, PADS, PYLONS, TRENCHES},
    geometry::*,
};
use sim_logic::prelude::*;

pub const RIFT: Point = [-5., 8.45, -14.6];

pub fn foundry() -> LogicResult<MeshAsset3d> {
    let mut s = Shape::default();
    deck(&mut s);
    walls(&mut s);
    galleries(&mut s);
    for p in PYLONS {
        pylon(&mut s, p.x(), p.y());
    }
    horizon(&mut s);
    furnace(&mut s);
    s.finish()
}

// Portal interior, hot rim, rotating turbine index marks and refractory casing.
pub fn iris() -> LogicResult<MeshAsset3d> {
    let mut s = Shape::default();
    let rust = [99, 31, 22];
    let orange = [255, 84, 20];
    let white = [255, 245, 182];
    for (inner, outer, a, b) in [
        (0.01, 1.9, DARK, [11, 12, 18]),
        (1.9, 3.1, [11, 12, 18], rust),
        (3.1, 3.8, rust, [237, 64, 15]),
        (3.8, 4.01, [237, 64, 15], orange),
        (4.01, 4.16, orange, white),
        (4.16, 4.35, white, white),
        (4.35, 4.71, orange, [131, 35, 25]),
        (4.71, 5.8, [87, 47, 23], DARK),
    ] {
        s.ring([0., 0., 0.], [inner, outer], [a, b], 96);
    }
    for i in 0..72 {
        let t = i as f32 / 72.;
        let index = |w: f32| [t, t + w / 72.];
        s.arc([0., 0., 0.01], [4.82, 5.65], [STEEL, DARK], index(0.81));
        if i % 3 == 0 {
            s.arc([0., 0., 0.03], [5.12, 5.56], [orange, GOLD], index(0.27));
        }
        s.arc([0., 0., 0.02], [5.73, 5.79], [GOLD, EMBER], index(0.75));
        if i % 4 == 0 {
            s.arc(
                [0., 0., 0.06],
                [3.92, 6.05],
                [DARK, [128, 57, 17]],
                index(0.7),
            );
        }
        let r = 3.18 + 0.27 * (t * 31.4).sin();
        s.arc([0., 0., 0.04], [r, r + 0.028], [EMBER, GOLD], index(0.8));
        if i % 5 == 0 {
            s.arc([0., 0., 0.04], [1.9, 2.04], [rust, EMBER], index(0.8));
        }
    }
    // A spinning three-arm fracture surrounds a nearly black core.
    for arm in 0..3 {
        for i in 0..88 {
            let t = i as f32 / 88.;
            let r = 1.24 + 2.55 * t;
            let a = t * t * 0.72 + arm as f32 / 3.;
            s.arc(
                [0., 0., 0.08],
                [r, r + 0.12 + 0.13 * t],
                [mix([58, 19, 25], EMBER, t), mix(EMBER, GOLD, t)],
                [a, a + 0.018],
            );
        }
    }
    s.ring([0., 0., 0.1], [1.18, 1.24], [GOLD, EMBER], 96);
    s.finish()
}

fn deck(s: &mut Shape) {
    // Cool lamps reflect in the steel at each pylon. A warm pool sits under
    // the iris. The color field is sampled just once, on a half-metre grid.
    let light = |x: f32, z: f32| {
        let mut c = [39, 35, 35];
        let hotspot = 1. / (1. + (x * 0.25).powi(2) + ((z + 11.) * 0.19).powi(2));
        c = mix(c, [225, 79, 38], hotspot);
        for pylon in PYLONS {
            let r = (Vec2::new(x, z) - pylon).length();
            c = mix(
                c,
                [28, 93, 103],
                (1. - (r - 2.).abs() * 0.28).max(0.).powi(2) * 0.75,
            );
        }
        let stripe =
            (1. - (x.abs() - TRENCHES[1]).abs() / 2.7).max(0.) * (11. - z.abs()).clamp(0., 1.);
        mix(c, [255, 81, 10], stripe.powi(3))
    };
    for i in -26..26 {
        for j in -28..28 {
            let (x, z) = (i as f32 * 0.5, j as f32 * 0.5);
            let p = [
                [x, 0., z],
                [x + 0.5, 0., z],
                [x + 0.5, 0., z + 0.5],
                [x, 0., z + 0.5],
            ];
            let variation = 1. + (((i >> 2) * 11 + (j >> 2) * 31) & 3) as f32 * 0.035;
            s.facet(p, p.map(|[x, _, z]| tint(light(x, z), variation)));
        }
    }
    for i in -7..=7 {
        let a = i as f32 * 2.;
        s.block([0., 0., a], [26., 0.016, 0.042], DARK);
        s.block([a, 0., 0.], [0.044, 0.015, 28.], DARK);
    }
    for x in TRENCHES {
        // The orange channel and its black metal coping mark exact hit bounds.
        for side in [-1., 1.] {
            let edge = x + side * BANK;
            s.block([edge, 0.016, 0.], [0.16, 0.047, END * 2.], DARK);
            s.block(
                [edge + side * 0.16, 0.016, 0.],
                [0.088, 0.046, END * 2.],
                [162, 91, 35],
            );
            for j in -10..10 {
                s.block(
                    [edge + side * 0.3, 0.026, j as f32],
                    [0.48, 0.024, 0.14],
                    [18, 23, 25],
                );
            }
        }
        for i in 0..96 {
            let z = |k| END * (k as f32 / 48. - 1.);
            for j in 0..8 {
                let px = |k| x + BANK * (k as f32 * 0.25 - 1.);
                let heat = |a: i32, b: i32| {
                    let t = ((a * a * 13 + b * b * 7 + a * b * 11) % 29) as f32 / 29.;
                    mix([246, 37, 4], [255, 247, 124], t)
                };
                s.facet(
                    [
                        [px(j), 0.017, z(i)],
                        [px(j + 1), 0.017, z(i)],
                        [px(j + 1), 0.017, z(i + 1)],
                        [px(j), 0.017, z(i + 1)],
                    ],
                    [
                        heat(i, j),
                        heat(i, j + 1),
                        heat(i + 1, j + 1),
                        heat(i + 1, j),
                    ],
                );
            }
            if i % 6 == 0 {
                s.block([x, 0.024, z(i)], [2. * BANK, 0.022, 0.09], [76, 40, 22]);
            }
        }
    }
    // Forward chevrons are flush deck decals.
    for z in [-7., -2., 3., 5., 10.] {
        for sign in [-1., 1.] {
            s.facet(
                [
                    [0., 0.021, z],
                    [sign * 0.56, 0.021, z + 0.28],
                    [sign * 0.56, 0.021, z + 0.39],
                    [0., 0.021, z + 0.11],
                ],
                [[97, 127, 142]; 4],
            );
        }
    }
}

fn pylon(s: &mut Shape, x: f32, z: f32) {
    s.block([x, 4.25, z], [2., 8.5, 2.], DARK);
    // Bonded masonry, stepped capitals and the iron spire.
    for i in 0..15 {
        let y = 0.43 + i as f32 * 0.54;
        let shade = tint([64, 64, 71], 0.82 + 0.054 * ((i * 11) % 7) as f32);
        s.block([x, y, z], [2.07, 0.519, 2.07], shade);
    }
    for i in 0..7 {
        let width = 1.85 - i as f32 * 0.27;
        s.block([x, 8.5 + i as f32 * 0.46, z], [width, 0.47, width], STEEL);
    }
    for side in [-1., 1.] {
        for face in [-1., 1.] {
            let cx = x + side * 0.93;
            let cz = z + face * 0.93;
            s.block([cx, 4., cz], [0.35, 8., 0.35], STEEL);
            s.block(
                [cx, 4., z + face * 1.118],
                [0.09, 6.25, 0.07],
                [189, 108, 47],
            );
            s.block([x + side * 1.118, 4., cz], [0.07, 6.25, 0.1], [136, 75, 42]);
        }
        for i in 0..6 {
            s.block(
                [x, 1.7 + i as f32 * 0.55, z + side * 1.03],
                [1.39, 0.41, 0.1],
                [43, 57, 74],
            );
        }
    }
    for (y, h, c) in [
        (0.39, 0.78, STEEL),
        (0.86, 0.085, GOLD),
        (5.9, 0.16, EMBER),
        (6.4, 0.72, STEEL),
        (8., 0.7, DARK),
    ] {
        s.block([x, y, z], [HALF * 2., h, HALF * 2.], c);
    }
}

fn walls(s: &mut Shape) {
    for sign in [-1., 1.] {
        let z = sign * 14.6;
        if sign < 0. {
            s.block([0., 1.4, -14.6], [27., 2.8, 1.], DARK);
            for x in -6..=6 {
                s.block([2. * x as f32, 1.35, -14.], [1.8, 2.5, 0.3], STEEL);
                s.block([2. * x as f32, 2.52, -13.82], [1.66, 0.055, 0.04], GOLD);
            }
        } else {
            s.block([0., 5., z], [27., 10., 1.], DARK);
        }
        for j in -4..=4 {
            let x = 3. * j as f32;
            if sign < 0. && x < 6. {
                continue;
            }
            s.block([x, 4.4, z - sign * 0.55], [2.76, 8.8, 0.15], [81, 73, 64]);
            s.block([x, 3.2, z - sign * 0.67], [2.3, 5.2, 0.16], [24, 33, 55]);
            s.block([x, 6.8, z - sign * 0.68], [2.36, 0.17, 0.22], EMBER);
            for i in 0..8 {
                s.block(
                    [x, 1.2 + i as f32 * 0.49, z - sign * 0.8],
                    [1.7, 0.24, 0.14],
                    [50, 60, 77],
                );
            }
        }
        // A trussed service gantry spans the return wall.
        if sign > 0. {
            s.block([0., 9.8, z], [27., 0.45, 1.25], STEEL);
        }
        s.block([sign * 13.65, 3.35, 0.], [1.25, 6.7, 29.], DARK);
        for j in -3..=3 {
            let z = 4. * j as f32;
            s.block([sign * 13.1, 3.9, z], [0.45, 7.8, 0.62], STEEL);
            s.block([sign * 12.84, 3.9, z], [0.08, 5., 0.14], [170, 73, 24]);
            for h in [1., 1.37, 1.74, 4.1, 4.47, 4.84] {
                s.block([sign * 13., h, z + 1.94], [0.13, 0.18, 3.32], [61, 76, 100]);
            }
            s.block([sign * 12.96, 5.58, z + 1.95], [0.23, 0.2, 2.95], GOLD);
        }
        for z in [-5., 4.] {
            s.block([sign * 10., 8.8, z], [6.8, 0.68, 1.5], STEEL);
            s.brace([sign * 8., 7.95], [sign * 11.5, 8.85], z, 0.37, 0.62, STEEL);
            s.block([sign * 10., 8.44, z], [5.7, 0.12, 1.27], GOLD);
        }
        s.block([sign * 10.6, 8.75, -10.5], [5., 0.43, 4.2], STEEL);
        s.block([sign * 10.6, 8.75, -8.36], [4.67, 0.09, 0.12], EMBER);
        for z in [-9., -12.] {
            s.brace([sign * 8.3, 8.5], [sign * 12.8, 10.5], z, 0.78, 1., STEEL);
            s.brace(
                [sign * 8.3, 8.5],
                [sign * 12.8, 10.5],
                z + 0.53,
                0.12,
                0.1,
                EMBER,
            );
            s.brace([sign * 6.5, 7.8], [sign * 9., 10.], z, 0.43, 0.5, STEEL);
        }
    }
}

fn horizon(s: &mut Shape) {
    // A ring of illuminated clouds and a distant silhouetted industrial city.
    let angle = |i: usize| std::f32::consts::TAU * i as f32 / 48.;
    for i in 0..48 {
        let far = |i, y| [angle(i).cos() * 65., y, angle(i).sin() * 65.];
        s.facet(
            [far(i, 0.), far(i + 1, 0.), far(i + 1, 41.), far(i, 41.)],
            [[206, 200, 169], [206, 200, 169], [55, 66, 90], [55, 66, 90]],
        );
        let x = angle(i).cos() * 27.;
        let z = angle(i).sin() * 27.;
        let h = 8. + ((i * 73) % 13) as f32;
        s.block([x, h * 0.5, z], [3.25, h, 4.], [37, 43, 58]);
        s.block([x, h + 1., z], [0.24, 4., 0.24], DARK);
        s.block([x, h + 3., z], [0.33, 0.33, 0.33], EMBER);
        for j in 0..4 {
            s.block(
                [x, h - 0.7 - j as f32 * 0.5, z],
                [3.35, 0.12, 4.06],
                [239, 107, 34],
            );
        }
    }
}

// Slung cables, broken furnace shutters and counterweights above the deck.
fn furnace(s: &mut Shape) {
    for i in 0..5 {
        let x = 8.1 + i as f32 * 0.53;
        let y = 4.3 + ((i * 11) % 8) as f32 * 0.78;
        s.brace([x, y], [x + 2.6, y + 7.8], -13., 0.47, 0.5, [36, 32, 31]);
        s.brace(
            [x - 0.2, y],
            [x + 2.4, y + 7.8],
            -12.7,
            0.09,
            0.1,
            [143, 59, 27],
        );
    }
    for (z, height, drop) in [
        (-3.5, 10.1, 3.3),
        (-4., 10.3, 3.1),
        (-8., 12.8, 5.9),
        (-10., 14., 7.7),
    ] {
        let end = |i| {
            let t = i as f32 / 24.;
            [t * 22. - 11., height - drop * 4. * t * (1. - t) + t * 1.3]
        };
        for i in 0..24 {
            s.brace(end(i), end(i + 1), z, 0.082, 0.095, [16, 14, 18]);
        }
    }
    for x in [2., 5.8] {
        let z = -17. - x * 0.45;
        s.block([x, 6., z], [1.3, 12., 1.3], [44, 29, 27]);
        for i in 0..6 {
            s.block(
                [x, 7. + i as f32 * 1.2, z],
                [1.45, 0.22, 1.45],
                [129, 62, 36],
            );
        }
        s.block([x, 6., z + 0.68], [0.16, 11., 0.1], GOLD);
    }
}

// Recessed spring plates at deck level throw the player onto the side
// galleries. Collision and the visible ledges have the same footprint.
fn galleries(s: &mut Shape) {
    let stone = [79, 70, 65];
    let copper = [157, 86, 53];
    for pad in PADS {
        let sign = pad.x().signum();
        let (x, z) = (pad.x(), pad.y());
        let width = 13. - LEDGE;
        let middle = sign * (LEDGE + width * 0.5);
        s.block(
            [middle, GALLERY * 0.5, (MIN_Z + MAX_Z) * 0.5],
            [width, GALLERY, MAX_Z - MIN_Z],
            DARK,
        );
        for i in 0..10 {
            let z = MIN_Z + i as f32 + 0.5;
            let rock = tint(stone, 0.7 + 0.069 * ((i * 13) % 8) as f32);
            s.block(
                [middle, GALLERY - 0.14, z],
                [width + 0.02, 0.29, 0.98],
                rock,
            );
            for j in 0..4 {
                s.block(
                    [sign * LEDGE, 0.4 + j as f32 * 0.68, z],
                    [0.1, 0.625, 0.95],
                    tint(rock, 0.76),
                );
            }
        }
        for z in [MIN_Z, MAX_Z] {
            for j in 0..4 {
                s.block(
                    [middle, 0.4 + j as f32 * 0.68, z],
                    [width, 0.61, 0.09],
                    stone,
                );
            }
        }
        s.block(
            [sign * LEDGE, 2.85, (MIN_Z + MAX_Z) * 0.5],
            [0.17, 0.17, MAX_Z - MIN_Z],
            GOLD,
        );
        for i in 0..32 {
            let corner = |n, r| {
                let angle = std::f32::consts::TAU * n as f32 / 32.;
                [x + r * angle.cos(), 0.05, z + r * angle.sin()]
            };
            for (inner, outer, color) in [(0.01, 0.9, DARK), (0.9, 1.1, ICE), (1.1, 1.21, copper)] {
                s.facet(
                    [
                        corner(i, inner),
                        corner(i + 1, inner),
                        corner(i + 1, outer),
                        corner(i, outer),
                    ],
                    [color; 4],
                );
            }
        }
        for i in -1..=1 {
            let x = x + sign * i as f32 * 0.38;
            for side in [-1., 1.] {
                s.facet(
                    [
                        [x + sign * 0.15, 0.061, z],
                        [x - sign * 0.12, 0.061, z + side * 0.45],
                        [x - sign * 0.26, 0.061, z + side * 0.45],
                        [x, 0.061, z],
                    ],
                    [ICE; 4],
                );
            }
        }
    }
    // Tall lancet windows and the ribs of the vaulted roof.
    for (x, z) in [(4.8, -14.5), (-10.6, -14.5), (0., 14.65)] {
        for side in [-1., 1.] {
            s.block([x + side * 2.65, 5.1, z], [0.76, 10.2, 1.1], DARK);
            for j in 0..17 {
                let rock = tint(stone, 0.74 + ((j * 13) % 7) as f32 * 0.066);
                s.block(
                    [x + side * 2.65, 1.1 + j as f32 * 0.55, z],
                    [0.81, 0.51, 1.15],
                    rock,
                );
            }
            for j in 0..10 {
                let edge = |i| {
                    let t = i as f32 * 0.1;
                    [x + side * 2.65 * (1. - t * t), 10.3 + t * 5.5]
                };
                s.brace(edge(j), edge(j + 1), z, 0.77, 1.18, stone);
                s.brace(edge(j), edge(j + 1), z + 0.635, 0.13, 0.13, copper);
            }
            s.block([x + side * 2.65, 5.8, z + 0.72], [0.81, 0.33, 0.59], copper);
            s.sleeve([x + side * 2.65, 6.4, z + 0.78], 0.35, 0.36, EMBER);
            s.sleeve([x + side * 2.65, 6.4, z + 0.79], 0.19, 0.21, GOLD);
        }
    }
}
