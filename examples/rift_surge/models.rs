//! Original faceted models in local coordinates, reused across all waves.
use super::{combat::Kind, geometry::*};
use sim_logic::prelude::*;

pub fn drone(kind: Kind) -> LogicResult<MeshAsset3d> {
    let mut s = Shape::default();
    let (frame, accent, core) = match kind {
        Kind::Blade => ([201, 138, 65], [44, 244, 193], ICE),
        Kind::Gunner => ([178, 65, 39], [255, 128, 32], [255, 250, 175]),
        Kind::Warden => ([84, 68, 153], [227, 28, 192], [255, 188, 251]),
    };
    s.sleeve([0., 0., 0.405], 0.425, 0.7, [72, 72, 69]);
    s.sleeve([0., 0., 0.418], 0.357, 0.065, DARK);
    for i in 0..20 {
        let start = i as f32 / 20.;
        s.arc(
            [0., 0., 0.432],
            [0.33, 0.391],
            [tint(frame, 0.3), frame],
            [start, start + 0.033],
        );
    }
    for sign in [-1., 1.] {
        s.block([0., 0.36 * sign, 0.], [0.91, 0.13, 0.82], frame);
        s.block([0., 0.27 * sign, 0.34], [0.55, 0.042, 0.09], accent);
        s.block([sign * 0.45, 0., 0.], [0.13, 0.37, 0.81], STEEL);
        s.block([sign * 0.48, 0., 0.39], [0.09, 0.24, 0.1], core);
        match kind {
            Kind::Blade => {
                // Curved hooks swept toward the player, with two serrated fins.
                for mirror in [-1., 1.] {
                    let wing = |t: f32| {
                        let x = sign * (0.34 + 0.75 * t.sin());
                        let y = mirror * (0.15 + 0.84 * (1. - t.cos()));
                        let z = 0.16 + t * t * 0.14;
                        [[x, y, z], [x + sign * 0.18 * (1.6 - t), y, z + 0.1]]
                    };
                    for n in 0..9 {
                        let t = n as f32 * 0.17;
                        let [a, b] = wing(t);
                        let [c, d] = wing(t + 0.17);
                        s.facet([a, b, d, c], [accent, frame, tint(frame, 0.4), ICE]);
                    }
                    s.brace(
                        [sign * 0.48, mirror * 0.08],
                        [sign * 0.8, mirror * 0.58],
                        0.046,
                        0.1,
                        0.19,
                        STEEL,
                    );
                }
                for j in 0..4 {
                    let x = sign * (0.63 + j as f32 * 0.079);
                    s.brace([x, 0.16], [x + sign * 0.08, 0.4], 0.28, 0.045, 0.14, frame);
                }
            }
            Kind::Gunner | Kind::Warden => {
                s.block([sign * 0.72, 0.03, 0.], [0.36, 0.87, 0.51], frame);
                s.block([sign * 0.72, -0.22, 0.2], [0.29, 0.33, 0.57], DARK);
                s.block([sign * 0.72, -0.22, 0.49], [0.13, 0.16, 0.04], accent);
                for y in [0.07, 0.19, 0.31] {
                    s.block([sign * 0.72, y, 0.27], [0.23, 0.046, 0.045], core);
                }
                if kind == Kind::Warden {
                    s.brace(
                        [sign * 0.65, 0.1],
                        [sign * 0.98, 0.81],
                        0.,
                        0.29,
                        0.4,
                        frame,
                    );
                    s.block([sign * 0.9, 0.74, 0.22], [0.18, 0.11, 0.04], accent);
                }
            }
        }
    }
    for (r1, r2, c1, c2) in [
        (0.01, 0.16, core, core),
        (0.16, 0.23, core, accent),
        (0.23, 0.32, DARK, STEEL),
    ] {
        s.ring([0., 0., 0.423], [r1, r2], [c1, c2], 16);
    }
    s.sleeve([0., 0., 0.438], 0.106, 0.015, DARK);
    s.block([0., 0., 0.443], [0.039, 0.136, 0.008], core);
    s.finish()
}

pub fn cell() -> LogicResult<MeshAsset3d> {
    let mut s = Shape::default();
    s.block([0., 0., 0.], [0.58, 0.8, 0.58], [13, 66, 69]);
    for side in [-1., 1.] {
        s.block([0., side * 0.38, 0.], [0.62, 0.12, 0.62], [26, 244, 158]);
        for (w, h) in [(0.12, 0.45), (0.45, 0.12)] {
            s.block([0., 0., side * 0.3], [w, h, 0.04], [151, 255, 194]);
            s.block([side * 0.3, 0., 0.], [0.04, h, w], [151, 255, 194]);
        }
    }
    s.finish()
}

pub fn orb() -> LogicResult<MeshAsset3d> {
    let mut s = Shape::default();
    s.block([0.; 3], [0.24; 3], GOLD);
    s.block([0.; 3], [0.42, 0.11, 0.13], EMBER);
    s.block([0.; 3], [0.11, 0.42, 0.13], EMBER);
    s.finish()
}

pub fn shadow() -> LogicResult<MeshAsset3d> {
    let mut s = Shape::default();
    for i in 0..24 {
        let p = |n| {
            let (sin, cos) = (std::f32::consts::TAU * (n as f32) / 24.).sin_cos();
            [cos * 0.8, 0., sin * 0.58]
        };
        let a = p(i);
        let b = p(i + 1);
        s.facet(
            [
                [a[0] * 0.02, 0., a[2] * 0.02],
                a,
                b,
                [b[0] * 0.02, 0., b[2] * 0.02],
            ],
            [[0, 0, 0]; 4],
        );
    }
    s.finish()
}

pub const DIAL: Point = [-0.035, 0.043, 0.213];

pub fn needle() -> LogicResult<MeshAsset3d> {
    let mut s = Shape::default();
    s.brace([-0.005, 0.], [0.024, 0.], 0., 0.0024, 0.002, GOLD);
    s.sleeve([0., 0., 0.002], 0.004, 0.004, SILVER);
    s.finish()
}

pub fn cannon() -> LogicResult<MeshAsset3d> {
    let mut s = Shape::default();
    let enamel = [79, 87, 86];
    let rubber = [14, 14, 17];
    let brass = [194, 104, 45];
    let ceramic = [153, 156, 135];
    // Barrel, ceramic heat sink and exposed copper windings.
    s.sleeve([0., 0., 0.206], 0.084, 0.527, enamel);
    for z in [-0.18, -0.207, -0.234, -0.261, -0.288] {
        s.sleeve([0., 0., z], 0.095, 0.019, [77, 83, 85]);
        s.sleeve([0., 0., z + 0.008], 0.086, 0.007, brass);
    }
    s.sleeve([0., 0., 0.16], 0.093, 0.19, rubber);
    s.sleeve([0., 0., -0.014], 0.102, 0.048, ceramic);
    s.sleeve([0., 0., 0.182], 0.103, 0.078, [56, 64, 65]);
    s.sleeve([0., 0., 0.184], 0.092, 0.009, brass);
    s.sleeve([0., 0., 0.197], 0.087, 0.011, rubber);
    // The stepped rail casts the bore into shadow. Amber notches sit on
    // either side of an open sight so the middle of the screen stays clear.
    s.block([0., 0.089, -0.063], [0.048, 0.034, 0.32], rubber);
    for i in 0..9 {
        s.block(
            [0., 0.107, -0.151 + i as f32 * 0.027],
            [0.046, 0.009, 0.013],
            enamel,
        );
    }
    for side in [-1., 1.] {
        let x = 0.068 * side;
        s.sleeve([x, 0.061, 0.132], 0.026, 0.309, rubber);
        s.sleeve([x, 0.061, 0.097], 0.03, 0.235, TEAL);
        for i in 0..6 {
            s.sleeve([x, 0.061, 0.077 - i as f32 * 0.038], 0.034, 0.015, enamel);
        }
        s.block([x, 0.091, -0.03], [0.011, 0.006, 0.211], ICE);
        s.sleeve([side * 0.094, 0., 0.12], 0.024, 0.345, brass);
        s.block([0.029 * side, 0.105, -0.187], [0.013, 0.044, 0.026], enamel);
        s.block([0.029 * side, 0.117, -0.173], [0.007, 0.014, 0.004], GOLD);
    }
    // A luminous pressure dial is inset into the breech.
    let dial = DIAL;
    s.sleeve(dial, 0.038, 0.041, brass);
    s.ring(
        [dial[0], dial[1], 0.214],
        [0.001, 0.034],
        [DARK, rubber],
        32,
    );
    for i in 0..18 {
        let t = i as f32 / 22. - 0.1;
        let light = if i < 5 { GOLD } else { ICE };
        s.arc(
            [dial[0], dial[1], 0.215],
            [0.023, 0.03],
            [light, light],
            [t, t + 0.026],
        );
    }
    for i in 0..10 {
        let (sn, cs) = (std::f32::consts::TAU * i as f32 / 10.).sin_cos();
        s.sleeve([sn * 0.08, cs * 0.08, 0.208], 0.005, 0.02, SILVER);
    }
    // Armoured support glove, cuff and sleeve.
    s.block([-0.063, -0.085, -0.114], [0.118, 0.118, 0.137], DARK);
    for i in 0..4 {
        let z = -0.169 + i as f32 * 0.032;
        s.block([-0.11, -0.036, z], [0.041, 0.074, 0.029], STEEL);
        s.block([-0.116, -0.015, z], [0.039, 0.02, 0.019], SILVER);
    }
    s.brace(
        [-0.092, -0.113],
        [-0.244, -0.245],
        -0.063,
        0.113,
        0.122,
        rubber,
    );
    s.brace(
        [-0.126, -0.115],
        [-0.179, -0.16],
        -0.051,
        0.135,
        0.128,
        enamel,
    );
    s.brace(
        [-0.146, -0.132],
        [-0.158, -0.142],
        -0.051,
        0.139,
        0.135,
        TEAL,
    );
    s.finish()
}

// A rotating cloud of embers drifts above the molten lanes.
pub fn sparks() -> LogicResult<MeshAsset3d> {
    let mut s = Shape::default();
    for i in 0..160 {
        let angle = 2.4 * i as f32;
        let (sn, cs) = angle.sin_cos();
        let r = 1. + ((i * 17) % 37) as f32 * 0.22;
        let y = ((i * 43) % 113) as f32 * 0.076;
        let (x, z) = (r * cs, r * sn);
        let length = 0.025 + ((i * 11) % 7) as f32 * 0.015;
        s.facet(
            [
                [x, y, z],
                [x + 0.026, y, z + 0.009],
                [x + 0.068, y + length, z + 0.011],
                [x + 0.05, y + length, z],
            ],
            [GOLD, GOLD, EMBER, EMBER],
        );
    }
    s.finish()
}

pub fn rocket() -> LogicResult<MeshAsset3d> {
    let mut s = Shape::default();
    s.sleeve([0., 0., 0.24], 0.115, 0.45, EMBER);
    s.sleeve([0., 0., -0.19], 0.09, 0.3, GOLD);
    s.block([0., 0., -0.3], [0.08, 0.08, 0.6], GOLD);
    for side in [-1., 1.] {
        s.block([0.124 * side, 0., -0.12], [0.12, 0.05, 0.22], SILVER);
        s.block([0., 0.124 * side, -0.12], [0.05, 0.12, 0.22], SILVER);
    }
    s.finish()
}
