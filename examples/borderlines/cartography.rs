//! Bake the mineral colors of the coast, shallow shelves and inland contours
//! once. The armies move on exactly the same cell grid as this chart.
use super::super::{
    Action, CELL,
    map::{Atlas, HEIGHT, WIDTH, index},
};
use sim_logic::prelude::*;

#[derive(Component, Clone, Copy)]
pub struct Region;

pub fn chart(
    app: &mut Application<Action>,
    map: &Atlas,
) -> LogicResult<Vec<(Region, ScreenImageVisual)>> {
    let mut pixels = Vec::with_capacity(1280 * 640 * 4);
    let mut relief_ink = Vec::with_capacity(1280 * 640 * 4);
    for y in 0..640 {
        for x in 0..1280 {
            let a = x as f32 / 10.;
            let b = y as f32 / 10.;
            let tx = x / CELL as usize;
            let ty = y / CELL as usize;
            let land = map.land[index(tx, ty)];
            let mut distance = 12.0_f32;
            // Distance to the edge of the nearest opposing cell.
            for j in ty.saturating_sub(4)..=(ty + 4).min(HEIGHT - 1) {
                for i in tx.saturating_sub(4)..=(tx + 4).min(WIDTH - 1) {
                    if map.land[index(i, j)] != land {
                        let dx = ((a * 2. - i as f32 - 0.4).abs() - 0.5).max(0.);
                        let dy = ((b * 2. - j as f32 - 0.4).abs() - 0.5).max(0.);
                        distance = distance.min(dx * dx + dy * dy);
                    }
                }
            }
            let shore = distance.sqrt();
            let ripple = (a * 0.34 + (b * 0.57).sin()).cos() + (b * 0.43 + (a * 0.19).sin()).sin();
            let seed = ((y * 1280 + x) as u32).wrapping_mul(0x9e37_79b1);
            let grain = ((seed ^ (seed >> 13)).wrapping_mul(0x85eb_ca77) >> 28) as u8;
            let rgb = if land {
                let relief = (ripple * 9. + (a * 2. + ripple * 3.).cos() * 3. + 23.) as u8;
                let line = if (ripple * 4.).fract().abs() < 0.075 {
                    12
                } else {
                    0
                };
                let shade = relief + grain - line.min(relief);
                if shore < 0.24 {
                    [255, 238, 186]
                } else if shore < 0.75 {
                    [236, 212, 157]
                } else {
                    [169 + shade, 172 + shade, 132 + shade]
                }
            } else {
                let glow = ((3.5 - shore) * 10. + ripple * 2. + 5.) as u8 + grain / 2;
                let grid = if x % 80 == 0 || y % 80 == 0 { 11 } else { 0 };
                let line = if (shore - 1.35).abs() < 0.065 || (shore - 2.85).abs() < 0.06 {
                    21
                } else {
                    grid
                };
                if shore < 0.2 {
                    [78, 166, 176]
                } else {
                    [9 + glow / 2 + line, 35 + glow + line, 57 + glow + line]
                }
            };
            // A transparent print above moving colors keeps ridges readable
            // after the last unclaimed cell disappears.
            let ink = if !land {
                [0, 0, 0, 0]
            } else {
                let slope = (ripple * 11. + (a * 2. + ripple * 5.).cos() * 6.) as i32;
                if (ripple * 3.).fract().abs() < 0.055 {
                    [44, 55, 35, 24]
                } else if slope > 0 {
                    [255, 255, 232, slope as u8 + grain]
                } else {
                    [29, 43, 45, (-slope) as u8 + grain]
                }
            };
            relief_ink.extend_from_slice(&ink);
            pixels.extend_from_slice(&[rgb[0], rgb[1], rgb[2], 255]);
        }
    }
    let image = app.register_image_rgba8(1280, 640, &pixels)?;
    let mut visual = ScreenImageVisual::new(
        image,
        LogicalScreenPosition::new(0., 0.),
        LogicalScreenVector::new(1280., 640.),
    )?;
    visual.set_layer(Layer::new(-2));
    let relief = app.register_image_rgba8(1280, 640, &relief_ink)?;
    let mut ink = ScreenImageVisual::new(
        relief,
        LogicalScreenPosition::new(0., 0.),
        LogicalScreenVector::new(1280., 640.),
    )?;
    ink.set_layer(Layer::new(0));
    ink.set_draw_order_depth(3000.)?;
    Ok(vec![(Region, visual), (Region, ink)])
}
