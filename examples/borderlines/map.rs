//! One cell is both a unit of territory and a mouse target.
use sim_logic::prelude::*;

pub const WIDTH: usize = 256;
pub const HEIGHT: usize = 128;
pub const CELLS: usize = WIDTH * HEIGHT;
pub const SIDES: usize = 12;
pub const FREE: usize = SIDES;
pub const SEA: usize = FREE + 1;
pub const STARTS: [(usize, usize); SIDES] = [
    (107, 59),
    (37, 51),
    (71, 23),
    (119, 21),
    (163, 29),
    (199, 55),
    (227, 89),
    (173, 99),
    (129, 105),
    (83, 95),
    (39, 93),
    (153, 67),
];

pub const fn index(x: usize, y: usize) -> usize {
    y * WIDTH + x
}
pub fn neighbors(p: usize) -> [usize; 4] {
    [p - 1, p + 1, p - WIDTH, p + WIDTH]
}

pub fn distance(a: usize, b: usize) -> i32 {
    let x = (a % WIDTH) as i32 - (b % WIDTH) as i32;
    let y = (a / WIDTH) as i32 - (b / WIDTH) as i32;
    x * x + y * y
}

#[derive(Resource, Clone)]
pub struct Atlas {
    pub land: Vec<bool>,
    pub size: usize,
}

impl Atlas {
    pub fn new() -> Self {
        // A chain of overlapping headlands. Smooth large waves cut the bays,
        // then short waves roughen the coastline at cell scale.
        let mut coast = vec![false; CELLS];
        for y in 2..HEIGHT - 2 {
            for x in 2..WIDTH - 2 {
                let u = x as f32 * 0.5;
                let v = y as f32 * 0.5;
                let edge = 1.55 * (u * 0.56 + v * 0.22).cos()
                    + 0.9 * (v * 0.89 - u * 0.51).sin()
                    + 0.6 * (u * 1.84 + v * 1.27).cos()
                    + 0.37 * (u * 4.7 - v * 3.2).sin();
                let inside = |cx: f32, cy: f32, w: f32, h: f32| {
                    ((u - cx) / w).powi(2) + ((v - cy) / h).powi(2) < 1. + edge / h
                };
                let mainland = inside(16., 24., 13., 10.)
                    || inside(25., 32., 13., 22.)
                    || inside(35., 14., 12., 12.)
                    || inside(51., 18., 21., 10.)
                    || inside(58., 11., 12., 9.)
                    || inside(51., 31., 22., 15.)
                    || inside(23., 48., 20., 9.)
                    || inside(43., 49., 15., 12.)
                    || inside(61., 53., 20., 8.)
                    || inside(79., 36., 14., 23.)
                    || inside(81., 14., 17., 12.)
                    || inside(94., 27., 19., 9.)
                    || inside(105., 38., 8., 15.)
                    || inside(110., 47., 15., 10.)
                    || inside(87., 50., 17., 8.);
                let inlet = inside(38., 32., 5., 4.)
                    || inside(88., 29., 4., 3.)
                    || inside(61., 40., 8., 6.)
                    || inside(91., 41., 6., 4.)
                    || inside(16., 37., 5., 3.)
                    || inside(47., 7., 5., 5.);
                coast[index(x, y)] = mainland && !inlet;
            }
        }
        // Only keep land reachable by a four-way walk from the player.
        let mut land = vec![false; CELLS];
        let home = index(STARTS[0].0, STARTS[0].1);
        let mut pending = vec![home];
        land[home] = true;
        let mut size = 0;
        while let Some(p) = pending.pop() {
            size += 1;
            for q in neighbors(p) {
                if coast[q] && !land[q] {
                    land[q] = true;
                    pending.push(q);
                }
            }
        }
        Self { land, size }
    }
}
