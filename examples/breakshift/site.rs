//! The art is built from reusable box models at startup. Only the destructible
//! building mesh needs rebuilding after the simulation removes blocks.
use super::geometry::Model;
use crate::model::{Block, Kind, START};
use sim_logic::prelude::*;

pub fn quay() -> LogicResult<MeshVisual3d> {
    let mut m = Model::default();
    // Broken reflections, a concrete wharf, dark steel fenders and tide marks.
    m.brick([0.0, -1.7, 0.0], [100.0, 0.5, 80.0], 0x167e99)?;
    for i in 0..390 {
        let x = ((i * 283) % 491) as f32 * 0.1 - 24.5;
        let z = ((i * 97) % 467) as f32 * 0.1 - 24.0;
        let tint = [0x1c94a7, 0x176881, 0x40b2bb, 0x289aa8][i % 4];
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
            let tint = [0x9095a2, 0x939baa, 0x9ba2ae, 0x9299a5][(col * 7 + row * 3) % 4];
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
    m.brick([0.0, 0.007, 3.55], [32.0, 0.014, 3.55], 0x4d5c72)?;
    for z in [1.98, 5.16] {
        m.brick([0.0, 0.021, z], [32.0, 0.018, 0.075], 0xc5d1d2)?;
    }
    for i in -9..=9 {
        m.brick([i as f32 * 1.7, 0.016, 3.55], [0.92, 0.01, 0.09], 0xf5ca72)?;
    }
    for x in [-10.0, 0.0, 10.0] {
        let z = if x == 0.0 { -3.0 } else { -1.0 };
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
    crane(&mut m, -15.0, -7.1, 1.0)?;
    crane(&mut m, 15.0, -7.1, -1.0)?;
    tugboat(&mut m, -13.8, 11.2)?;
    m.finish()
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
    for &b in blocks {
        let [x, y, z] = b.center();
        let p = b.color;
        match b.kind {
            Kind::Pier => {
                m.brick([x, y, z], [0.97, 1.0, 0.97], p)?;
                for h in [-0.32, 0.15] {
                    m.brick([x, y + h, z], [1.02, 0.19, 1.02], 0x26344a)?;
                }
            }
            Kind::Wall => {
                m.brick([x, y, z], [0.988, 0.988, 0.988], p)?;
                m.brick([x, y - 0.3, z + 0.5], [0.97, 0.065, 0.03], 0x8b9aa0)?;
            }
            Kind::Roof => {
                m.brick([x, y, z], [0.99, 0.99, 0.99], p)?;
                m.brick([x, y + 0.52, z], [0.92, 0.065, 0.91], 0x555f73)?;
                m.brick([x, y + 0.565, z], [0.83, 0.035, 0.73], 0x6e798a)?;
            }
            Kind::Window => {
                m.brick([x, y, z], [0.99, 0.985, 0.99], p)?;
                m.brick([x, y + 0.05, z + 0.5], [0.84, 0.70, 0.05], 0x61c2e0)?;
                m.brick([x, y + 0.25, z + 0.53], [0.84, 0.15, 0.025], 0xb7f5ef)?;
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
        if b.cell[1] == 2 {
            // Raised floors cast one slab of painted shadow per surviving tile.
            m.brick([x + 0.34, 0.035, z + 0.27], [1.0, 0.016, 1.0], 0x35425d)?;
        }
    }
    m.asset()
}

pub fn rover() -> LogicResult<MeshVisual3d> {
    let mut m = Model::default();
    m.brick([0.0, 0.40, 0.0], [1.28, 0.48, 1.62], 0x262e41)?;
    m.brick([0.0, 0.69, 0.0], [1.19, 0.34, 1.50], 0xffd337)?;
    for x in [-0.64, 0.64] {
        m.brick([x, 0.35, 0.0], [0.33, 0.66, 1.7], 0x1a2339)?;
        for i in -3..=3 {
            m.brick([x, 0.38, i as f32 * 0.24], [0.37, 0.68, 0.12], 0x364257)?;
        }
        m.brick([x * 0.68, 0.68, 0.80], [0.23, 0.16, 0.13], 0xfcffce)?;
    }
    m.brick([0.0, 1.0, -0.16], [0.98, 0.55, 0.93], 0x23d9c2)?;
    m.brick([0.0, 1.08, -0.12], [1.0, 0.28, 0.94], 0x172d46)?;
    m.brick([0.0, 1.36, -0.16], [1.1, 0.22, 1.05], 0xfff3c8)?;
    m.brick([0.0, 1.57, -0.17], [0.25, 0.22, 0.22], 0xff8141)?;
    m.finish()
}

pub fn core() -> LogicResult<MeshVisual3d> {
    let mut m = Model::default();
    m.brick([0.0, 0.0, 0.0], [1.03, 1.03, 1.03], 0xff2696)?;
    m.brick([0.0, 0.0, 0.0], [1.08, 0.23, 1.08], 0xffb5d9)?;
    m.brick([0.0, 0.53, 0.0], [0.81, 0.075, 0.81], 0xff78d8)?;
    m.brick([0.0, 0.59, 0.0], [0.47, 0.075, 0.47], 0xfff3df)?;
    m.finish()
}
