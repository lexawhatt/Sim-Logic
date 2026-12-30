//! Flight in a survey plane above three systems. Distances are kilometres,
//! velocities are kilometres per second. The graphics never feed back into flight.
use sim_logic::prelude::*;
use std::f32::consts::{PI, TAU};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Control {
    Left,
    Right,
    Thrust,
    Brake,
    Target,
    Pilot,
    Scan,
    Jump,
    Restart,
    Exit,
}

pub const SYSTEMS: [&str; 3] = ["VESPER", "NACRE", "CALDERA"];
pub const PER_SYSTEM: usize = 3;
pub const TOTAL: usize = SYSTEMS.len() * PER_SYSTEM;
pub const SCAN_SPEED: f32 = 45.;
pub const JUMP_COST: f32 = 25.;
pub const BOUNDARY: f32 = 1_800.;

#[derive(Clone, Copy)]
pub struct Planet {
    pub name: &'static str,
    pub discovery: &'static str,
    pub position: Vec2,
    pub radius: f32,
    pub id: usize,
}

// Each row supplies the orbit's scale and initial phase. A seeded perturbation
// changes the spacing in the outer systems without moving the opening vista.
pub fn system(index: usize) -> [Planet; PER_SYSTEM] {
    let catalogue = [
        ("AURELIA", "Rings of amber dust", 104., 256., 70.),
        ("PELAGO", "An ocean beneath blue ice", 142., -474., -205.),
        ("CIRRUS", "Silicate snow", 79., -820., 824.),
        ("MIRREN", "Violet lightning", 115., -560., 280.),
        ("HALCYON", "A luminous reef", 91., 975., 646.),
        ("RIME", "Crystal canyons", 129., 350., -943.),
        ("EMBER", "Rivers of magma", 120., 610., -372.),
        ("ELARA", "Copper thunderheads", 103., -999., -612.),
        ("SOLACE", "A forest in the clouds", 137., 40., 1_276.),
    ];
    std::array::from_fn(|i| {
        let id = index * PER_SYSTEM + i;
        let (name, discovery, radius, x, y) = catalogue[id];
        let wobble = if index == 0 {
            0.
        } else {
            (id as f32 * 71.).sin() * 0.36
        };
        let (sin, cos) = wobble.sin_cos();
        Planet {
            name,
            discovery,
            radius,
            id,
            position: Vec2::new(x * cos - y * sin, y * cos + x * sin),
        }
    })
}

#[derive(Resource)]
pub struct Flight {
    pub system: usize,
    pub planets: [Planet; PER_SYSTEM],
    pub target: usize,
    pub charted: [bool; TOTAL],
    pub position: Vec2,
    pub velocity: Vec2,
    pub angle: f32,
    pub thrust: f32,
    pub fuel: f32,
    pub autopilot: bool,
    pub scan: f32,
    pub warp: f32,
    pub time: f32,
    pub notice: &'static str,
    pub notice_time: f32,
    pub last_scan: Option<usize>,
    pub refuelling: bool,
}

impl Default for Flight {
    fn default() -> Self {
        Self {
            system: 0,
            planets: system(0),
            target: 0,
            charted: [false; TOTAL],
            position: Vec2::ZERO,
            velocity: Vec2::ZERO,
            angle: 70_f32.atan2(256.),
            thrust: 0.,
            fuel: 100.,
            autopilot: false,
            scan: 0.,
            warp: 0.,
            time: 0.,
            notice: "",
            notice_time: 0.,
            last_scan: None,
            refuelling: false,
        }
    }
}

impl Flight {
    pub fn goal(&self) -> Planet {
        self.planets[self.target]
    }

    pub fn count(&self) -> usize {
        self.charted.iter().filter(|flag| **flag).count()
    }

    pub fn surveyed(&self) -> bool {
        self.planets.iter().all(|p| self.charted[p.id])
    }

    pub fn complete(&self) -> bool {
        self.charted.iter().all(|flag| *flag)
    }

    pub fn in_range(&self, planet: Planet) -> bool {
        (planet.position - self.position).length() <= planet.radius + 70.
    }

    pub fn heading(&self) -> Vec2 {
        Vec2::new(self.angle.cos(), self.angle.sin())
    }

    fn announce(&mut self, notice: &'static str) {
        self.notice = notice;
        self.notice_time = 2.8;
    }

    fn change_target(&mut self, index: usize) {
        self.target = index;
        self.autopilot = false;
        self.scan = 0.;
    }

    fn jump(&mut self) {
        if !self.surveyed() {
            self.announce("Survey all three planets first");
        } else if self.fuel < JUMP_COST {
            self.announce("Refuel near a charted planet");
        } else {
            self.warp = 1.;
            self.fuel -= JUMP_COST;
            self.autopilot = false;
            self.thrust = 0.;
            self.velocity = Vec2::ZERO;
            self.refuelling = false;
            self.notice_time = 0.;
        }
    }

    fn arrive(&mut self) {
        self.system += 1;
        self.planets = system(self.system);
        self.change_target(0);
        self.position = Vec2::ZERO;
        let v = self.goal().position;
        self.angle = v.y().atan2(v.x());
        self.last_scan = None;
    }

    // The pilot commands the same limited drive as a human. Slow down as the
    // stand-off distance approaches and trim sideways drift with the brake.
    fn navigate(&mut self, dt: f32) -> (f32, bool) {
        let target = self.goal();
        let delta = target.position - self.position;
        let gap = delta.length() - target.radius - 40.;
        let error = (delta.y().atan2(delta.x()) - self.angle + PI).rem_euclid(TAU) - PI;
        self.angle += error.clamp(-3.5 * dt, 3.5 * dt);
        let speed = self.velocity.length();
        if gap < 3. && speed < 4. {
            self.velocity = Vec2::ZERO;
            self.autopilot = false;
            return (0., true);
        }
        if error.abs() > 0.1 || gap < 3. {
            return (0., true);
        }
        let desired = (gap * 2.8).clamp(14., 302.);
        if speed > desired * 1.10 {
            return (0., true);
        }
        ((desired - speed).clamp(0., 1.), false)
    }

    fn fly(&mut self, dt: f32, input: &FixedInput<Control>) {
        let turn = i32::from(input.held(Control::Left)) - i32::from(input.held(Control::Right));
        let burn = input.held(Control::Thrust);
        let brake = input.held(Control::Brake);
        if turn != 0 || burn || brake {
            self.autopilot = false;
        }
        let (thrust, braking) = if self.autopilot {
            self.navigate(dt)
        } else {
            self.angle += turn as f32 * 3.5 * dt;
            (if burn && !brake { 1. } else { 0. }, brake)
        };
        self.angle = self.angle.rem_euclid(TAU);
        self.thrust = thrust.min(self.fuel / (dt * 9.));
        self.fuel = (self.fuel - self.thrust * dt * 9.).max(0.);
        self.velocity += self.heading() * (self.thrust * 230. * dt);
        let drag = if braking { 6.0 } else { 0.12 };
        self.velocity *= (-drag * dt).exp();
        if self.velocity.length() > 310. {
            self.velocity = self.velocity.normalized() * 310.;
        } else if self.velocity.length() < 0.5 {
            self.velocity = Vec2::ZERO;
        }
        self.position += self.velocity * dt;
        if self.position.length() > BOUNDARY {
            self.position = self.position.normalized() * BOUNDARY;
            self.velocity = Vec2::ZERO;
            self.announce("Chart boundary   /   F returns to target");
        }
        // Reserve cells recharge only at rest and cannot power a jump.
        if self.fuel < 15. && self.velocity.length() < SCAN_SPEED && self.thrust == 0. {
            self.fuel = (self.fuel + 5. * dt).min(15.);
        }
        if self.fuel < 0.1 {
            self.autopilot = false;
            self.velocity *= (-2. * dt).exp();
        }
    }

    fn survey(&mut self, dt: f32, held: bool) {
        let slow = self.velocity.length() <= SCAN_SPEED;
        self.refuelling = slow
            && self.fuel < 100.
            && self
                .planets
                .iter()
                .any(|p| self.charted[p.id] && self.in_range(*p));
        if self.refuelling {
            self.fuel = (self.fuel + 27. * dt).min(100.);
        }
        let goal = self.goal();
        if !held || !slow || !self.in_range(goal) || self.charted[goal.id] {
            self.scan = 0.;
            return;
        }
        self.scan = (self.scan + dt / 1.25).min(1.);
        if self.scan == 1. {
            self.charted[goal.id] = true;
            self.last_scan = Some(self.target);
            self.announce(goal.discovery);
            self.scan = 0.;
            self.autopilot = false;
            self.velocity = Vec2::ZERO;
            self.thrust = 0.;
            if let Some(next) = self.planets.iter().position(|p| !self.charted[p.id]) {
                self.change_target(next);
            }
        }
    }
}

fn simulate(input: FixedInput<Control>, time: FixedTime, mut flight: ResMut<Flight>) {
    let dt = time.seconds_f32();
    if input.has_press_occurrence(Control::Restart) {
        *flight = Flight::default();
        return;
    }
    flight.time += dt;
    flight.notice_time = (flight.notice_time - dt).max(0.);
    if flight.complete() {
        return;
    }
    if flight.warp > 0. {
        flight.warp = (flight.warp - dt / 1.3).max(0.);
        if flight.warp == 0. {
            flight.arrive();
        }
        return;
    }
    if input.has_press_occurrence(Control::Jump) {
        flight.jump();
        if flight.warp > 0. {
            return;
        }
    }
    for _ in input.pressed(Control::Target) {
        let target = (flight.target + 1) % PER_SYSTEM;
        flight.change_target(target);
    }
    if input.has_press_occurrence(Control::Pilot) {
        flight.autopilot = !flight.autopilot;
    }
    flight.fly(dt, &input);
    flight.survey(dt, input.held(Control::Scan));
}

fn exit(input: FrameInput<Control>, mut commands: Commands) -> LogicResult {
    if input.has_press_occurrence(Control::Exit) {
        commands.request_exit()?;
    }
    Ok(())
}

/// Install the same flight controls and fixed step for the game and its replay.
pub fn install(app: &mut Application<Control>) -> LogicResult {
    use PhysicalKeyCode::*;
    for (key, action) in [
        (KeyA, Control::Left),
        (ArrowLeft, Control::Left),
        (KeyD, Control::Right),
        (ArrowRight, Control::Right),
        (KeyW, Control::Thrust),
        (ArrowUp, Control::Thrust),
        (KeyS, Control::Brake),
        (ArrowDown, Control::Brake),
        (Tab, Control::Target),
        (KeyF, Control::Pilot),
        (Space, Control::Scan),
        (KeyJ, Control::Jump),
        (KeyR, Control::Restart),
        (Escape, Control::Exit),
    ] {
        app.bind_key(key, action)?;
    }
    app.add_fixed_system(simulate);
    app.add_fallible_frame_system(exit);
    Ok(())
}
