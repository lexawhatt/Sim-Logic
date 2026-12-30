//! The same province mask drives the coastline, mouse picking and land borders.

use sim_logic::prelude::*;
use std::sync::Arc;

pub const WIDTH: usize = 960;
pub const HEIGHT: usize = 576;
pub const SEA: u8 = u8::MAX;
pub const COUNT: usize = 35;

// The label position is also the province's seed in the warped Voronoi map.
pub const TOWNS: [(&str, i32, i32); COUNT] = [
    ("Rill", 216, 96),
    ("Wren", 326, 78),
    ("Doverin", 422, 101),
    ("Loch", 534, 116),
    ("Cairn", 654, 91),
    ("Ostra", 759, 86),
    ("Forth", 117, 186),
    ("Veyra", 224, 188),
    ("Aster", 332, 179),
    ("Briar", 447, 202),
    ("Vale", 553, 200),
    ("Elm", 651, 177),
    ("Ordan", 756, 176),
    ("Fen", 849, 194),
    ("Cove", 87, 286),
    ("Glen", 186, 280),
    ("Oriel", 288, 277),
    ("Tarn", 390, 298),
    ("Ford", 492, 283),
    ("Lune", 600, 276),
    ("Ash", 696, 269),
    ("Rook", 810, 287),
    ("Mere", 144, 390),
    ("Kest", 245, 380),
    ("Isen", 349, 392),
    ("Arden", 448, 396),
    ("Bell", 548, 377),
    ("Sorel", 661, 378),
    ("Fell", 761, 386),
    ("Eastport", 853, 392),
    ("Ivy", 219, 476),
    ("Pine", 324, 484),
    ("Larch", 435, 484),
    ("Alder", 552, 470),
    ("Linden", 661, 467),
];

// Inlets and channels are part of the rules. A road never jumps across water.
const COAST: &[(i32, i32)] = &[
    (65, 173),
    (168, 115),
    (177, 56),
    (238, 26),
    (287, 45),
    (337, 30),
    (429, 51),
    (476, 92),
    (550, 62),
    (581, 94),
    (647, 30),
    (693, 61),
    (761, 29),
    (815, 64),
    (803, 114),
    (902, 154),
    (895, 226),
    (839, 247),
    (878, 306),
    (805, 329),
    (902, 354),
    (914, 420),
    (851, 446),
    (754, 437),
    (702, 505),
    (655, 527),
    (608, 487),
    (541, 524),
    (478, 468),
    (448, 543),
    (321, 522),
    (232, 543),
    (173, 510),
    (175, 456),
    (72, 407),
    (118, 346),
    (30, 312),
    (65, 231),
    (125, 238),
];

#[derive(Resource, Clone)]
pub struct Atlas {
    pub pixels: Arc<[u8]>,
    pub borders: [[bool; COUNT]; COUNT],
}

impl Atlas {
    pub fn new() -> Self {
        let mut mask = vec![SEA; WIDTH * HEIGHT];
        // Redraw the regular bisectors as valleys and ridges. Sampling an
        // integer silhouette here also gives every shared coast a single owner.
        let shore: Vec<Vec<(i32, i32)>> = (0..HEIGHT as i32).map(coast_intervals).collect();
        for y in 0..HEIGHT {
            let v = y as f32;
            for x in 0..WIDTH {
                let u = x as f32;
                let a = (u + bend(v, u)) as i32;
                let b = (v + bend(u, v)) as i32;
                if !shore
                    .get(b as usize)
                    .is_some_and(|row| row.iter().any(|&(l, r)| a >= l && a < r))
                {
                    continue;
                }
                let mut best = i32::MAX;
                for (i, &(_, cx, cy)) in TOWNS.iter().enumerate() {
                    let distance = (a - cx).pow(2) + (b - cy).pow(2);
                    if distance < best {
                        best = distance;
                        mask[y * WIDTH + x] = i as u8;
                    }
                }
            }
        }

        // Discard disconnected slivers and measure borders in actual texels.
        let mut pixels = vec![SEA; mask.len()];
        for (i, &(_, x, y)) in TOWNS.iter().enumerate() {
            let start = y as usize * WIDTH + x as usize;
            let mut pending = vec![start];
            pixels[start] = i as u8;
            while let Some(p) = pending.pop() {
                for q in [p - 1, p + 1, p - WIDTH, p + WIDTH] {
                    if pixels[q] == SEA && mask[q] == i as u8 {
                        pixels[q] = i as u8;
                        pending.push(q);
                    }
                }
            }
        }
        let mut lengths = [[0; COUNT]; COUNT];
        for (p, &id) in pixels.iter().enumerate().filter(|(_, id)| **id != SEA) {
            for other in [pixels[p + 1], pixels[p + WIDTH]] {
                if other != SEA && other != id {
                    lengths[id as usize][other as usize] += 1;
                    lengths[other as usize][id as usize] += 1;
                }
            }
        }
        // Tiny corner contacts do not make a usable crossing.
        let borders = lengths.map(|row| row.map(|length| length >= 14));
        Self {
            pixels: pixels.into(),
            borders,
        }
    }

    pub fn province_at(&self, x: usize, y: usize) -> Option<usize> {
        if x >= WIDTH || y >= HEIGHT {
            return None;
        }
        let tile = self.pixels[y * WIDTH + x];
        (tile != SEA).then_some(tile as usize)
    }
}

fn bend(x: f32, y: f32) -> f32 {
    10.0 * (x * 0.048 + y * 0.017).sin()
        + 5.0 * (x * 0.123 - y * 0.044).sin()
        + 2.4 * (x * 0.32 + y * 0.13).sin()
        + 1.4 * (x * 0.71 - y * 0.4).sin()
}

fn coast_intervals(y: i32) -> Vec<(i32, i32)> {
    let mut crossings = Vec::new();
    let mut start = COAST[COAST.len() - 1];
    for &(x2, y2) in COAST {
        let (x1, y1) = start;
        if (y1 > y) != (y2 > y) {
            crossings.push(x1 + (y - y1) * (x2 - x1) / (y2 - y1));
        }
        start = (x2, y2);
    }
    crossings.sort_unstable();
    crossings
        .chunks_exact(2)
        .map(|pair| (pair[0], pair[1]))
        .collect()
}
