//! Fixed-step simulation. No draw calls or renderer handles live here.
use sim_logic::prelude::{Resource, Vec2};
use std::collections::HashMap;

pub const START: Vec2 = Vec2::new(-10.0, 4.0);
pub const SHIFT: f32 = 35.0;
pub const RANGE: f32 = 6.8;
pub const BLAST_RADIUS: f32 = 2.35;
pub const MAX_DEBRIS: usize = 192;
pub const SPEED: f32 = 7.0;
const GRAVITY: f32 = 22.0;
const PICKUP: f32 = 1.55;

// X and Z run along the quay. Y is up. An integer Y names the block's base.
pub type Cell = [i32; 3];
pub type Point = [f32; 3];

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Pier,
    Wall,
    Window,
    Roof,
    Vent,
    Cargo,
    Fuel,
}

#[derive(Clone, Copy)]
pub struct Block {
    pub cell: Cell,
    pub kind: Kind,
    pub color: u32,
}

impl Block {
    pub fn center(self) -> Point {
        let [x, y, z] = self.cell;
        [x as f32, y as f32 + 0.5, z as f32]
    }
}

#[derive(Clone, Copy)]
pub struct Core {
    pub base: Vec2,
    pub height: f32,
    speed: f32,
    pub taken: bool,
}

#[derive(Clone, Copy)]
pub struct Fragment {
    pub at: Point,
    pub velocity: Point,
    pub size: f32,
    pub angle: f32,
    spin: f32,
    pub age: f32,
    pub color: u32,
}

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum Phase {
    Ready,
    Alarm,
    Escaped,
    Late,
    Free,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Tool {
    Drill,
    Blast,
}

#[derive(Resource, Clone)]
pub struct Job {
    pub phase: Phase,
    pub rover: Vec2,
    pub heading: f32,
    pub blocks: Vec<Block>,
    pub cores: [Core; 3],
    pub debris: Vec<Fragment>,
    pub seconds_left: f32,
    pub collateral: u32,
    pub removed: usize,
    pub collapsed: usize,
    pub revision: u64,
    pub clock: f32,
    pub cooldown: f32,
    pub notice: &'static str,
    notice_time: f32,
}

// Three elevated workshops. Each roof rests on two independent supports.
const HALLS: [(i32, i32, i32, u32); 3] = [
    (-10, -1, 4, 0xffab28),
    (0, -3, 5, 0x27ccbe),
    (10, -1, 4, 0xff6253),
];

impl Job {
    pub fn new() -> Self {
        use Kind::*;
        let mut blocks = Vec::new();
        let mut block = |cell, kind, color| blocks.push(Block { cell, kind, color });
        for (cx, cz, roof, paint) in HALLS {
            for x in [-2, 2] {
                block([cx + x, 0, cz], Pier, 0xf88833);
                block([cx + x, 1, cz], Pier, 0x626882);
            }
            for y in 2..=roof {
                for x in -3i32..=3 {
                    for z in -1..=1 {
                        let (kind, color) = if y == roof {
                            (Roof, paint)
                        } else if y == 3 && x.abs() < 3 {
                            (Window, 0x355773)
                        } else if y == 2 {
                            (Wall, 0xe1e4d9)
                        } else {
                            (Wall, paint)
                        };
                        block([cx + x, y, cz + z], kind, color);
                    }
                }
            }
            block([cx - 2, roof + 1, cz], Vent, 0x627186);
            block([cx + 2, roof + 1, cz], Vent, 0x627186);
            if cx == 0 {
                for y in 0..3 {
                    block(
                        [cx + 2, roof + 2 + y, cz],
                        Wall,
                        if y == 1 { 0xffffff } else { 0xef6553 },
                    );
                }
            }
        }
        // Red tanks chain into nearby cargo. Every damaged crate costs money.
        for [x, z] in [
            [-14, 0],
            [-6, -1],
            [-4, -4],
            [4, -3],
            [6, 0],
            [14, -1],
            [13, 4],
            [-3, 5],
        ] {
            block([x, 0, z], Fuel, 0xff4644);
            block([x, 0, z - 1], Cargo, 0xbd8559);
            block([x, 1, z - 1], Cargo, 0xd5995a);
        }
        Self {
            phase: Phase::Ready,
            rover: START,
            heading: 0.0,
            blocks,
            cores: HALLS.map(|(x, z, roof, _)| Core {
                base: Vec2::new(x as f32, z as f32),
                height: roof as f32 + 1.0,
                speed: 0.0,
                taken: false,
            }),
            debris: Vec::new(),
            seconds_left: SHIFT,
            collateral: 0,
            removed: 0,
            collapsed: 0,
            revision: 0,
            clock: 0.0,
            cooldown: 0.0,
            notice: "",
            notice_time: 0.0,
        }
    }

    pub fn reset(&mut self, free: bool) {
        let next = self.revision.wrapping_add(1);
        *self = Self::new();
        self.revision = next;
        if free {
            self.phase = Phase::Free;
        }
    }

    pub fn collected(&self) -> usize {
        self.cores.iter().filter(|c| c.taken).count()
    }

    pub fn finished(&self) -> bool {
        matches!(self.phase, Phase::Late | Phase::Escaped)
    }

    pub fn in_range(&self, block: Block) -> bool {
        let [x, _, z] = block.center();
        (self.rover - Vec2::new(x, z)).length_squared() <= RANGE * RANGE
    }

    // Holding Space during a job is safe after a collapse. The keyboard tool
    // only points at foundations. In free mode every remaining block is fair game.
    pub fn nearest(&self) -> Option<usize> {
        let cost = |b: Block| {
            let [x, y, z] = b.center();
            let priority = if b.kind == Kind::Pier { 0.0 } else { 100.0 };
            (self.rover - Vec2::new(x, z)).length_squared() + y * y + priority
        };
        self.blocks
            .iter()
            .enumerate()
            .filter(|(_, b)| {
                self.in_range(**b)
                    && (self.phase == Phase::Free || (b.kind == Kind::Pier && b.cell[1] == 0))
            })
            .min_by(|(_, a), (_, b)| cost(**a).total_cmp(&cost(**b)))
            .map(|(index, _)| index)
    }

    fn notify(&mut self, message: &'static str) {
        self.notice = message;
        self.notice_time = 1.15;
    }

    pub fn tick(&mut self, dt: f32, direction: Vec2, action: Option<(Tool, Option<usize>)>) {
        if self.finished() {
            return;
        }
        self.clock += dt;
        self.cooldown = (self.cooldown - dt).max(0.0);
        self.notice_time -= dt;
        if self.notice_time <= 0.0 {
            self.notice = "";
        }
        if self.phase == Phase::Alarm {
            self.seconds_left = (self.seconds_left - dt).max(0.0);
            if self.seconds_left <= 0.0 {
                self.phase = Phase::Late;
                return;
            }
        }

        self.drive(direction, dt);
        if let Some((tool, index)) = action
            && self.cooldown <= 0.0
        {
            match index.and_then(|i| self.blocks.get(i).copied()) {
                Some(block) if self.in_range(block) => self.strike(tool, block),
                Some(_) => self.notify("Too far. Drive closer to the target."),
                None => self.notify("Aim at a block or approach a support and press Space."),
            }
        }
        self.fall(dt);
        if self.phase == Phase::Alarm
            && self.collected() == self.cores.len()
            && (self.rover - START).length() <= 1.75
        {
            self.phase = Phase::Escaped;
        }
    }

    fn drive(&mut self, direction: Vec2, dt: f32) {
        if direction == Vec2::ZERO {
            return;
        }
        self.heading = direction.x().atan2(direction.y());
        let step = direction * (dt * SPEED);
        // Slide along blocked axes. The rover fits beneath the raised floors.
        for delta in [Vec2::X * step.x(), Vec2::Y * step.y()] {
            let next = self.rover + delta;
            let blocked = self.blocks.iter().any(|b| {
                let [x, y, z] = b.center();
                y < 2.0 && (next.x() - x).abs() < 1.06 && (next.y() - z).abs() < 1.06
            });
            if !blocked && next.x().abs() <= 15.4 && next.y().abs() <= 6.4 {
                self.rover = next;
            }
        }
    }

    fn strike(&mut self, tool: Tool, target: Block) {
        if self.phase == Phase::Ready {
            self.phase = Phase::Alarm;
        }
        self.cooldown = if tool == Tool::Drill { 0.20 } else { 0.80 };
        let radius = if tool == Tool::Drill {
            0.0
        } else {
            BLAST_RADIUS
        };
        let mut waves = vec![(target.cell, radius)];
        let mut broken = Vec::new();

        // A tank is removed before its secondary wave runs. Chains terminate
        // even when two tanks are close enough to ignite each other.
        while let Some(([x, y, z], radius)) = waves.pop() {
            self.blocks.retain(|block| {
                let [a, b, c] = block.cell;
                let distance = (a - x).pow(2) + (b - y).pow(2) + (c - z).pow(2);
                if distance as f32 > radius * radius {
                    return true;
                }
                if block.kind == Kind::Fuel {
                    waves.push((block.cell, 2.7));
                }
                broken.push(*block);
                false
            });
        }
        for block in broken {
            self.shatter(block, true);
        }

        let fallen = unsupported(&self.blocks);
        self.collapsed += fallen.len();
        for index in fallen.into_iter().rev() {
            let block = self.blocks.swap_remove(index);
            self.shatter(block, false);
        }
        self.revision = self.revision.wrapping_add(1);
    }

    fn shatter(&mut self, block: Block, direct: bool) {
        self.removed += 1;
        if block.kind == Kind::Cargo {
            self.collateral += 100;
            self.notify("Cargo destroyed. $100 deducted per crate.");
        }
        // Deterministic kicks make it possible to replay the same hit in tests.
        let seed = self.removed as f32 * 2.39996;
        for i in 0..if direct { 3 } else { 1 } {
            if self.debris.len() == MAX_DEBRIS {
                self.debris.remove(0);
            }
            let angle = seed + i as f32 * 2.1;
            let impulse = if direct { 4.8 } else { 1.0 };
            self.debris.push(Fragment {
                at: block.center(),
                velocity: [
                    angle.cos() * impulse,
                    impulse + angle.sin(),
                    angle.sin() * impulse,
                ],
                size: if direct { 0.32 } else { 0.86 },
                age: 0.0,
                angle: 0.0,
                spin: angle.cos() * 6.0,
                color: if i == 2 { 0xffdd54 } else { block.color },
            });
        }
    }

    fn fall(&mut self, dt: f32) {
        self.debris.retain_mut(|d| {
            d.age += dt;
            d.angle += d.spin * dt;
            d.velocity[1] -= GRAVITY * dt;
            for i in 0..3 {
                d.at[i] += d.velocity[i] * dt;
            }
            if d.at[0].abs() > 16.8 || d.at[2].abs() > 7.8 {
                return d.at[1] > -1.5 && d.age < 2.25;
            }
            if d.at[1] < d.size * 0.5 {
                d.at[1] = d.size * 0.5;
                d.velocity[1] *= -0.32;
                d.velocity[0] *= 0.71;
                d.velocity[2] *= 0.71;
                d.spin *= 0.76;
            }
            d.age < 2.25
        });

        let mut picked = false;
        for core in &mut self.cores {
            if core.taken {
                continue;
            }
            let floor = self
                .blocks
                .iter()
                .filter(|b| b.cell[0] as f32 == core.base.x() && b.cell[2] as f32 == core.base.y())
                .map(|b| b.cell[1] + 1)
                .max()
                .unwrap_or(0) as f32;
            core.speed += GRAVITY * dt;
            core.height = (core.height - core.speed * dt).max(floor);
            if core.height == floor {
                core.speed = 0.0;
            }
            if core.height == 0.0 && (self.rover - core.base).length() <= PICKUP {
                core.taken = true;
                picked = true;
            }
        }
        if picked {
            self.notify("Core secured!");
        }
    }
}

/// Flood from ground blocks through shared faces. Corner contact alone carries
/// no load. Return ascending indices so removal can proceed from the back.
pub fn unsupported(blocks: &[Block]) -> Vec<usize> {
    let mut connected = vec![false; blocks.len()];
    let mut pending = Vec::new();
    let mut by_cell = HashMap::new();
    for (index, block) in blocks.iter().enumerate() {
        by_cell.insert(block.cell, index);
        if block.cell[1] == 0 {
            pending.push(block.cell);
            connected[index] = true;
        }
    }
    while let Some([x, y, z]) = pending.pop() {
        for neighbor in [
            [x + 1, y, z],
            [x - 1, y, z],
            [x, y + 1, z],
            [x, y - 1, z],
            [x, y, z + 1],
            [x, y, z - 1],
        ] {
            if let Some(&index) = by_cell.get(&neighbor)
                && !connected[index]
            {
                pending.push(neighbor);
                connected[index] = true;
            }
        }
    }
    connected
        .iter()
        .enumerate()
        .filter_map(|(i, ok)| (!ok).then_some(i))
        .collect()
}
