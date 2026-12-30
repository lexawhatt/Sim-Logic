//! Original faceted models in local coordinates, reused across all waves.
use super::{combat::Kind, geometry::*};
use sim_logic::prelude::*;

pub fn drone(kind: Kind) -> LogicResult<MeshAsset3d> {
    let mut s = Shape::default();
    let (frame, accent, core) = match kind {
        Kind::Blade => ([205, 205, 188], [244, 48, 28], GOLD),
        Kind::Gunner => ([178, 65, 39], [255, 128, 32], [255, 250, 175]),
        Kind::Warden => ([84, 68, 153], [227, 28, 192], [255, 188, 251]),
    };
    s.block([0., 0., 0.], [0.95, 0.66, 0.66], DARK);
    for sign in [-1., 1.] {
        s.block([0., 0.36 * sign, 0.], [0.91, 0.13, 0.82], frame);
        s.block([0., 0.27 * sign, 0.34], [0.55, 0.042, 0.09], accent);
        s.block([sign * 0.45, 0., 0.], [0.13, 0.37, 0.81], STEEL);
        s.block([sign * 0.48, 0., 0.39], [0.09, 0.24, 0.1], core);
        match kind {
            Kind::Blade => {
                s.brace(
                    [sign * 0.46, -0.14],
                    [sign * 1.07, 0.62],
                    0.,
                    0.25,
                    0.36,
                    frame,
                );
                s.brace(
                    [sign * 0.57, -0.24],
                    [sign * 1.18, 0.52],
                    0.17,
                    0.06,
                    0.12,
                    accent,
                );
                s.brace(
                    [sign * 0.51, -0.18],
                    [sign * 0.81, -0.72],
                    0.,
                    0.16,
                    0.34,
                    DARK,
                );
                s.brace(
                    [sign * 0.49, -0.26],
                    [sign * 0.8, -0.74],
                    0.18,
                    0.054,
                    0.1,
                    core,
                );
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
    s.block([0., 0., 0.4], [0.22, 0.22, 0.02], core);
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

pub fn cannon() -> LogicResult<MeshAsset3d> {
    let mut s = Shape::default();
    // The narrow emitter points forward (-Z). A sloped receiver leads back
    // toward the stock. The two insulated power rails frame the sight.
    let enamel = [105, 136, 155];
    let rubber = [17, 23, 37];
    let joint = |w: f32, h: f32, z: f32| [[-w, -h, z], [w, -h, z], [w, h, z], [-w, h, z]];
    s.hull(joint(0.077, 0.063, 0.21), joint(0.053, 0.047, -0.26), STEEL);
    s.block([0., 0.004, -0.234], [0.096, 0.082, 0.21], rubber);
    for z in [-0.31, -0.269, -0.242, -0.165] {
        s.block([0., 0.006, z], [0.12, 0.099, 0.021], enamel);
    }
    s.block([0., 0.004, -0.293], [0.111, 0.096, 0.008], ICE);
    s.block([0., 0.051, -0.005], [0.057, 0.039, 0.35], DARK);
    s.block([0., 0.072, -0.02], [0.021, 0.006, 0.265], TEAL);
    s.block([0., 0.076, -0.025], [0.008, 0.004, 0.265], ICE);
    for side in [-1., 1.] {
        let x = side * 0.063;
        s.block([x, 0.02, -0.02], [0.036, 0.084, 0.275], enamel);
        s.block([x, 0.054, -0.037], [0.044, 0.017, 0.23], rubber);
        s.block([x, 0.063, -0.04], [0.024, 0.006, 0.205], TEAL);
        s.block([x, 0.067, -0.04], [0.011, 0.004, 0.202], ICE);
        s.block([x, 0.039, 0.129], [0.053, 0.068, 0.086], [183, 80, 38]);
        s.block([x, 0.07, 0.131], [0.038, 0.013, 0.063], DARK);
        s.block([x, 0.078, 0.132], [0.019, 0.004, 0.03], GOLD);
        for j in 0..6 {
            let z = -0.135 + j as f32 * 0.033;
            s.block([side * 0.084, 0.009, z], [0.012, 0.048, 0.017], rubber);
            s.block([side * 0.091, 0.008, z], [0.003, 0.016, 0.013], TEAL);
        }
        s.block([side * 0.028, 0.083, -0.169], [0.012, 0.046, 0.03], DARK);
        s.block([side * 0.028, 0.097, -0.15], [0.007, 0.012, 0.008], ICE);
    }
    // Battery counter on the rear plate.
    s.block([0., 0.052, 0.157], [0.094, 0.068, 0.054], rubber);
    s.block([0., 0.057, 0.187], [0.074, 0.035, 0.006], [9, 44, 59]);
    for i in 0..6 {
        s.block(
            [-0.028 + i as f32 * 0.011, 0.057, 0.191],
            [0.007, 0.019, 0.004],
            ICE,
        );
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
