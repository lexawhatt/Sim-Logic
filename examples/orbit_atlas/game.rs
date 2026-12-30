//! A catalogue in kilometres. Keep the observer and all navigation in f64.
//! Only the render bridge converts camera-relative positions to f32.
use sim_logic::prelude::*;
use std::{
    f64::consts::{PI, TAU},
    ops::{Add, Mul, Sub},
};

pub const AU: f64 = 149_597_870.7;
pub const LY: f64 = 9_460_730_472_580.8;
pub const SPEEDS: [f64; 15] = [
    0.1,
    1.,
    10.,
    100.,
    1_000.,
    10_000.,
    50_000.,
    300_000.,
    1.5e6,
    1.5e7,
    AU,
    20. * AU,
    500. * AU,
    0.1 * LY,
    LY,
];
pub const SYSTEMS: [&str; 3] = ["Vesper", "Nacre", "Caldera"];
pub const STARS: [usize; 3] = [4, 9, 14];

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct D3(pub f64, pub f64, pub f64);
impl D3 {
    pub fn dot(self, b: Self) -> f64 {
        self.0 * b.0 + self.1 * b.1 + self.2 * b.2
    }
    pub fn len(self) -> f64 {
        self.dot(self).sqrt()
    }
    pub fn unit(self) -> Self {
        self * (1. / self.len().max(1e-20))
    }
    pub fn vec(self) -> LogicResult<Vec3> {
        Ok(Vec3::new(self.0 as f32, self.1 as f32, self.2 as f32)?)
    }
    pub fn spin(self, a: f64) -> Self {
        let (s, c) = a.sin_cos();
        Self(self.0 * c + self.2 * s, self.1, self.2 * c - self.0 * s)
    }
}
impl Add for D3 {
    type Output = Self;
    fn add(self, b: Self) -> Self {
        Self(self.0 + b.0, self.1 + b.1, self.2 + b.2)
    }
}
impl Sub for D3 {
    type Output = Self;
    fn sub(self, b: Self) -> Self {
        Self(self.0 - b.0, self.1 - b.1, self.2 - b.2)
    }
}
impl Mul<f64> for D3 {
    type Output = Self;
    fn mul(self, x: f64) -> Self {
        Self(self.0 * x, self.1 * x, self.2 * x)
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Body {
    pub name: &'static str,
    pub class: &'static str,
    pub position: D3,
    pub radius: f64,
    pub system: usize,
    pub star: bool,
    pub rings: bool,
}

pub const OBJECTS: usize = 16;
pub fn catalogue() -> [Body; OBJECTS] {
    let nacre = D3(2.6, 0.57, -3.1) * LY;
    let caldera = D3(-3.1, -2.1, 5.73) * LY;
    let vesper = D3(-92., 36., 37.) * 1e6;
    let data = [
        (
            "Aurelia",
            "Ringed gas giant",
            D3(53_000., 4_500., -238_000.),
            61_500.,
            0,
        ),
        (
            "Kite",
            "Rocky moon of Aurelia",
            D3(-83_000., -27_000., -205_000.),
            6_750.,
            0,
        ),
        (
            "Pelago",
            "Ocean planet",
            vesper + D3(0.8, 0.08, 0.59) * AU,
            8_320.,
            0,
        ),
        (
            "Cirrus",
            "Ice planet",
            vesper + D3(-1.8, 0.11, -2.7) * AU,
            17_600.,
            0,
        ),
        ("Vesper A", "G-type star", vesper, 718_400., 0),
        (
            "Mirren",
            "Gas giant",
            nacre + D3(1.82, 0.06, -1.91) * AU,
            71_270.,
            1,
        ),
        (
            "Silt",
            "Rocky moon of Mirren",
            nacre + D3(1.82, 0.06, -1.91) * AU + D3(231_000., 34_000., -120_000.),
            2_670.,
            1,
        ),
        (
            "Halcyon",
            "Ringed ocean planet",
            nacre + D3(-0.51, 0.05, 0.95) * AU,
            13_440.,
            1,
        ),
        (
            "Rime",
            "Ice giant",
            nacre + D3(-4., 0.6, -3.7) * AU,
            31_300.,
            1,
        ),
        ("Nacre", "A-type star", nacre, 1_365_000., 1),
        (
            "Ember",
            "Volcanic planet",
            caldera + D3(-0.09, -0.007, 0.11) * AU,
            4_060.,
            2,
        ),
        (
            "Pumice",
            "Moon of Ember",
            caldera + D3(-0.09, -0.007, 0.11) * AU + D3(32_000., 21_000., 16_000.),
            1_080.,
            2,
        ),
        (
            "Elara",
            "Ringed gas giant",
            caldera + D3(2.3, 0.35, -1.75) * AU,
            62_900.,
            2,
        ),
        (
            "Solace",
            "Temperate planet",
            caldera + D3(0.3, 0.016, 0.51) * AU,
            6_490.,
            2,
        ),
        ("Caldera", "K-type star", caldera, 476_000., 2),
        (
            "Vesper B",
            "Companion star",
            D3(-0.88, 0.28, -1.84) * AU,
            1_110_000.,
            0,
        ),
    ];
    std::array::from_fn(|i| {
        let (name, class, position, radius, system) = data[i];
        Body {
            name,
            class,
            position,
            radius,
            system,
            star: STARS.contains(&i) || i == 15,
            rings: matches!(i, 0 | 7 | 12),
        }
    })
}

#[derive(Debug, Clone, Copy, Hash, PartialEq, Eq)]
pub enum Control {
    Forward,
    Back,
    Right,
    Left,
    Up,
    Down,
    YawLeft,
    YawRight,
    PitchUp,
    PitchDown,
    Look,
    Pick,
    Next,
    Center,
    Go,
    Orbit,
    Hide,
    ZoomIn,
    ZoomOut,
    Faster,
    Slower,
    System(usize),
    Reset,
    Exit,
}

#[derive(Resource)]
pub struct Flight {
    pub bodies: [Body; OBJECTS],
    pub selected: usize,
    pub position: D3,
    pub yaw: f64,
    pub pitch: f64,
    pub fov: f64,
    pub speed_index: usize,
    pub travelling: bool,
    pub hidden: bool,
    pub orbit: bool,
    residual: D3,
    start: D3,
    start_angles: (f64, f64),
    progress: f64,
    wheel: f64,
    previous_pointer: Option<PointerSample>,
}
impl Default for Flight {
    fn default() -> Self {
        Self {
            bodies: catalogue(),
            selected: 0,
            position: D3::default(),
            yaw: 0.,
            pitch: 0.,
            fov: 51_f64.to_radians(),
            speed_index: 5,
            travelling: false,
            hidden: false,
            orbit: false,
            residual: D3::default(),
            start: D3::default(),
            start_angles: (0., 0.),
            progress: 0.,
            wheel: 0.,
            previous_pointer: None,
        }
    }
}

impl Flight {
    pub fn goal(&self) -> Body {
        self.bodies[self.selected]
    }
    pub fn distance(&self) -> f64 {
        (self.goal().position - self.position).len()
    }
    pub fn forward(&self) -> D3 {
        let (s, c) = self.pitch.sin_cos();
        D3(c * self.yaw.sin(), s, -c * self.yaw.cos())
    }
    fn right(&self) -> D3 {
        D3(self.yaw.cos(), 0., self.yaw.sin())
    }
    fn up(&self) -> D3 {
        D3(
            -self.yaw.sin() * self.pitch.sin(),
            self.pitch.cos(),
            self.yaw.cos() * self.pitch.sin(),
        )
    }
    fn angles(direction: D3) -> (f64, f64) {
        (
            direction.0.atan2(-direction.2),
            direction.1.atan2(direction.0.hypot(direction.2)),
        )
    }
    fn center(&mut self) {
        (self.yaw, self.pitch) = Self::angles(self.goal().position - self.position);
    }
    fn cancel(&mut self) {
        self.travelling = false;
        self.orbit = false;
    }
    fn select(&mut self, index: usize) {
        self.cancel();
        self.selected = index;
    }
    fn go(&mut self) {
        self.orbit = false;
        self.travelling = true;
        self.start = self.position;
        self.start_angles = (self.yaw, self.pitch);
        self.progress = 0.;
    }
    fn travel(&mut self, dt: f64) {
        let goal = self.goal();
        let radial = self.start - goal.position;
        let distance = radial.len();
        let duration = (1.7 + 0.26 * (distance / goal.radius).log10()).min(5.);
        self.progress = (self.progress + dt / duration).min(1.);
        let smooth = |t: f64| t * t * (3. - 2. * t);
        let t = smooth(self.progress);
        // Equal fractions of time cover equal orders of magnitude, so an
        // interstellar arrival doesn't cross the planetary system in one tick.
        let final_distance = goal.radius * 2.48;
        let current = distance * (final_distance / distance).powf(t);
        self.position = goal.position + radial.unit() * current;
        self.residual = D3::default();
        let (yaw, pitch) = Self::angles(radial * (-1.));
        let s = smooth((self.progress * 3.).min(1.));
        let (y, p) = self.start_angles;
        self.yaw = y + ((yaw - y + PI).rem_euclid(TAU) - PI) * s;
        self.pitch = p + (pitch - p) * s;
        if self.progress >= 1. {
            self.travelling = false;
            self.speed_index = SPEEDS
                .partition_point(|speed| *speed < goal.radius * 0.08)
                .min(SPEEDS.len() - 1);
        }
    }

    // Intersect the ray with actual spheres, preferring the nearest surface.
    // Point-sized stars get a small picking tolerance in logical pixels.
    fn pick(&mut self, p: PointerSample) {
        let window = p.viewport();
        let focal = window.height() as f64 / (2. * (0.5 * self.fov).tan());
        let point = p.position().to_vec2();
        let u = (point.x() - window.width() * 0.5) as f64 / focal;
        let v = (window.height() * 0.5 - point.y()) as f64 / focal;
        let ray = (self.forward() + self.right() * u + self.up() * v).unit();
        let mut nearest = f64::INFINITY;
        for (id, b) in self.bodies.iter().enumerate() {
            let offset = b.position - self.position;
            let along = offset.dot(ray);
            if along <= 0. {
                continue;
            }
            let radius = if b.star {
                b.radius.max(7. * along / focal)
            } else {
                b.radius
            };
            let impact = (offset - ray * along).len();
            if impact <= radius {
                let t = along - (radius * radius - impact * impact).sqrt();
                if t < nearest {
                    nearest = t;
                    self.selected = id;
                }
            }
        }
        if nearest.is_finite() {
            self.cancel();
        }
    }

    // Test the entire segment. Even a light-year-per-second step must not
    // strand the observer inside a planet.
    fn advance(&mut self, step: D3) {
        let dir = step.unit();
        let mut distance = step.len();
        for b in &self.bodies {
            let v = b.position - self.position;
            let along = v.dot(dir);
            let r = b.radius * 1.008;
            let impact = (v - dir * along).len();
            if along > 0. && impact < r {
                distance = distance.min((along - (r * r - impact * impact).sqrt()).max(0.));
            }
        }
        // Several light-years from the origin an f64 position changes in
        // steps of metres. Carry the rounding residual into the next frame
        // so even the smallest speed setting works on high-refresh displays.
        let travel = dir * distance + self.residual;
        let next = self.position + travel;
        self.residual = travel - (next - self.position);
        self.position = next;
    }
}

fn navigate(
    input: FrameInput<Control>,
    time: FrameTime,
    mut f: ResMut<Flight>,
    mut commands: Commands,
) -> LogicResult {
    use Control::*;
    let dt = f64::from(time.seconds_f32()).min(0.15);
    if input.has_press_occurrence(Exit) {
        commands.request_exit()?;
        return Ok(());
    }
    if input.has_press_occurrence(Reset) {
        *f = Flight::default();
        return Ok(());
    }
    for e in input.edges().filter(|e| e.state() == ButtonState::Pressed) {
        match e.action() {
            Next => {
                let next = (f.selected + 1) % OBJECTS;
                f.select(next);
            }
            System(i) => f.select(STARS[i]),
            Center => {
                f.cancel();
                f.center();
            }
            Pick => {
                if let Some(p) = e.pointer() {
                    f.pick(p);
                }
            }
            Look => f.previous_pointer = e.pointer(),
            Go => f.go(),
            Orbit => {
                f.travelling = false;
                f.orbit = !f.orbit;
                f.center();
            }
            Hide => f.hidden = !f.hidden,
            Faster => f.wheel += 1.,
            Slower => f.wheel -= 1.,
            _ => {}
        }
    }
    for event in input.scroll_events() {
        let delta = event.delta();
        f.wheel += delta.y()
            / if delta.unit() == ScrollUnit::Pixels {
                60.
            } else {
                1.
            };
    }
    let ticks = f.wheel.trunc();
    f.wheel -= ticks;
    f.speed_index = (f.speed_index as f64 + ticks).clamp(0., (SPEEDS.len() - 1) as f64) as usize;
    let axis = |positive, negative| {
        f64::from(i32::from(input.held(positive)) - i32::from(input.held(negative)))
    };
    f.fov = (f.fov * (axis(ZoomOut, ZoomIn) * 1.35 * dt).exp())
        .clamp(3_f64.to_radians(), 100_f64.to_radians());
    let mut yaw = axis(YawRight, YawLeft) * dt * 1.46;
    let mut pitch = axis(PitchUp, PitchDown) * dt * 1.46;
    if input.held(Look)
        && let (Some(a), Some(b)) = (f.previous_pointer, input.pointer())
        && a.viewport() == b.viewport()
    {
        let delta = b.position().to_vec2() - a.position().to_vec2();
        yaw += f64::from(delta.x()) * 0.004;
        pitch -= f64::from(delta.y()) * 0.004;
    }
    f.previous_pointer = input.pointer();
    if yaw != 0. || pitch != 0. {
        f.cancel();
        f.yaw += yaw * f.fov;
        f.pitch += pitch * f.fov;
    }
    f.pitch = f.pitch.clamp(-1.5699, 1.5699);
    let direction =
        f.forward() * axis(Forward, Back) + f.right() * axis(Right, Left) + f.up() * axis(Up, Down);
    if direction.len() > 0. {
        f.cancel();
        let distance = SPEEDS[f.speed_index] * dt;
        f.advance(direction.unit() * distance);
    } else if f.travelling {
        f.travel(dt);
    } else if f.orbit {
        let center = f.goal().position;
        f.position = center + (f.position - center).spin(dt * 0.26);
        f.residual = D3::default();
        f.center();
    }
    f.pitch = f.pitch.clamp(-1.5699, 1.5699);
    Ok(())
}

pub fn install(app: &mut Application<Control>) -> LogicResult {
    use Control::*;
    use PhysicalKeyCode::*;
    for (key, action) in [
        (KeyW, Forward),
        (KeyS, Back),
        (KeyA, Left),
        (KeyD, Right),
        (KeyQ, Down),
        (KeyE, Up),
        (ArrowLeft, YawLeft),
        (ArrowRight, YawRight),
        (ArrowUp, PitchUp),
        (ArrowDown, PitchDown),
        (KeyC, Center),
        (KeyO, Orbit),
        (KeyG, Go),
        (Tab, Next),
        (KeyH, Hide),
        (KeyR, Reset),
        (Escape, Exit),
        (KeyZ, ZoomIn),
        (KeyX, ZoomOut),
        (Minus, Slower),
        (Equal, Faster),
        (Digit1, System(0)),
        (Digit2, System(1)),
        (Digit3, System(2)),
    ] {
        app.bind_key(key, action)?;
    }
    app.bind_mouse_button(MouseButton::Left, Pick)?;
    app.bind_mouse_button(MouseButton::Right, Look)?;
    app.add_fallible_frame_system(navigate);
    Ok(())
}
