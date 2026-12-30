//! Static geometry of the foundry. The same pylon centres drive collision.
use super::{
    combat::{HALF, PYLONS},
    geometry::*,
};
use sim_logic::prelude::*;

pub const RIFT: Point = [0., 6.35, -13.9];

pub fn foundry() -> LogicResult<MeshAsset3d> {
    let mut s = Shape::default();
    deck(&mut s);
    walls(&mut s);
    for p in PYLONS {
        pylon(&mut s, p.x(), p.y());
    }
    horizon(&mut s);
    s.finish()
}

// Portal interior, hot rim, rotating turbine index marks and refractory casing.
pub fn iris() -> LogicResult<MeshAsset3d> {
    let mut s = Shape::default();
    let violet = [83, 29, 110];
    let orange = [255, 84, 20];
    let white = [255, 245, 182];
    for (inner, outer, a, b) in [
        (0.01, 1.9, DARK, [27, 19, 64]),
        (1.9, 3.1, [27, 19, 64], violet),
        (3.1, 3.8, violet, [207, 39, 66]),
        (3.8, 4.01, [207, 39, 66], orange),
        (4.01, 4.16, orange, white),
        (4.16, 4.35, white, white),
        (4.35, 4.71, orange, [131, 35, 25]),
        (4.71, 5.8, [68, 39, 62], DARK),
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
        s.arc([0., 0., 0.02], [5.73, 5.79], [ICE, TEAL], index(0.75));
        let r = 3.18 + 0.27 * (t * 31.4).sin();
        s.arc([0., 0., 0.04], [r, r + 0.028], [EMBER, GOLD], index(0.8));
        if i % 5 == 0 {
            s.arc([0., 0., 0.04], [1.9, 2.04], [violet, EMBER], index(0.8));
        }
    }
    s.finish()
}

fn deck(s: &mut Shape) {
    // Cool lamps reflect in the steel at each pylon. A warm pool sits under
    // the iris. The color field is sampled just once, on a half-metre grid.
    let light = |x: f32, z: f32| {
        let mut c = [39, 51, 71];
        let hotspot = 1. / (1. + (x * 0.25).powi(2) + ((z + 11.) * 0.19).powi(2));
        c = mix(c, [225, 79, 38], hotspot);
        for pylon in PYLONS {
            let r = (Vec2::new(x, z) - pylon).length();
            c = mix(
                c,
                [16, 172, 198],
                (1. - (r - 2.).abs() * 0.28).max(0.).powi(2) * 0.75,
            );
        }
        let stripe = (1. - (x.abs() - 2.4).abs() / 1.8).max(0.);
        mix(c, [17, 112, 138], stripe * stripe * 0.82)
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
        s.block([0., 0., a], [26., 0.008, 0.034], DARK);
        s.block([a, 0., 0.], [0.032, 0.009, 28.], DARK);
    }
    for sign in [-1., 1.] {
        let x = 2.4 * sign;
        s.block([x, 0., 0.], [0.26, 0.022, 28.], DARK);
        s.block([x, 0.012, 0.], [0.056, 0.009, 28.], ICE);
        s.block([x + 0.21 * sign, 0.01, 0.], [0.027, 0.01, 28.], TEAL);
        for j in -7..7 {
            let z = 2. * j as f32;
            s.block(
                [x - 0.27 * sign, 0.01, z + 0.3],
                [0.11, 0.012, 0.44],
                SILVER,
            );
            s.block([sign * 10.4, 0.01, z + 0.7], [0.16, 0.015, 1.24], EMBER);
            for n in 0..6 {
                s.block(
                    [sign * 3.2, 0.008, z + 0.24 * n as f32 + 0.15],
                    [0.62, 0.01, 0.09],
                    DARK,
                );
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
    for side in [-1., 1.] {
        for face in [-1., 1.] {
            let cx = x + side * 0.93;
            let cz = z + face * 0.93;
            s.block([cx, 4., cz], [0.35, 8., 0.35], STEEL);
            s.block([cx, 4., z + face * 1.118], [0.09, 6.25, 0.07], ICE);
            s.block([x + side * 1.118, 4., cz], [0.07, 6.25, 0.1], TEAL);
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
        (0.86, 0.085, ICE),
        (5.9, 0.16, TEAL),
        (6.4, 0.72, STEEL),
        (8., 0.7, DARK),
    ] {
        s.block([x, y, z], [HALF * 2., h, HALF * 2.], c);
    }
}

fn walls(s: &mut Shape) {
    for sign in [-1., 1.] {
        let z = sign * 14.6;
        s.block([0., 5., z], [27., 10., 1.], DARK);
        for j in -4..=4 {
            let x = 3. * j as f32;
            if sign < 0. && x.abs() < 6. {
                continue;
            }
            s.block([x, 4.4, z - sign * 0.55], [2.76, 8.8, 0.15], STEEL);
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
        s.block([0., 9.8, z], [27., 0.45, 1.25], STEEL);
        s.block([sign * 13.65, 3.35, 0.], [1.25, 6.7, 29.], DARK);
        for j in -3..=3 {
            let z = 4. * j as f32;
            s.block([sign * 13.1, 3.9, z], [0.45, 7.8, 0.62], STEEL);
            s.block([sign * 12.84, 3.9, z], [0.08, 5., 0.14], TEAL);
            for h in [1., 1.37, 1.74, 4.1, 4.47, 4.84] {
                s.block([sign * 13., h, z + 1.94], [0.13, 0.18, 3.32], [61, 76, 100]);
            }
            s.block([sign * 12.96, 5.58, z + 1.95], [0.23, 0.2, 2.95], GOLD);
        }
        for z in [-5., 4.] {
            s.block([sign * 10., 7.35, z], [6.8, 0.68, 1.5], STEEL);
            s.brace([sign * 8., 5.5], [sign * 11.5, 7.4], z, 0.37, 0.62, STEEL);
            s.block([sign * 10., 7., z], [5.7, 0.12, 1.27], ICE);
        }
        s.block([sign * 10.6, 3.45, -10.5], [5., 0.43, 4.2], STEEL);
        s.block([sign * 10.6, 3.45, -8.36], [4.67, 0.09, 0.12], EMBER);
        for z in [-9., -12.] {
            s.brace([sign * 8.3, 3.6], [sign * 12.8, 10.5], z, 0.78, 1., STEEL);
            s.brace(
                [sign * 8.3, 3.6],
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
            [[246, 118, 92], [246, 118, 92], [44, 42, 93], [44, 42, 93]],
        );
        let x = angle(i).cos() * 27.;
        let z = angle(i).sin() * 27.;
        let h = 8. + ((i * 73) % 13) as f32;
        s.block([x, h * 0.5, z], [3.25, h, 4.], [44, 46, 73]);
        s.block([x, h + 1., z], [0.24, 4., 0.24], DARK);
        s.block([x, h + 3., z], [0.33, 0.33, 0.33], EMBER);
        for j in 0..4 {
            s.block(
                [x, h - 0.7 - j as f32 * 0.5, z],
                [3.35, 0.12, 4.06],
                [164, 92, 114],
            );
        }
    }
}
