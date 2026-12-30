//! The art is built from reusable box models at startup. Only the destructible
//! building mesh needs rebuilding after the simulation removes blocks.
use super::geometry::Model;
use crate::model::{Block, Kind, START};
use sim_logic::prelude::*;

/// A warm sky around the player's eye. The distant sun has a stepped
/// silhouette to match the buildings and narrow gaps for bands of haze.
pub fn sky() -> LogicResult<MeshVisual3d> {
    let mut m = Model::default();
    let bands = [
        (-12., 0xffce92),
        (3., 0xffce92),
        (13., 0xffae77),
        (25., 0xff9876),
        (46., 0xb48eae),
        (78., 0x687eac),
    ];
    let step = std::f32::consts::TAU / 32.0;
    for i in 0..32 {
        let a = i as f32 * step;
        for pair in bands.windows(2) {
            let [(lo, bottom), (hi, top)] = [pair[0], pair[1]];
            m.sky_strip(89.0, [a, a + step], [lo, hi], [bottom, top])?;
        }
    }
    for row in -5_i32..=5 {
        let half = [0.075, 0.074, 0.070, 0.064, 0.054, 0.035][row.unsigned_abs() as usize];
        let y = 24.0 + row as f32;
        let gap = if matches!(row, -3 | -1) { 0.32 } else { 0.0 };
        m.sky_strip(
            75.,
            [-0.29 - half, -0.29 + half],
            [y + gap, y + 1.],
            [0xfff8c2; 2],
        )?;
    }
    for (a, y, w) in [
        (-0.6, 25., 0.15),
        (0.11, 23., 0.23),
        (0.5, 12., 0.29),
        (1.7, 19., 0.17),
        (2.9, 25., 0.18),
        (4.2, 22., 0.16),
    ] {
        for (i, width) in [1., 0.68, 0.46, 0.25].into_iter().enumerate() {
            let bottom = y + i as f32 * 0.96;
            let tint = if i == 0 { 0xeb8d78 } else { 0xffc993 };
            m.sky_strip(
                70.,
                [a - w * width, a + w * width * 0.6],
                [bottom, bottom + 0.98],
                [tint; 2],
            )?;
        }
    }
    m.finish()
}

pub fn quay() -> LogicResult<MeshVisual3d> {
    let mut m = Model::default();
    skyline(&mut m)?;
    // Broken reflections, a concrete wharf, dark steel fenders and tide marks.
    m.brick([0.0, -1.7, 0.0], [224.0, 0.5, 224.0], 0x386274)?;
    for i in 0..390 {
        let x = ((i * 283) % 491) as f32 * 0.1 - 24.5;
        let z = ((i * 97) % 467) as f32 * 0.1 - 24.0;
        let tint = [0x548392, 0x315368, 0xffc986, 0xc5bea3][i % 4];
        m.brick(
            [x, -1.44, z],
            [0.4 + (i % 9) as f32 * 0.18, 0.02, 0.08],
            tint,
        )?;
    }
    m.brick([0.0, -0.9, 0.0], [33.2, 1.6, 15.2], 0x374158)?;
    m.brick([0.0, -0.26, 0.0], [33.5, 0.25, 15.5], 0x202e45)?;
    m.brick([0.0, -0.069, 0.0], [33.6, 0.112, 15.6], 0xb9c4cc)?;
    for col in 0..11 {
        for row in 0..5 {
            let tint = [0x988b81, 0x988d80, 0xaa9d89, 0x998c80][(col * 7 + row * 3) % 4];
            m.brick(
                [col as f32 * 3.0 - 15.0, -0.012, row as f32 * 3.0 - 6.0],
                [2.97, 0.024, 2.97],
                tint,
            )?;
        }
    }
    for i in -8..=8 {
        let x = i as f32 * 1.94;
        m.brick([x, -0.8, 7.71], [0.52, 1.32, 0.37], 0x19263c)?;
        m.brick([x, -0.29, 7.92], [0.51, 0.15, 0.06], 0x627487)?;
        for z in [-7.54, 7.54] {
            m.brick([x, 0.06, z], [1.94, 0.15, 0.40], 0x273751)?;
            m.brick([x, 0.145, z], [1.0, 0.04, 0.41], 0xffc046)?;
        }
    }
    for x in [-16.38, 16.38] {
        m.brick([x, 0.08, 0.0], [0.35, 0.17, 14.8], 0x26354c)?;
        for z in [-6.0, -2.0, 2.0, 6.0] {
            m.brick([x, 0.4, z], [0.55, 0.76, 0.52], 0x14223d)?;
            m.brick([x, 0.86, z], [0.58, 0.18, 0.56], 0xffbc48)?;
        }
    }
    // Two-lane service road and turn-off markings.
    m.brick([0.0, 0.007, 3.55], [32.0, 0.014, 3.55], 0x494959)?;
    for z in [1.98, 5.16] {
        m.brick([0.0, 0.021, z], [32.0, 0.018, 0.075], 0xc5d1d2)?;
    }
    for i in -9..=9 {
        m.brick([i as f32 * 1.7, 0.016, 3.55], [0.92, 0.01, 0.09], 0xf2bd68)?;
    }
    for x in [-10.0, 0.0, 10.0] {
        let z = if x == 0.0 {
            -4.0
        } else if x < 0.0 {
            -1.0
        } else {
            0.0
        };
        m.brick([x, 0.012, z], [7.6, 0.024, 4.4], 0x5e6c80)?;
        for i in -3..=3 {
            m.brick(
                [x + i as f32, 0.034, z + 2.03],
                [0.66, 0.02, 0.16],
                0xf4c36c,
            )?;
        }
    }
    for x in [-7.0, -5.0, 5.0, 7.0, 9.0, 11.0] {
        m.brick([x, 0.034, 6.25], [0.08, 0.045, 1.32], 0xd4d5cd)?;
    }
    let (x, z) = (START.x(), START.y());
    m.brick([x, 0.045, z], [4.7, 0.064, 4.2], 0x20495b)?;
    m.brick([x, 0.086, z], [4.42, 0.035, 3.95], 0x6affbd)?;
    m.brick([x, 0.107, z], [4.05, 0.02, 3.60], 0x207a77)?;
    for offset in [-1.45, 1.45] {
        m.brick([x + offset, 0.135, z], [0.18, 0.04, 2.2], 0x8af7ba)?;
        m.brick([x, 0.135, z + offset], [2.6, 0.04, 0.16], 0x8af7ba)?;
    }
    for i in 0..45 {
        let x = (i * 73 % 306) as f32 * 0.1 - 15.1;
        let z = (i * 97 % 127) as f32 * 0.1 - 6.1;
        m.brick(
            [x, 0.021, z],
            [0.12 + 0.08 * (i % 4) as f32, 0.007, 0.06],
            if z > 1.6 && z < 5.3 {
                0x363748
            } else {
                0x786a61
            },
        )?;
    }
    // Harbor wall and overhead service cables.
    for i in 0..13 {
        let x = -15.0 + 2.5 * i as f32;
        m.brick([x, 0.78, -7.3], [0.09, 1.55, 0.09], 0x283740)?;
    }
    for y in [0.53, 1.35] {
        m.brick([0.0, y, -7.3], [30.0, 0.09, 0.08], 0x434959)?;
    }
    for x in [-15.0, -5.0, 5.0, 15.0] {
        m.brick([x, 3.8, -7.2], [0.13, 7.6, 0.13], 0x33323d)?;
        m.brick([x, 7.25, -7.2], [0.18, 0.18, 1.2], 0x33323d)?;
    }
    for n in 0..180 {
        let x = n as f32 / 6.0;
        let bend = (x % 10.0 - 5.0).powi(2) * 0.035;
        for z in [-7.65, -6.75] {
            m.brick([x - 15.0, 6.42 + bend, z], [0.19, 0.046, 0.044], 0x313143)?;
        }
    }
    crane(&mut m, -15.0, -7.1, 1.0)?;
    crane(&mut m, 15.0, -7.1, -1.0)?;
    tugboat(&mut m, -13.8, 11.2)?;
    m.finish()
}

// A second shore and a hazy city give the near camera a horizon.
fn skyline(m: &mut Model) -> LogicResult {
    // A row of distant loading towers behind the rail shed.
    for i in 0..18 {
        let z = -31.0 + i as f32 * 3.5;
        let high = 5.0 + (i * 5 % 9) as f32 * 0.54;
        m.brick([44., high * 0.5 - 1.0, z], [5., high, 3.5], 0x9c7782)?;
        if i % 4 == 0 {
            m.brick([44., high + 1., z], [0.61, 5.4, 0.66], 0x996d6c)?;
            m.brick([44., high + 3.7, z], [0.63, 0.65, 0.68], 0xffdc88)?;
        }
    }
    for i in 0..32 {
        let x = -62.0 + 4.0 * i as f32;
        let height = 4.0 + (i * 13 % 17) as f32 * 0.54;
        m.brick([x, height * 0.5 - 1.0, -48.0], [4.1, height, 5.0], 0xc89e90)?;
        m.brick(
            [x, height * 0.5 - 2.1, -39.0],
            [3.94, height, 4.0],
            0x9d8181,
        )?;
        if i % 3 == 0 {
            m.brick([x, height, -40.0], [0.32, 5.0, 0.32], 0xb48b82)?;
        }
    }
    m.brick([0.0, -0.5, -22.0], [110.0, 1.9, 13.0], 0x384255)?;
    for i in 0..12 {
        let x = i as f32 * 7.5 - 42.0;
        let height = 2.2 + (i * 19 % 8) as f32 * 0.53;
        let shade = [0x585866, 0x6b6673, 0x836362][i % 3];
        m.brick([x, height * 0.5, -21.0], [7.28, height, 7.8], shade)?;
        m.brick([x, height, -21.0], [7.52, 0.27, 8.0], 0x414458)?;
        for j in 0..7 {
            m.brick(
                [x + j as f32 - 3.0, height - 0.63, -17.05],
                [0.77, 0.47, 0.16],
                if (i * 3 + j) % 4 == 0 {
                    0xffc575
                } else {
                    0x303c50
                },
            )?;
        }
    }
    for x in [-21.0, 1.0, 5.0, 23.0] {
        for i in 0..7 {
            m.brick(
                [x, 2.2 * i as f32, -26.0],
                [1.5, 2.21, 1.5],
                if i % 2 == 0 { 0xad6554 } else { 0xdbb593 },
            )?;
        }
        for i in 0..8 {
            let w = 1.2 + i as f32 * 0.38;
            m.brick(
                [
                    x + i as f32 * 0.85,
                    14.8 + (i as f32 * 0.64).min(2.6),
                    -26.0,
                ],
                [w, 1.15, w],
                0xe6b88c,
            )?;
        }
    }
    for x in [-18.5, 17.8] {
        for i in -1..=3 {
            let z = i as f32 * 3.5;
            m.brick([x, 0.65, z], [2.6, 3.4, 3.3], 0x4d5267)?;
            for y in [1.0, 1.85] {
                m.brick([x, y, z], [2.7, 0.13, 3.1], 0xfecc75)?;
            }
        }
    }
    Ok(())
}

fn crane(m: &mut Model, x: f32, z: f32, sign: f32) -> LogicResult {
    for dx in [-0.47, 0.47] {
        m.brick([x + dx, 2.45, z], [0.22, 5.0, 0.50], 0xffa42a)?;
    }
    for n in 0..7 {
        let h = n as f32 * 0.64 + 0.3;
        m.brick([x, h, z], [0.74, 0.13, 0.41], 0xd46b30)?;
    }
    m.brick([x, 4.3, z + 0.36], [1.24, 0.85, 0.94], 0xffad25)?;
    m.brick([x, 4.44, z + 0.87], [1.01, 0.4, 0.12], 0x174366)?;
    m.brick([x + sign * 1.5, 5.18, z], [5.7, 0.43, 0.64], 0xffb62b)?;
    m.brick([x, 5.53, z], [0.25, 0.3, 0.25], 0xff543f)?;
    m.brick([x + sign * 3.8, 4.1, z], [0.06, 2.07, 0.09], 0x1a2c46)?;
    m.brick([x + sign * 3.8, 3.05, z], [0.42, 0.5, 0.52], 0x223c56)?;
    Ok(())
}

fn tugboat(m: &mut Model, x: f32, z: f32) -> LogicResult {
    for (dx, y, dz, w, h, d, rgb) in [
        (0.0, -1.15, 0.0, 4.8, 0.78, 1.85, 0x25334e),
        (0.0, -0.76, 0.0, 4.4, 0.38, 1.73, 0xf05a45),
        (0.45, -0.13, 0.0, 1.8, 0.9, 1.57, 0xf0e1bc),
        (0.45, 0.08, 0.0, 1.89, 0.35, 1.64, 0x234660),
        (0.45, 0.35, 0.0, 2.02, 0.19, 1.75, 0xffcb4d),
        (-0.98, -0.14, 0.0, 0.55, 1.46, 0.57, 0x243c51),
        (-0.98, 0.48, 0.0, 0.60, 0.23, 0.63, 0xdf543b),
        (0.2, 0.95, 0.0, 0.08, 1.2, 0.08, 0xf2eee1),
    ] {
        m.brick([x + dx, y, z + dz], [w, h, d], rgb)?;
    }
    Ok(())
}

pub fn buildings(blocks: &[Block]) -> LogicResult<MeshAsset3d> {
    let mut m = Model::default();
    let mut shadow = std::collections::BTreeSet::new();
    for &b in blocks {
        let [x, y, z] = b.center();
        // Project the volume of each cell onto the quay, toward the road.
        for (dx, dz) in [(0.0, 0.0), (0.54, 0.0), (0.0, 0.54), (0.54, 0.54)] {
            shadow.insert((
                ((x + y * 0.55 + dx) * 2.0).round() as i32,
                ((z + y * 0.47 + dz) * 2.0).round() as i32,
            ));
        }
        let p = b.color;
        match b.kind {
            Kind::Siding => {
                m.brick(
                    [x - 0.35, y - 0.24, z + 0.55],
                    [0.16, 0.35, 0.028],
                    0x463d3a,
                )?;
                m.brick([x, y, z], [1.0, 1.0, 1.0], p)?;
                for d in [-0.375, -0.125, 0.125, 0.375] {
                    m.brick([x + d, y, z + 0.51], [0.054, 0.99, 0.07], p)?;
                    m.brick([x - 0.51, y, z + d], [0.07, 0.99, 0.054], p)?;
                }
            }
            Kind::Gate => {
                m.brick([x, y, z], [0.33, 0.85, 0.985], p)?;
                for h in [-0.24, 0.23] {
                    m.brick([x, y + h, z], [0.35, 0.15, 1.0], 0xecc689)?;
                }
                m.brick([x, y + 0.56, z], [0.24, 0.22, 0.24], 0xffae24)?;
            }
            Kind::Pier => {
                m.brick([x, y, z], [0.97, 1.0, 0.97], p)?;
                for h in [-0.32, 0.15] {
                    m.brick([x, y + h, z], [1.02, 0.19, 1.02], 0x26344a)?;
                }
            }
            Kind::Wall => {
                if b.cell[1] == 2 {
                    let d = 0.045 * (b.cell[0].rem_euclid(5) as f32 - 2.);
                    m.brick(
                        [x - 0.26 + d, y - 0.21, z + 0.515],
                        [0.32, 0.13, 0.04],
                        0x525665,
                    )?;
                    m.brick(
                        [x + 0.34, y + 0.22 + d, z + 0.51],
                        [0.09, 0.11, 0.055],
                        0x333746,
                    )?;
                    m.brick([x - 0.25, y + 0.33, z + 0.51], [0.8, 0.06, 0.04], 0x8e8778)?;
                }
                m.brick([x, y, z], [0.988, 0.988, 0.988], p)?;
                m.brick([x, y - 0.3, z + 0.5], [0.97, 0.065, 0.03], 0x8b9aa0)?;
            }
            Kind::Roof => {
                if (x == -10.0 && z == 0.0) || (x == 0.0 && z == -3.0) || (x == 10.0 && z == 1.0) {
                    let mark = if x < 0. {
                        1
                    } else if x == 0. {
                        2
                    } else {
                        3
                    };
                    stencil(&mut m, [x, y + 0.05, z + 0.56], mark)?;
                }
                m.brick([x, y, z], [1.0, 1.0, 1.0], p)?;
                m.brick([x, y + 0.51, z], [1.0, 0.13, 1.0], 0x334051)?;
                m.brick([x, y + 0.58, z], [0.90, 0.04, 1.0], 0x4e5861)?;
                m.brick([x, y - 0.37, z + 0.55], [1.0, 0.13, 0.15], 0x333446)?;
            }
            Kind::Window => {
                m.brick([x, y, z], [0.99, 0.985, 0.99], p)?;
                let glass = if b.cell[0] % 3 == 0 {
                    0xffc16f
                } else {
                    0x76a0ae
                };
                m.brick([x, y + 0.05, z + 0.5], [0.84, 0.70, 0.05], glass)?;
                m.brick([x - 0.51, y + 0.05, z], [0.04, 0.70, 0.84], glass)?;
                m.brick([x, y + 0.25, z + 0.53], [0.84, 0.15, 0.025], 0xffd193)?;
                m.brick([x, y + 0.10, z + 0.57], [0.05, 0.8, 0.05], 0x38404f)?;
                m.brick([x, y - 0.36, z + 0.58], [1.0, 0.09, 0.16], 0x202838)?;
            }
            Kind::Vent => {
                m.brick([x, y - 0.05, z], [0.88, 0.87, 0.88], p)?;
                for n in -2..=2 {
                    m.brick(
                        [x, y + 0.40, z + 0.14 * n as f32],
                        [0.66, 0.05, 0.09],
                        0x202e46,
                    )?;
                }
            }
            Kind::Cargo => {
                m.brick([x, y + 0.04, z + 0.489], [0.37, 0.32, 0.03], 0xffdda1)?;
                m.brick([x, y + 0.12, z + 0.506], [0.3, 0.067, 0.015], 0x554634)?;
                m.brick([x, y, z], [0.96, 0.96, 0.96], p)?;
                for dx in [-0.27, 0.27] {
                    m.brick([x + dx, y, z], [0.09, 0.985, 0.985], 0x67443d)?;
                }
            }
            Kind::Fuel => {
                m.brick([x, y, z], [0.85, 1.0, 0.85], p)?;
                m.brick([x, y, z], [0.86, 0.21, 0.86], 0xffeda9)?;
                m.brick([x + 0.17, y + 0.53, z + 0.17], [0.19, 0.06, 0.18], 0x2d2e46)?;
            }
        }
    }
    for (x, z) in shadow {
        m.brick(
            [x as f32 * 0.5 - 0.25, 0.042, z as f32 * 0.5 - 0.25],
            [0.501, 0.013, 0.501],
            0x333341,
        )?;
    }
    m.asset()
}

/// A hand-held pneumatic cutter. The negative Z end points toward the yard.
pub fn cutter() -> LogicResult<MeshVisual3d> {
    let mut m = Model::default();
    // Dense steel drive shaft, insulated rings and the carbide chisel.
    m.brick([0., 0., -0.23], [0.118, 0.122, 0.34], 0x31363f)?;
    for i in 0..7 {
        let z = -0.36 + i as f32 * 0.034;
        m.brick(
            [0., 0., z],
            [0.16, 0.16, 0.018],
            if i < 2 { 0xbf8641 } else { 0x777d80 },
        )?;
    }
    m.brick([0., 0., -0.415], [0.068, 0.068, 0.13], 0xbac8ca)?;
    m.brick([0., 0., -0.493], [0.052, 0.044, 0.035], 0x46495a)?;
    m.brick([0., 0., -0.113], [0.234, 0.21, 0.075], 0x1e202b)?;
    // Burnt yellow stamped housing and rear vented motor cover.
    m.brick([0., 0., 0.04], [0.25, 0.22, 0.27], 0xe89327)?;
    m.brick([0., 0.096, 0.02], [0.192, 0.055, 0.287], 0xffbc3a)?;
    m.brick([0., 0., 0.182], [0.236, 0.202, 0.061], 0x414758)?;
    m.brick([0., 0., 0.224], [0.195, 0.177, 0.032], 0x202431)?;
    for i in -2..=2 {
        m.brick(
            [0., i as f32 * 0.026, 0.246],
            [0.145, 0.011, 0.016],
            0x505764,
        )?;
    }
    for i in 0..5 {
        m.brick(
            [-0.129, 0.018, 0.022 + i as f32 * 0.023],
            [0.015, 0.084, 0.011],
            0x393438,
        )?;
        m.brick(
            [-0.064 + i as f32 * 0.032, 0.129, 0.092],
            [0.015, 0.01, 0.054],
            0x564739,
        )?;
    }
    // A cut-depth gauge, exposed bolts, side handle, sleeve and glove.
    m.brick([0., 0.132, -0.032], [0.138, 0.028, 0.078], 0x323840)?;
    for i in -2..=2 {
        m.brick(
            [i as f32 * 0.022, 0.149, -0.032],
            [0.014, 0.007, 0.04],
            if i == 2 { 0xff5c35 } else { 0x74fcd9 },
        )?;
    }
    for x in [-0.087, 0.087] {
        m.brick([x, 0.13, 0.096], [0.013, 0.012, 0.015], 0x969897)?;
    }
    m.brick([-0.171, -0.035, -0.084], [0.17, 0.048, 0.054], 0x28313d)?;
    m.brick([-0.247, -0.153, -0.085], [0.058, 0.29, 0.067], 0x232531)?;
    m.brick([-0.241, -0.216, -0.015], [0.123, 0.12, 0.219], 0x355569)?;
    m.brick([-0.249, -0.186, -0.056], [0.13, 0.062, 0.09], 0xe0782d)?;
    for i in 0..4 {
        m.brick(
            [-0.244, -0.06 - i as f32 * 0.034, -0.112],
            [0.112, 0.031, 0.083],
            0x51423d,
        )?;
    }
    m.brick([-0.203, -0.093, -0.071], [0.042, 0.084, 0.063], 0x795a4e)?;
    m.finish()
}

pub fn pin() -> LogicResult<MeshVisual3d> {
    let mut m = Model::default();
    m.brick([0., 0., 0.], [1.13, 0.25, 1.08], 0x142f3d)?;
    m.brick([0., 0.21, 0.], [0.89, 0.2, 0.85], 0x59ffd9)?;
    m.brick([0., 0.21, -0.61], [0.44, 0.2, 0.55], 0xfff4bf)?;
    m.finish()
}

// Enamel bay numbers. Each plate belongs to the roof cell behind it.
fn stencil(m: &mut Model, [x, y, z]: [f32; 3], number: usize) -> LogicResult {
    let digits = [
        [7, 5, 5, 5, 7],
        [2, 6, 2, 2, 7],
        [7, 1, 7, 4, 7],
        [7, 1, 7, 1, 7],
    ];
    m.brick([x, y, z], [1.14, 0.74, 0.088], 0x233240)?;
    for (side, digit) in [0, number].into_iter().enumerate() {
        for (row, bits) in digits[digit].iter().enumerate() {
            for col in 0..3 {
                if bits & (4 >> col) != 0 {
                    m.brick(
                        [
                            x - 0.35 + side as f32 * 0.46 + col as f32 * 0.12,
                            y + 0.24 - row as f32 * 0.12,
                            z + 0.062,
                        ],
                        [0.123, 0.123, 0.042],
                        0xffe5ac,
                    )?;
                }
            }
        }
    }
    Ok(())
}

pub fn core() -> LogicResult<MeshVisual3d> {
    let mut m = Model::default();
    // A bright cartridge caged between two offset metal end plates.
    m.brick([0., 0., 0.], [0.83, 1.09, 0.83], 0xff1789)?;
    for h in [-0.57, 0.57] {
        m.brick([0., h, 0.], [1.01, 0.22, 1.01], 0x572149)?;
        m.brick([0., h, 0.], [1.045, 0.088, 1.045], 0xff6bcf)?;
    }
    for side in [-1., 1.] {
        m.brick([side * 0.428, 0., 0.], [0.06, 0.66, 0.34], 0xfff3dd)?;
        m.brick([0., 0., side * 0.428], [0.34, 0.66, 0.06], 0xfff3dd)?;
        for j in [-1., 1.] {
            m.brick([side * 0.40, 0., j * 0.40], [0.105, 1.02, 0.105], 0xff79bf)?;
        }
    }
    m.brick([0., 0.704, 0.], [0.79, 0.08, 0.79], 0xff2584)?;
    m.brick([0., 0.76, 0.], [0.48, 0.08, 0.48], 0xfff3dd)?;
    m.finish()
}
