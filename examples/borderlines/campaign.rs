//! An order picks a direction and a defender. Every tick its advancing edge
//! comes from the current ownership grid, so a counterattack can cut it off.
use super::map::*;
use sim_logic::prelude::*;

pub const PLAYER: usize = 0;
pub const GOAL: usize = 55;
pub const SECOND: u64 = 20;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Ready,
    Running,
    Paused,
    Victory,
    Defeat,
}

#[derive(Clone, Copy, Debug)]
pub struct Wave {
    pub target: usize,
    pub focus: usize,
    pub strength: u32,
}

#[derive(Resource, Clone)]
pub struct Campaign {
    pub owner: Vec<usize>,
    pub area: [usize; SIDES],
    pub reserve: [u32; SIDES],
    pub waves: [Option<Wave>; SIDES],
    pub tick: u64,
    pub orders: u32,
    pub eliminated: u32,
    pub phase: Phase,
    pub percent: u32,
    pub message: &'static str,
    pub dragging: bool,
}

impl Campaign {
    pub fn new(map: &Atlas) -> Self {
        let mut owner: Vec<_> = map
            .land
            .iter()
            .map(|&land| if land { FREE } else { SEA })
            .collect();
        let mut area = [0; SIDES];
        // Give every home the same 276 cells. Distort the outer shoreline
        // differently at each start, keeping the center clear for its label.
        for (side, &(x, y)) in STARTS.iter().enumerate() {
            let home = index(x, y);
            let mut patch = Vec::new();
            for (p, &cell) in owner.iter().enumerate() {
                let radius = distance(p, home);
                if cell == FREE && radius < 320 {
                    let wobble = if radius < 45 {
                        0
                    } else {
                        let x = p % WIDTH;
                        let y = p / WIDTH;
                        let phase = side as f32 * 13.;
                        (27. * (0.48 * x as f32 + phase).sin()
                            + 21. * (0.52 * y as f32 - phase).cos()
                            + 12. * (0.81 * x as f32 + 0.33 * y as f32).cos())
                            as i32
                            + 65
                    };
                    patch.push((radius + wobble, p));
                }
            }
            patch.sort_unstable();
            for (_, p) in patch {
                if p == home || neighbors(p).iter().any(|&q| owner[q] == side) {
                    owner[p] = side;
                    area[side] += 1;
                    if area[side] == 276 {
                        break;
                    }
                }
            }
        }
        Self {
            owner,
            area,
            reserve: [1040; SIDES],
            waves: [None; SIDES],
            tick: 0,
            orders: 0,
            eliminated: 0,
            phase: Phase::Ready,
            percent: 40,
            dragging: false,
            message: "Click pale land or press Enter",
        }
    }

    pub fn finished(&self) -> bool {
        matches!(self.phase, Phase::Victory | Phase::Defeat)
    }

    pub fn income(&self, side: usize) -> u32 {
        let area = self.area[side] as u32;
        if area == 0 {
            return 0;
        }
        let balance = self.reserve[side];
        // The human starts in the middle with more exposed fronts. A modest
        // production advantage offsets that starting position against 11 bots.
        let cells_per_recruit = if side == PLAYER { 4 } else { 6 };
        (12 + area / cells_per_recruit + balance / 25).min((area * 6).saturating_sub(balance))
    }

    fn touches(&self, side: usize, target: usize) -> bool {
        self.owner.iter().enumerate().any(|(p, &owner)| {
            owner == side && neighbors(p).into_iter().any(|q| self.owner[q] == target)
        })
    }

    pub fn recall(&mut self, side: usize) {
        if let Some(wave) = self.waves[side].take() {
            self.reserve[side] += wave.strength;
        }
    }

    pub fn send(&mut self, side: usize, focus: usize, percent: u32) -> bool {
        let target = self.owner[focus];
        let issue = if target == SEA || target == side {
            Some("Choose land or a rival.")
        } else if !self.touches(side, target) {
            Some("No shared border. Grow closer.")
        } else if self.reserve[side] < 2 {
            Some("Let your reserve grow.")
        } else {
            None
        };
        if let Some(reason) = issue {
            if side == PLAYER {
                self.message = reason;
            }
            return false;
        }
        // Re-aiming carries the remaining expedition forward in full.
        let amount = (self.reserve[side] * percent / 100).max(1);
        self.reserve[side] -= amount;
        let strength = amount + self.waves[side].map_or(0, |w| w.strength);
        self.waves[side] = Some(Wave {
            target,
            focus,
            strength,
        });
        if side == PLAYER {
            self.orders += 1;
            self.message = "Click again to redirect.";
            if self.phase == Phase::Ready {
                self.phase = Phase::Running;
            }
        }
        true
    }

    fn push_front(&mut self, side: usize, mut wave: Wave) {
        // Favor compact borders and the direction of the pointer. Only cells
        // touching our land at the beginning of this pulse are eligible.
        let mut edge = Vec::new();
        for (p, &owner) in self.owner.iter().enumerate() {
            if owner != wave.target {
                continue;
            }
            let support = neighbors(p)
                .into_iter()
                .filter(|&q| self.owner[q] == side)
                .count() as i32;
            if support > 0 {
                let priority = distance(p, wave.focus) - support * 340
                    + ((p as u64 * 37 + self.tick) % 107) as i32;
                edge.push((priority, p));
            }
        }
        edge.sort_unstable();
        let foe = wave.target;
        let resistance = if foe == FREE {
            0
        } else {
            (self.reserve[foe] / self.area[foe].max(1) as u32).min(6)
        };
        let cost = if foe == FREE { 1 } else { 2 + resistance };
        let width = 20 + self.area[side] / 65;
        for &(_, p) in edge.iter().take(width) {
            if wave.strength < cost {
                break;
            }
            wave.strength -= cost;
            self.owner[p] = side;
            self.area[side] += 1;
            if foe != FREE {
                self.area[foe] -= 1;
                self.reserve[foe] = self.reserve[foe].saturating_sub(resistance + 1);
                if self.area[foe] == 0 {
                    self.reserve[foe] = 0;
                    self.waves[foe] = None;
                    self.eliminated += 1;
                }
            }
        }
        self.waves[side] = Some(wave);
        if edge.is_empty() || wave.strength < cost {
            self.recall(side);
            if side == PLAYER {
                self.message = "Click land or a touching rival.";
            }
        }
    }

    fn plan(&mut self, side: usize) {
        if self.area[side] == 0 || self.waves[side].is_some() {
            return;
        }
        // Pick open land first. Rotate each bot's preferred opponent so
        // twelve armies do not all pile onto the same weakened neighbor.
        let mut best = None;
        for (p, &owner) in self.owner.iter().enumerate() {
            if owner != side {
                continue;
            }
            for q in neighbors(p) {
                let foe = self.owner[q];
                if foe == SEA || foe == side {
                    continue;
                }
                let score = if foe == FREE {
                    0
                } else {
                    10 + ((self.tick / 127 * 71 + side as u64 * 17 + foe as u64 * 37) % 23) as u32
                };
                let choice = (score, (q as u64 * 137 + self.tick * 31) % 997, q);
                best = Some(best.map_or(choice, |v| std::cmp::min(v, choice)));
            }
        }
        if let Some((score, _, p)) = best {
            let fraction = if score == 0 { 30 } else { 25 };
            self.send(side, p, fraction);
        }
    }

    pub fn advance(&mut self, map: &Atlas) {
        if self.phase != Phase::Running {
            return;
        }
        self.tick += 1;
        if self.tick.is_multiple_of(SECOND) {
            for side in 0..SIDES {
                self.reserve[side] += self.income(side);
            }
        }
        for side in 1..SIDES {
            let grace = SECOND * 3;
            if self.tick >= grace && (self.tick - grace) % (95 + side as u64 * 2) == side as u64 * 2
            {
                self.plan(side);
            }
        }
        // Rotate priority on contested ground rather than favoring one color.
        for offset in 0..SIDES {
            let side = (offset + self.tick as usize) % SIDES;
            if let Some(wave) = self.waves[side] {
                self.push_front(side, wave);
            }
            if self.area[PLAYER] == 0 || self.area[side] * 100 >= map.size * GOAL {
                self.phase = if self.area[PLAYER] > 0 && side == PLAYER {
                    Phase::Victory
                } else {
                    Phase::Defeat
                };
                return;
            }
        }
    }
}
