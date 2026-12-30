//! Campaign rules. Province indices are stable for one map, independent of ECS entity IDs.

use super::map::{Atlas, COUNT, TOWNS};
use sim_logic::prelude::*;

pub const PLAYER: usize = 0;
pub const FREE: usize = 4;
pub const CAPITALS: [usize; 4] = [7, 12, 23, 27];
pub const GOAL: usize = 18;
pub const TRAVEL: u64 = 40;
pub const DAY: u64 = 120;
pub const RECRUIT_COST: u32 = 10;
pub const MILL_COST: u32 = 18;
pub const SQUAD: u32 = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Ready,
    Running,
    Paused,
    Victory,
    Defeat,
}

#[derive(Clone, Copy, Debug)]
pub struct Province {
    pub owner: usize,
    pub troops: u32,
    pub mill: bool,
    pub linked: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct March {
    pub owner: usize,
    pub target: usize,
    pub troops: u32,
    pub arrival: u64,
}

#[derive(Resource, Clone)]
pub struct Campaign {
    pub tiles: [Province; COUNT],
    pub steel: [u32; 4],
    pub routes: [Option<March>; COUNT],
    pub selected: usize,
    pub percent: u32,
    pub speed: u8,
    pub phase: Phase,
    pub tick: u64,
    pub message: String,
}

impl Campaign {
    pub fn new(map: &Atlas) -> Self {
        let mut state = Self {
            tiles: std::array::from_fn(|i| Province {
                owner: FREE,
                troops: 4 + (i as u32 * 5) % 7,
                mill: [8, 17, 19, 26].contains(&i),
                linked: false,
            }),
            steel: [24; 4],
            routes: [None; COUNT],
            selected: CAPITALS[PLAYER],
            percent: 75,
            speed: 1,
            phase: Phase::Ready,
            tick: 0,
            message:
                "Click Aster east of Veyra or press Enter to take its mill and start the clock."
                    .into(),
        };
        for (side, homes) in [
            [0, 6, 7, 15],
            [5, 11, 12, 13],
            [22, 23, 30, 31],
            [27, 28, 33, 34],
        ]
        .into_iter()
        .enumerate()
        {
            for i in homes {
                let capital = i == CAPITALS[side];
                state.tiles[i] = Province {
                    owner: side,
                    troops: if capital { 34 } else { 16 },
                    mill: capital,
                    linked: false,
                };
            }
        }
        state.reconnect(map);
        state
    }

    pub fn finished(&self) -> bool {
        matches!(self.phase, Phase::Victory | Phase::Defeat)
    }

    pub fn army_size(&self, side: usize) -> u32 {
        let garrisons: u32 = self
            .tiles
            .iter()
            .filter(|p| p.owner == side)
            .map(|p| p.troops)
            .sum();
        let marching: u32 = self
            .routes
            .iter()
            .flatten()
            .filter(|a| a.owner == side)
            .map(|a| a.troops)
            .sum();
        garrisons + marching
    }

    pub fn linked_count(&self, side: usize) -> usize {
        self.tiles
            .iter()
            .filter(|p| p.owner == side && p.linked)
            .count()
    }

    pub fn income(&self, side: usize) -> u32 {
        self.tiles
            .iter()
            .filter(|p| p.owner == side && p.linked)
            .map(|p| if p.mill { 4 } else { 1 })
            .sum()
    }

    // Only a path through provinces of the same color can carry supplies.
    pub fn reconnect(&mut self, map: &Atlas) {
        for tile in &mut self.tiles {
            tile.linked = false;
        }
        for (side, &capital) in CAPITALS.iter().enumerate() {
            if self.tiles[capital].owner != side {
                continue;
            }
            let mut pending = vec![capital];
            self.tiles[capital].linked = true;
            while let Some(from) = pending.pop() {
                for (to, tile) in self.tiles.iter_mut().enumerate() {
                    if tile.owner == side && !tile.linked && map.borders[from][to] {
                        tile.linked = true;
                        pending.push(to);
                    }
                }
            }
        }
    }

    pub fn guard(&self, target: usize) -> u32 {
        let tile = self.tiles[target];
        let capital = CAPITALS.get(tile.owner) == Some(&target);
        tile.troops + if capital { 4 } else { 0 }
    }

    pub fn column(&self, from: usize, percent: u32) -> u32 {
        let available = self.tiles[from].troops - 1;
        if available == 0 {
            0
        } else {
            (available * percent / 100).max(1)
        }
    }

    pub fn buy(&mut self, side: usize, at: usize, mill: bool) -> Result<(), &'static str> {
        let tile = &mut self.tiles[at];
        if tile.owner != side || !tile.linked {
            return Err("Reconnect this province to your capital first.");
        }
        let price = if mill { MILL_COST } else { RECRUIT_COST };
        if mill && tile.mill {
            return Err("This province already has a mill.");
        }
        if self.steel[side] < price {
            return Err("Not enough steel. Income arrives at the start of each day.");
        }
        if mill {
            tile.mill = true;
        } else {
            tile.troops += SQUAD;
        }
        self.steel[side] -= price;
        Ok(())
    }

    pub fn march(
        &mut self,
        map: &Atlas,
        from: usize,
        to: usize,
        percent: u32,
    ) -> Result<(), &'static str> {
        if !map.borders[from][to] {
            return Err("No crossing. Choose a highlighted neighbor.");
        }
        let source = self.tiles[from];
        if source.owner == FREE || (!source.linked && self.tiles[to].owner != source.owner) {
            return Err("Cut off. Transfer to a friendly neighbor or reconnect your line.");
        }
        if self.routes[from].is_some() {
            return Err("One army from here is already marching.");
        }
        let troops = self.column(from, percent);
        if troops == 0 {
            return Err("Keep one defender at home. Recruit more troops with Q.");
        }
        self.tiles[from].troops -= troops;
        self.routes[from] = Some(March {
            owner: source.owner,
            target: to,
            troops,
            arrival: self.tick + TRAVEL,
        });
        if self.phase == Phase::Ready {
            self.phase = Phase::Running;
        }
        Ok(())
    }

    // The current garrison fights. Orders cannot lock in an old preview.
    fn arrive(&mut self, map: &Atlas, from: usize, army: March) {
        let to = army.target;
        let name = TOWNS[to].0;
        let defender = self.tiles[to].owner;
        if defender == army.owner {
            self.tiles[to].troops += army.troops;
            if army.owner == PLAYER {
                self.message = format!("{name} received {} reinforcements.", army.troops);
            }
            return;
        }
        let guard = self.guard(to);
        if army.troops <= guard {
            self.tiles[to].troops = self.tiles[to].troops.saturating_sub(army.troops).max(1);
            if army.owner == PLAYER {
                self.message = format!("{name} held. Reinforce or send another column.");
            } else if defender == PLAYER {
                self.message = format!("Your army held {name}.");
            }
            return;
        }

        self.tiles[to].owner = army.owner;
        self.tiles[to].troops = army.troops - guard;
        if army.owner == PLAYER {
            self.message = format!("{name} captured. Move fresh troops up from the rear.");
            if self.selected == from {
                self.selected = to;
            }
        } else if defender == PLAYER {
            self.message = format!("{name} fell to {}.", TOWNS[CAPITALS[army.owner]].0);
            if self.selected == to {
                self.selected = CAPITALS[PLAYER];
            }
        }
        if CAPITALS.get(defender) == Some(&to) {
            // A fallen capital dissolves the defeated faction's field armies.
            for tile in &mut self.tiles {
                if tile.owner == defender {
                    tile.owner = FREE;
                }
            }
            for order in &mut self.routes {
                if order.is_some_and(|army| army.owner == defender) {
                    *order = None;
                }
            }
        }
        self.reconnect(map);
        let last = CAPITALS
            .iter()
            .enumerate()
            .filter(|&(i, &c)| self.tiles[c].owner == i)
            .count()
            == 1;
        if self.tiles[CAPITALS[PLAYER]].owner != PLAYER
            || (army.owner != PLAYER && self.linked_count(army.owner) >= GOAL)
        {
            self.phase = Phase::Defeat;
            self.message = format!(
                "{} controls the coast. Press R to start a new campaign.",
                TOWNS[CAPITALS[army.owner]].0
            );
        } else if self.linked_count(PLAYER) >= GOAL || last {
            self.phase = Phase::Victory;
            self.message = "The coast belongs to Veyra. Press R for another campaign.".into();
        }
    }

    fn payday(&mut self) {
        for side in 0..CAPITALS.len() {
            self.steel[side] += self.income(side);
        }
        for tile in &mut self.tiles {
            if tile.owner == FREE {
                continue;
            }
            if !tile.linked {
                tile.troops = tile.troops.saturating_sub(1).max(1);
            } else if tile.mill {
                tile.troops += 1;
            }
        }
    }

    pub fn advance(&mut self, map: &Atlas) {
        for _ in 0..self.speed {
            if self.phase != Phase::Running {
                return;
            }
            self.tick += 1;
            for i in 0..COUNT {
                if let Some(army) = self.routes[i]
                    && army.arrival == self.tick
                {
                    self.routes[i] = None;
                    self.arrive(map, i, army);
                    if self.finished() {
                        return;
                    }
                }
            }
            if self.tick.is_multiple_of(DAY) {
                self.payday();
            }
            // Stagger decisions so three rivals do not all move in lockstep.
            for side in 1..CAPITALS.len() {
                if self.tick >= 2 * DAY && self.tick % DAY == side as u64 * 17 {
                    self.plan(map, side);
                }
            }
        }
    }

    fn plan(&mut self, map: &Atlas, side: usize) {
        let mut best = None;
        for (from, tile) in self.tiles.iter().enumerate() {
            if tile.owner != side || !tile.linked || self.routes[from].is_some() {
                continue;
            }
            for (to, target) in self.tiles.iter().enumerate() {
                if !map.borders[from][to] || target.owner == side {
                    continue;
                }
                let odds = self.column(from, 75) as i64 - i64::from(self.guard(to));
                let score = odds
                    + 6 * i64::from(target.mill)
                    + 9 * i64::from(CAPITALS.get(target.owner) == Some(&to));
                best = best.max(Some((score, from, to)));
            }
        }
        let Some((_, from, to)) = best else { return };
        let _ = self.buy(side, from, false);
        if self.column(from, 75) > self.guard(to) {
            let _ = self.march(map, from, to, 75);
        }
        if self.steel[side] >= MILL_COST + RECRUIT_COST {
            let _ = self.buy(side, from, true);
        }
    }
}
