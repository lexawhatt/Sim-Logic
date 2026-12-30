//! Fixed-step simulation. No draw calls or renderer handles live here.
use sim_logic::prelude::{Resource, Vec2};
use std::collections::HashMap;

pub const START: Vec2 = Vec2::new(-13.0, 5.5);
pub const SHIFT: f32 = 12.0;
pub const RANGE: f32 = 9.0;
pub const BLAST_RADIUS: f32 = 2.35;
pub const MAX_DEBRIS: usize = 192;
pub const SPEED: f32 = 7.0;
const GRAVITY: f32 = 22.0;
const PLAYER_HEIGHT: f32 = 1.8;
const PLAYER_RADIUS: f32 = 0.30;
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
    Gate,
    Siding,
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
    pub position: Vec2,
    pub survey: bool,
    pub guide: bool,
    pub impact: Option<(Point, f32)>,
    pub yaw: f32,
    pub pitch: f32,
    pub feet: f32,
    pub grounded: bool,
    vertical_speed: f32,
    pub stride: f32,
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
    (-10, -1, 4, 0xe78a3e),
    (0, -4, 6, 0x348f8a),
    (10, 0, 3, 0xb6413d),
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
            // Dispatch office, pump house and rail shed each have a different
            // footprint. The recovery point stays above the middle column.
            let width = if cx == 0 { 2 } else { 3 };
            for y in 2..=roof {
                for x in -width..=width {
                    for z in -2..=1 {
                        if cx != 0 && z == -2 && x > 0 {
                            continue;
                        }
                        if cx == 0 && y >= 4 && x == 2 {
                            continue;
                        }
                        let (kind, color) = match (cx, y) {
                            (_, y) if y == roof => (Roof, paint),
                            (-10, 3) if x != -3 && x < 2 => (Window, 0x233b4a),
                            (0, 3 | 5) if x % 2 == 0 => (Window, 0x2a4452),
                            (10, 2) if x > -2 && x < 2 => (Window, 0x18293a),
                            (_, 2) => (Wall, 0x6f7377),
                            _ => (Siding, paint),
                        };
                        block([cx + x, y, cz + z], kind, color);
                    }
                }
            }
            match cx {
                -10 => {
                    for x in -3..=-2 {
                        for z in -1..=0 {
                            block([cx + x, 5, cz + z], Siding, 0x44556a);
                            block([cx + x, 6, cz + z], Window, 0x234251);
                            block([cx + x, 7, cz + z], Roof, 0xe78a3e);
                        }
                    }
                    block([cx + 2, 5, cz], Vent, 0x97725e);
                }
                0 => {
                    for y in 7..=10 {
                        block(
                            [-2, y, cz - 1],
                            Wall,
                            if y % 2 == 0 { 0xba4738 } else { 0xe5c8a5 },
                        );
                    }
                    block([1, 7, cz], Vent, 0x7d838a);
                }
                _ => {
                    for x in -3..=3 {
                        for z in -1..=0 {
                            if x != 0 {
                                block([cx + x, 4, cz + z], Roof, 0x88342e);
                            }
                        }
                    }
                }
            }
        }
        // Cutting through these freight barriers opens a direct return lane.
        for x in [-5, 5] {
            for z in 0..=4 {
                block([x, 0, z], Gate, 0xc8582b);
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
            position: START,
            survey: false,
            guide: false,
            impact: None,
            yaw: 5.0_f32.atan2(6.5),
            pitch: 0.014,
            feet: 0.0,
            grounded: true,
            vertical_speed: 0.0,
            stride: 0.0,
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

    pub fn look(&mut self, delta: Vec2) {
        self.yaw = (self.yaw + delta.x()).rem_euclid(std::f32::consts::TAU);
        self.pitch = (self.pitch + delta.y()).clamp(-1.45, 1.45);
    }

    pub fn eye(&self) -> Point {
        [self.position.x(), self.feet + 1.62, self.position.y()]
    }

    pub fn forward(&self) -> Point {
        let (s, c) = self.yaw.sin_cos();
        let (up, horizontal) = self.pitch.sin_cos();
        [s * horizontal, up, -c * horizontal]
    }

    pub fn jump(&mut self) {
        if self.grounded {
            self.vertical_speed = 7.8;
            self.grounded = false;
        }
    }

    /// Intersect the center ray with solid cells. Keep the first surface,
    /// including a nearer obstacle in front of a high-value target.
    pub fn aim(&self) -> Option<(usize, f32)> {
        let eye = self.eye();
        let ray = self.forward();
        let mut selected = None;
        let mut depth = f32::INFINITY;
        'blocks: for (index, b) in self.blocks.iter().enumerate() {
            let center = b.center();
            let mut near = 0.0_f32;
            let mut far = f32::INFINITY;
            for i in 0..3 {
                let offset = center[i] - eye[i];
                if ray[i].abs() < 1e-7 {
                    if offset.abs() > 0.5 {
                        continue 'blocks;
                    }
                    continue;
                }
                let lo = (offset - 0.5) / ray[i];
                let hi = (offset + 0.5) / ray[i];
                near = near.max(lo.min(hi));
                far = far.min(lo.max(hi));
            }
            if near <= far && near < depth {
                depth = near;
                selected = Some((index, near));
            }
        }
        selected
    }

    pub fn walk_direction(&self, local: Vec2) -> Vec2 {
        let (s, c) = self.yaw.sin_cos();
        Vec2::new(c, s) * local.x() + Vec2::new(s, -c) * local.y()
    }

    fn notify(&mut self, message: &'static str) {
        self.notice = message;
        self.notice_time = 1.15;
    }

    pub fn tick(&mut self, dt: f32, direction: Vec2, action: Option<Tool>) {
        if self.finished() || self.guide || self.survey {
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

        self.walk(direction, dt);
        if let Some(tool) = action
            && self.cooldown <= 0.0
        {
            match self.aim() {
                Some((index, distance)) if distance <= RANGE => {
                    self.strike(tool, self.blocks[index], distance)
                }
                Some(_) => self.notify("Out of reach. Move closer."),
                None => self.notify("Aim at a wall, support or gate."),
            }
        }
        self.fall(dt);
        if self.phase == Phase::Alarm
            && self.collected() == self.cores.len()
            && self.feet == 0.0
            && (self.position - START).length() <= 1.75
        {
            self.phase = Phase::Escaped;
        }
    }

    fn walk(&mut self, direction: Vec2, dt: f32) {
        let step = direction * (dt * SPEED);
        let touches = |block: &Block, at: Vec2| {
            let [x, _, z] = block.center();
            (x - at.x()).abs() < 0.5 + PLAYER_RADIUS && (z - at.y()).abs() < 0.5 + PLAYER_RADIUS
        };
        // Resolve one axis at a time so glancing into a wall preserves motion
        // along its surface. Use only solids overlapping the player's height.
        for delta in [Vec2::X * step.x(), Vec2::Y * step.y()] {
            if delta == Vec2::ZERO {
                continue;
            }
            let next = self.position + delta;
            let blocked = self.blocks.iter().any(|b| {
                let bottom = b.cell[1] as f32;
                bottom < self.feet + PLAYER_HEIGHT && bottom + 1.0 > self.feet && touches(b, next)
            });
            if !blocked && next.x().abs() <= 15.5 && next.y().abs() <= 6.8 {
                self.position = next;
                if self.grounded {
                    self.stride += delta.length() * 1.6;
                }
            }
        }
        let mut floor = 0.0_f32;
        let mut ceiling = f32::INFINITY;
        for block in self.blocks.iter().filter(|b| touches(b, self.position)) {
            let bottom = block.cell[1] as f32;
            if bottom + 1.0 <= self.feet {
                floor = floor.max(bottom + 1.0);
            }
            if bottom >= self.feet + PLAYER_HEIGHT {
                ceiling = ceiling.min(bottom);
            }
        }
        self.vertical_speed -= GRAVITY * dt;
        let next = self.feet + self.vertical_speed * dt;
        self.feet = next.clamp(floor, (ceiling - PLAYER_HEIGHT).max(floor));
        self.grounded = self.feet == floor;
        if self.grounded || self.feet != next {
            self.vertical_speed = 0.0;
        }
    }

    fn strike(&mut self, tool: Tool, target: Block, distance: f32) {
        let eye = self.eye();
        let ray = self.forward();
        self.impact = Some(([0, 1, 2].map(|i| eye[i] + ray[i] * distance), self.clock));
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
                let open_gate =
                    target.kind == Kind::Gate && block.kind == Kind::Gate && a == target.cell[0];
                if !open_gate && distance as f32 > radius * radius {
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
        }
    }

    pub fn nearby(&self) -> Option<usize> {
        self.cores.iter().position(|c| {
            !c.taken
                && c.height == 0.0
                && self.feet < 0.5
                && (self.position - c.base).length() <= PICKUP
        })
    }

    // The player can stage every core on the ground before committing to a run.
    pub fn take(&mut self) {
        if self.finished() || self.guide || self.survey {
            return;
        }
        if let Some(index) = self.nearby() {
            self.cores[index].taken = true;
            if self.phase == Phase::Ready {
                self.phase = Phase::Alarm;
            }
            self.notify("Core locked in.");
        } else {
            self.notify("Move alongside a fallen core to load it.");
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
