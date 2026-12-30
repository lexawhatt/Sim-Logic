//! One match on the XZ plane. +Y is height and heading zero faces -Z.
//! Everything that can cause damage advances on a fixed tick.
use sim_logic::prelude::*;
use std::f32::consts::TAU;

pub const MAGAZINE: u8 = 24;
pub const WAVES: u8 = 3;
pub const DASH_COST: f32 = 40.;
pub const MAX_DRONES: usize = 8;
pub const MAX_ORBS: usize = 32;
pub const MAX_BURSTS: usize = 10;
pub const EYE: f32 = 1.65;
pub const PYLONS: [Vec2; 4] = [
    Vec2::new(-7., -5.),
    Vec2::new(7., -5.),
    Vec2::new(-7., 4.),
    Vec2::new(7., 4.),
];
pub const CELLS: [Vec2; 4] = [
    Vec2::new(-3., 4.),
    Vec2::new(3., 4.),
    Vec2::new(-4., -9.),
    Vec2::new(4., -9.),
];

#[derive(Default)]
pub struct Intent {
    pub movement: Vec2,
    pub look: Vec2,
    pub fire: bool,
    pub reload: bool,
    pub dash: bool,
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
    pub dash: f32,
    dash_direction: Vec2,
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
            p: Vec2::new(0., 8.),
            yaw: 0.,
            pitch: -0.02,
            hp: 100,
            energy: 100.,
            dash: 0.,
            dash_direction: Vec2::ZERO,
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
    pub fn forward(&self) -> Vec2 {
        Vec2::new(self.yaw.sin(), -self.yaw.cos())
    }

    pub fn look(&mut self, delta: Vec2) {
        self.yaw = (self.yaw + delta.x()).rem_euclid(TAU);
        self.pitch = (self.pitch + delta.y()).clamp(-1.12, 1.12);
    }

    fn deploy(&mut self) {
        // A clear first shot straight ahead, then two flanking angles.
        let starts = [
            (0., 0.),
            (-4.2, 1.8),
            (4.6, 0.5),
            (2.8, -6.5),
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
            let p = if (p - self.p).length() < 4. {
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
            if !input.fire && !input.dash && input.movement == Vec2::ZERO {
                self.hover();
                return;
            }
            self.phase = Phase::Live;
        }
        for timer in [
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
        self.weapon(&input, dt);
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
            drone.y = EYE + (self.clock * 2.1 + drone.id as f32 * 1.8).sin() * 0.17;
        }
    }

    fn travel(&mut self, input: &Intent, dt: f32) {
        let f = self.forward();
        let motion = f * input.movement.y() + f.perp() * input.movement.x();
        if input.dash && self.dash == 0. && self.energy >= DASH_COST {
            self.dash = 0.15;
            self.energy -= DASH_COST;
            self.dash_direction = if motion == Vec2::ZERO {
                f
            } else {
                motion.normalized()
            };
        }
        let velocity = if self.dash > 0. {
            self.dash = (self.dash - dt).max(0.);
            self.dash_direction * 28.
        } else {
            self.energy = (self.energy + 22. * dt).min(100.);
            motion.normalized() * 7.8
        };
        let previous = self.p;
        self.p = slide(self.p, velocity * dt, 0.7);
        self.walk += (self.p - previous).length() * 1.8;
        for (p, cooldown) in CELLS.iter().zip(&mut self.cells) {
            *cooldown = (*cooldown - dt).max(0.);
            if *cooldown == 0.
                && (*p - self.p).length() < 1.0
                && (self.hp < 100 || self.energy < 65.)
            {
                *cooldown = 13.;
                self.hp = (self.hp + 30).min(100);
                self.energy = 100.;
                self.pickup = 0.6;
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
        let drone = &mut self.drones[i];
        drone.hp -= 1;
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
            let height = drone.y - EYE - depth * self.pitch.tan();
            let radius = 0.68 * drone.kind.size() + 0.025 * depth;
            if depth > 0.
                && depth < nearest
                && sideways.hypot(height) <= radius
                && clear(self.p, drone.p)
            {
                index = Some(i);
                nearest = depth;
            }
        }
        index
    }

    fn attack(&mut self, dt: f32) {
        let mut damage = 0;
        for drone in &mut self.drones {
            drone.cooldown = (drone.cooldown - dt).max(0.);
            drone.flash = (drone.flash - dt).max(0.);
            let to_player = self.p - drone.p;
            let distance = to_player.length();
            let dir = to_player.normalized();
            let visible = clear(drone.p, self.p);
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
                if blade && distance <= 1.35 {
                    damage = 12;
                    drone.cooldown = 0.85;
                } else if !blade {
                    let spread = drone.kind == Kind::Warden;
                    let shots: &[f32] = if spread { &[-0.19, 0., 0.19] } else { &[0.] };
                    for &offset in shots {
                        if self.orbs.len() < MAX_ORBS {
                            self.orbs.push(Orb {
                                p: drone.p,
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
            if (orb.p - self.p).length() < 0.66 {
                damage = 10;
                return false;
            }
            open(orb.p, 0.12)
        });
        if self.hurt == 0. && self.dash == 0. && damage > 0 {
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

pub fn clear(a: Vec2, b: Vec2) -> bool {
    // Intersect the finite segment with each column along both axes.
    for center in PYLONS {
        let offset = a - center;
        let delta = b - a;
        let mut start: f32 = 0.;
        let mut end: f32 = 1.;
        for (origin, d) in [(offset.x(), delta.x()), (offset.y(), delta.y())] {
            if d.abs() < 1e-6 {
                if origin.abs() > HALF {
                    end = -1.;
                }
            } else {
                let one = (-HALF - origin) / d;
                let two = (HALF - origin) / d;
                start = start.max(one.min(two));
                end = end.min(one.max(two));
            }
        }
        if start <= end {
            return false;
        }
    }
    true
}
