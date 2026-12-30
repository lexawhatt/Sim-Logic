//! A single arena. Vec2 holds XZ, height is stored separately. +Y is height and heading zero faces -Z.
//! Everything that can cause damage advances on a fixed tick.
use sim_logic::prelude::*;
use std::f32::consts::TAU;

pub const MAGAZINE: u8 = 24;
pub const WAVES: u8 = 3;
pub const ROCKET_COST: f32 = 25.;
pub const MAX_ROCKETS: usize = 4;
pub const PADS: [Vec2; 2] = [Vec2::new(-7., -0.4), Vec2::new(7., -0.4)];
pub const GALLERY: f32 = 3.2;
pub const LEDGE: f32 = 8.8;
pub const MIN_Z: f32 = -7.5;
pub const MAX_Z: f32 = 2.5;

pub fn floor(p: Vec2) -> f32 {
    if p.x().abs() >= LEDGE && (MIN_Z..=MAX_Z).contains(&p.y()) {
        GALLERY
    } else {
        0.
    }
}
pub const MAX_DRONES: usize = 8;
pub const MAX_ORBS: usize = 32;
pub const MAX_BURSTS: usize = 10;
pub const TRENCHES: [f32; 2] = [-3.8, 3.8];
pub const BANK: f32 = 0.85;
pub const END: f32 = 10.;
pub const CHARGE: f32 = 2.5;
pub const EYE: f32 = 1.65;
pub const PYLONS: [Vec2; 4] = [
    Vec2::new(-7., -5.),
    Vec2::new(7., -5.),
    Vec2::new(-8.7, 4.),
    Vec2::new(8.7, 4.),
];
pub const CELLS: [Vec2; 4] = [
    Vec2::new(-10., 1.),
    Vec2::new(10., 1.),
    Vec2::new(-2., -11.),
    Vec2::new(2., -11.),
];

#[derive(Default)]
pub struct Intent {
    pub movement: Vec2,
    pub look: Vec2,
    pub fire: bool,
    pub reload: bool,
    pub jump: bool,
    pub rocket: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Phase {
    Ready,
    Live,
    Cleared,
    Down,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Blade,
    Gunner,
    Warden,
}

impl Kind {
    pub fn health(self) -> u8 {
        match self {
            Self::Blade => 2,
            Self::Gunner => 4,
            Self::Warden => 10,
        }
    }

    pub fn size(self) -> f32 {
        match self {
            Self::Blade => 0.85,
            Self::Gunner => 1.,
            Self::Warden => 1.5,
        }
    }
}

#[derive(Clone, Copy)]
pub struct Drone {
    pub p: Vec2,
    pub y: f32,
    pub hp: u8,
    pub kind: Kind,
    pub flash: f32,
    pub cooldown: f32,
    pub id: usize,
}

#[derive(Clone, Copy)]
pub struct Orb {
    pub p: Vec2,
    pub y: f32,
    pub vertical: f32,
    pub velocity: Vec2,
}

#[derive(Clone, Copy)]
pub struct Burst {
    pub p: Vec2,
    pub y: f32,
    pub age: f32,
    pub kill: bool,
}

#[derive(Resource)]
pub struct Match {
    pub phase: Phase,
    pub paused: bool,
    pub clock: f32,
    pub p: Vec2,
    pub yaw: f32,
    pub pitch: f32,
    pub hp: u8,
    pub energy: f32,
    pub jump: f32,
    pub velocity: Vec2,
    pub height: f32,
    pub vertical: f32,
    entered: [f32; 2],
    pub rocket_cooldown: f32,
    pub blast: f32,
    pub rockets: Vec<Orb>,
    pub charge: f32,
    pub hurt: f32,
    pub pickup: f32,
    pub magazine: u8,
    pub reload: f32,
    pub recoil: f32,
    pub hit: f32,
    pub frag: f32,
    pub walk: f32,
    pub wave: u8,
    pub break_time: f32,
    pub score: u32,
    pub drones: Vec<Drone>,
    pub orbs: Vec<Orb>,
    pub bursts: Vec<Burst>,
    pub cells: [f32; CELLS.len()],
}

impl Default for Match {
    fn default() -> Self {
        let mut game = Self {
            phase: Phase::Ready,
            paused: false,
            clock: 0.,
            p: Vec2::new(-1.92, 8.),
            yaw: 0.24_f32.atan(),
            pitch: 0.016,
            hp: 100,
            energy: 100.,
            jump: 0.,
            velocity: Vec2::ZERO,
            height: 0.,
            vertical: 0.,
            entered: [0.; 2],
            rocket_cooldown: 0.,
            blast: 0.,
            rockets: Vec::with_capacity(MAX_ROCKETS),
            charge: 0.,
            hurt: 0.,
            pickup: 0.,
            magazine: MAGAZINE,
            reload: 0.,
            recoil: 0.,
            hit: 0.,
            frag: 0.,
            walk: 0.,
            wave: 1,
            break_time: 0.,
            score: 0,
            drones: Vec::with_capacity(MAX_DRONES),
            orbs: Vec::with_capacity(MAX_ORBS),
            bursts: Vec::with_capacity(MAX_BURSTS),
            cells: [0.; CELLS.len()],
        };
        game.deploy();
        game
    }
}

impl Match {
    pub fn eye(&self) -> f32 {
        self.height + EYE
    }

    pub fn forward(&self) -> Vec2 {
        Vec2::new(self.yaw.sin(), -self.yaw.cos())
    }

    pub fn look(&mut self, delta: Vec2) {
        self.yaw = (self.yaw + delta.x()).rem_euclid(TAU);
        self.pitch = (self.pitch + delta.y()).clamp(-1.49, 1.35);
    }

    fn deploy(&mut self) {
        // A clear first shot straight ahead, then two flanking angles.
        let starts = [
            (0., 0.),
            (-3.1, 4.),
            (3.9, 2.4),
            (-3.4, -5.2),
            (-3.8, -8.),
            (-10., -1.),
            (10., 0.),
            (0., -11.),
        ];
        for (id, (x, z)) in starts
            .into_iter()
            .take(2 + 2 * self.wave as usize)
            .enumerate()
        {
            let kind = match (self.wave, id) {
                (2, 4) | (3, 0 | 7) => Kind::Warden,
                (_, 1 | 2 | 5 | 6) => Kind::Blade,
                _ => Kind::Gunner,
            };
            let p = Vec2::new(x, z);
            let p = if self.wave > 1 && (p - self.p).length() < 4. {
                Vec2::new(x, if z < 0. { 10. } else { -11. })
            } else {
                p
            };
            self.drones.push(Drone {
                p,
                y: EYE,
                hp: kind.health(),
                kind,
                flash: 0.,
                cooldown: 1.3 + 0.28 * id as f32,
                id,
            });
        }
    }

    pub fn step(&mut self, input: Intent, dt: f32) {
        if self.paused || matches!(self.phase, Phase::Cleared | Phase::Down) {
            return;
        }
        self.clock += dt;
        self.look(input.look);
        if self.phase == Phase::Ready {
            if !input.fire && !input.jump && !input.rocket && input.movement == Vec2::ZERO {
                self.hover();
                return;
            }
            self.phase = Phase::Live;
        }
        for timer in [
            &mut self.charge,
            &mut self.jump,
            &mut self.blast,
            &mut self.rocket_cooldown,
            &mut self.hurt,
            &mut self.pickup,
            &mut self.hit,
            &mut self.frag,
            &mut self.recoil,
        ] {
            *timer = (*timer - dt).max(0.);
        }
        self.bursts.retain_mut(|b| {
            b.age += dt;
            b.age < 0.35
        });
        self.travel(&input, dt);
        if self.hp == 0 {
            self.phase = Phase::Down;
            return;
        }
        self.weapon(&input, dt);
        self.explosives(&input, dt);
        self.hover();
        self.attack(dt);
        if self.hp == 0 {
            self.phase = Phase::Down;
        } else if self.drones.is_empty() {
            self.orbs.clear();
            if self.wave == WAVES {
                self.phase = Phase::Cleared;
            } else if self.break_time == 0. {
                self.break_time = 2.;
            } else {
                self.break_time = (self.break_time - dt).max(0.);
                if self.break_time == 0. {
                    self.wave += 1;
                    self.deploy();
                }
            }
        }
    }

    fn hover(&mut self) {
        for drone in &mut self.drones {
            drone.y =
                EYE + floor(drone.p) + (self.clock * 2.1 + drone.id as f32 * 1.8).sin() * 0.17;
        }
    }

    fn travel(&mut self, input: &Intent, dt: f32) {
        let f = self.forward();
        let motion = f * input.movement.y() + f.perp() * input.movement.x();
        let grounded = self.height <= floor(self.p) && self.vertical <= 0.;
        let pad = grounded && PADS.iter().any(|p| (*p - self.p).length() < 1.1);
        // Ground friction is skipped on takeoff. Limit the speed along the
        // chosen axis, so turning and strafing can add speed in the air.
        if grounded && !input.jump {
            self.velocity *= (1. - 12. * dt).max(0.);
        }
        let wish = motion.normalized();
        let acceleration = if grounded { 112. } else { 19. };
        let add = (8.8 - wish.dot(self.velocity)).clamp(0., acceleration * dt);
        self.velocity += wish * add;
        if self.velocity.length() > 18. {
            self.velocity = self.velocity.normalized() * 18.;
        }
        if pad || (input.jump && grounded) {
            self.jump = 0.2;
            self.vertical = if pad { 18. } else { 10.8 };
            if pad {
                self.velocity = Vec2::new(self.p.x().signum() * 4., 0.);
            }
        }
        let previous = self.p;
        let step = self.velocity * dt;
        // Slide along gallery edges below deck height.
        for axis in [Vec2::X, Vec2::Y] {
            let distance = step.dot(axis);
            let next = self.p + axis * distance;
            if open(next, 0.7) && floor(next) <= self.height {
                self.p = next;
            } else {
                self.velocity -= axis * self.velocity.dot(axis);
            }
        }
        self.vertical -= 28. * dt;
        self.height += self.vertical * dt;
        if self.height <= floor(self.p) {
            self.height = floor(self.p);
            self.vertical = 0.;
        }
        self.energy = (self.energy + 18. * dt).min(100.);
        self.cross_trenches(previous);
        self.walk += (self.p - previous).length() * 1.8;
        for (p, cooldown) in CELLS.iter().zip(&mut self.cells) {
            *cooldown = (*cooldown - dt).max(0.);
            if *cooldown == 0.
                && (*p - self.p).length().hypot(floor(*p) - self.height) < 1.0
                && (self.hp < 100 || self.energy < 65.)
            {
                *cooldown = 13.;
                self.hp = (self.hp + 30).min(100);
                self.energy = 100.;
                self.pickup = 0.6;
            }
        }
    }

    // Remember the entry bank while airborne over lava. Reversing course,
    // touching down or cutting across a short end cancels the crossing.
    fn cross_trenches(&mut self, previous: Vec2) {
        for (i, x) in TRENCHES.into_iter().enumerate() {
            let side = self.p.x() - x;
            let from = previous.x() - x;
            if self.height == 0. || self.p.y().abs() >= END {
                self.entered[i] = 0.;
                if self.height == 0.
                    && side.abs() < BANK
                    && self.p.y().abs() < END
                    && self.hurt == 0.
                {
                    self.hp = self.hp.saturating_sub(15);
                    self.hurt = 0.4;
                }
            } else if side.abs() < BANK {
                if from.abs() >= BANK && previous.y().abs() < END {
                    self.entered[i] = from;
                }
            } else {
                if self.entered[i] * side < 0. {
                    self.charge = CHARGE;
                    self.magazine = MAGAZINE;
                    self.reload = 0.;
                }
                self.entered[i] = 0.;
            }
        }
    }

    fn explosives(&mut self, input: &Intent, dt: f32) {
        if input.rocket
            && self.rocket_cooldown == 0.
            && self.energy >= ROCKET_COST
            && self.rockets.len() < MAX_ROCKETS
        {
            self.energy -= ROCKET_COST;
            self.rocket_cooldown = 0.68;
            self.recoil = 0.12;
            let (sin, cos) = self.pitch.sin_cos();
            self.rockets.push(Orb {
                p: self.p,
                y: self.eye(),
                velocity: self.forward() * (29. * cos),
                vertical: 29. * sin,
            });
        }
        for i in (0..self.rockets.len()).rev() {
            let rocket = &mut self.rockets[i];
            let previous = *rocket;
            rocket.p += rocket.velocity * dt;
            rocket.y += rocket.vertical * dt;
            if rocket.y > 30. {
                self.rockets.swap_remove(i);
                continue;
            }
            let hit = self
                .drones
                .iter()
                .any(|d| (d.p - rocket.p).length().hypot(d.y - rocket.y) < 0.72 * d.kind.size());
            let surface = !open(rocket.p, 0.12) || rocket.y <= floor(rocket.p) + 0.1;
            if hit || surface {
                let impact = self.rockets.swap_remove(i);
                // Keep the blast on the exposed side. A point a few centimetres
                // inside the wall would occlude all of its own splash damage.
                self.explode(if surface { previous } else { impact });
            }
        }
    }

    fn explode(&mut self, impact: Orb) {
        self.blast = 0.3;
        if self.bursts.len() < MAX_BURSTS {
            self.bursts.push(Burst {
                p: impact.p,
                y: impact.y,
                age: 0.,
                kill: true,
            });
        }
        let away = self.p - impact.p;
        let distance = away.length().hypot(self.height + 0.6 - impact.y);
        if distance < 3.4 && clear(self.p, self.eye(), impact.p, impact.y) {
            let impulse = (1. - distance / 3.4) * 18.;
            self.velocity += away * (impulse / distance.max(0.5));
            if impact.y < self.height + 0.8 {
                self.vertical = self.vertical.max(0.) + impulse;
            }
            self.hp = self.hp.saturating_sub(8);
            self.hurt = 0.25;
        }
        for i in (0..self.drones.len()).rev() {
            let drone = self.drones[i];
            let range = (drone.p - impact.p).length().hypot(drone.y - impact.y);
            if range < 3.8 && clear(impact.p, impact.y, drone.p, drone.y) {
                let damage = if range < 1.2 {
                    5
                } else if range < 2.6 {
                    3
                } else {
                    1
                };
                self.damage(i, damage);
            }
        }
    }

    fn weapon(&mut self, input: &Intent, dt: f32) {
        if self.reload > 0. {
            self.reload = (self.reload - dt).max(0.);
            if self.reload == 0. {
                self.magazine = MAGAZINE;
            }
            return;
        }
        if self.magazine == 0 || (input.reload && self.magazine < MAGAZINE) {
            self.reload = 1.1;
            return;
        }
        if !input.fire || self.recoil > 0. {
            return;
        }
        self.magazine -= 1;
        self.recoil = 0.099;
        let Some(i) = self.target() else { return };
        self.damage(i, 1);
    }

    fn damage(&mut self, i: usize, base: u8) {
        let drone = &mut self.drones[i];
        drone.hp = drone
            .hp
            .saturating_sub(if self.charge > 0. { 2 * base } else { base });
        drone.flash = 0.09;
        self.hit = 0.14;
        let kill = drone.hp == 0;
        if self.bursts.len() < MAX_BURSTS {
            self.bursts.push(Burst {
                p: drone.p,
                y: drone.y,
                age: 0.,
                kill,
            });
        }
        if kill {
            self.frag = 0.48;
            if self.charge > 0. && self.hp > 0 {
                self.hp = self.hp.saturating_add(12).min(100);
            }
            self.score += 50 * u32::from(drone.kind.health());
            self.drones.remove(i);
        }
    }

    // Horizontal bearing plus vertical error gives an arcade hit volume.
    // A small distance-dependent margin keeps keyboard aim useful.
    pub fn target(&self) -> Option<usize> {
        let forward = self.forward();
        let mut nearest = f32::INFINITY;
        let mut index = None;
        for (i, drone) in self.drones.iter().enumerate() {
            let delta = drone.p - self.p;
            let depth = delta.dot(forward);
            let sideways = delta.dot(forward.perp());
            let height = drone.y - self.eye() - depth * self.pitch.tan();
            let radius = 0.68 * drone.kind.size() + 0.025 * depth;
            if depth > 0.
                && depth < nearest
                && sideways.hypot(height) <= radius
                && clear(self.p, self.eye(), drone.p, drone.y)
            {
                index = Some(i);
                nearest = depth;
            }
        }
        index
    }

    fn attack(&mut self, dt: f32) {
        let mut damage = 0;
        let eye = self.eye();
        for drone in &mut self.drones {
            drone.cooldown = (drone.cooldown - dt).max(0.);
            drone.flash = (drone.flash - dt).max(0.);
            let to_player = self.p - drone.p;
            let distance = to_player.length();
            let dir = to_player.normalized();
            let visible = clear(drone.p, drone.y, self.p, eye);
            let blade = drone.kind == Kind::Blade;
            let side = if drone.id % 2 == 0 { 1. } else { -1. };
            let movement = if !visible {
                // Circle a column until the player comes into view.
                dir + dir.perp() * side
            } else if blade {
                dir * if distance > 1.12 { 1. } else { 0. }
            } else {
                dir * ((distance - 7.5) * 0.4).clamp(-1., 1.)
                    + dir.perp() * (self.clock + drone.id as f32).sin() * 0.65
            };
            let speed = if blade { 3.25 } else { 2.1 };
            drone.p = slide(drone.p, movement * (dt * speed), 0.81);
            if visible && drone.cooldown == 0. {
                if blade && distance.hypot(drone.y - eye) <= 1.4 {
                    damage = 12;
                    drone.cooldown = 0.85;
                } else if !blade {
                    let spread = drone.kind == Kind::Warden;
                    let shots: &[f32] = if spread { &[-0.19, 0., 0.19] } else { &[0.] };
                    for &offset in shots {
                        if self.orbs.len() < MAX_ORBS {
                            self.orbs.push(Orb {
                                p: drone.p,
                                y: drone.y,
                                vertical: (eye - drone.y) * 7. / distance.max(1.),
                                velocity: (dir + dir.perp() * offset).normalized() * 7.,
                            });
                        }
                    }
                    drone.cooldown = if spread { 1.35 } else { 1.9 };
                }
            }
        }
        self.orbs.retain_mut(|orb| {
            orb.p += orb.velocity * dt;
            orb.y += orb.vertical * dt;
            if (orb.p - self.p).length().hypot(orb.y - eye) < 0.66 {
                damage = 10;
                return false;
            }
            open(orb.p, 0.12) && orb.y > floor(orb.p) && orb.y < 30.
        });
        if self.hurt == 0. && damage > 0 {
            self.hp = self.hp.saturating_sub(damage);
            self.hurt = 0.4;
        }
    }
}

// Movement, visibility and projectiles use the same four square columns.
pub const HALF: f32 = 1.22;

fn open(p: Vec2, r: f32) -> bool {
    p.x().abs() < 13. - r
        && p.y().abs() < 14. - r
        && PYLONS.iter().all(|center| {
            let d = p - *center;
            d.x().abs().max(d.y().abs()) > HALF + r
        })
}

fn slide(p: Vec2, delta: Vec2, radius: f32) -> Vec2 {
    let x = Vec2::new(p.x() + delta.x(), p.y());
    let x = if open(x, radius) { x } else { p };
    let z = Vec2::new(x.x(), x.y() + delta.y());
    if open(z, radius) { z } else { x }
}

// Clip the segment between the muzzle and target against the footprint of
// each obstacle, then compare the lower intersection to its roof height.
pub fn clear(a: Vec2, ay: f32, b: Vec2, by: f32) -> bool {
    let blocked = |center: Vec2, half: Vec2, roof: f32| {
        let offset = a - center;
        let delta = b - a;
        let mut start: f32 = 0.;
        let mut end: f32 = 1.;
        for (origin, d, bound) in [
            (offset.x(), delta.x(), half.x()),
            (offset.y(), delta.y(), half.y()),
        ] {
            if d.abs() < 1e-6 {
                if origin.abs() > bound {
                    return false;
                }
            } else {
                let one = (-bound - origin) / d;
                let two = (bound - origin) / d;
                start = start.max(one.min(two));
                end = end.min(one.max(two));
            }
        }
        let height = |t: f32| ay + (by - ay) * t;
        start <= end && height(start).min(height(end)) < roof
    };
    if PYLONS
        .into_iter()
        .any(|p| blocked(p, Vec2::new(HALF, HALF), f32::INFINITY))
    {
        return false;
    }
    let bounds = Vec2::new((13. - LEDGE) * 0.5, (MAX_Z - MIN_Z) * 0.5);
    for sign in [-1., 1.] {
        let center = Vec2::new(sign * (LEDGE + bounds.x()), MIN_Z + bounds.y());
        if blocked(center, bounds, GALLERY) {
            return false;
        }
    }
    true
}
