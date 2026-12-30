//! The HUD reads combat state. Halos are projected to logical screen pixels
//! using the same camera axes and field of view as the 3D scene.
use super::{Control, combat::*, scene, station::RIFT};
use sim_logic::prelude::*;
type Pos = LogicalScreenPosition;
type Size = LogicalScreenVector;
const FONT: &[u8] = include_bytes!("../../tests/assets/text/DejaVuSans.ttf");

pub fn limits(config: &mut AppConfig) {
    config.set_text_limits(TextLimits::new(3, FONT.len() * 3));
    config.set_render_limits(
        RenderLimits::default()
            .with_screen_scene_budget(SceneBudget::new(
                256,
                0,
                16_384,
                256 << 10,
                512 << 10,
                2 << 20,
                256,
            ))
            .with_max_screen_images(80)
            .with_max_screen_texts(20)
            .with_max_screen_text_bytes(4096)
            .with_max_screen_text_glyphs(2048)
            .with_frame_limits(FrameLimits::new(
                128,
                4096,
                160_000,
                24 << 20,
                128 << 20,
                4096,
            )),
    );
}

#[derive(Component, Clone, Copy)]
pub enum Glow {
    Vignette,
    Rift,
    Muzzle,
    Drone(usize),
    Orb(usize),
    Burst(usize),
    Cell(usize),
}
#[derive(Component, Clone, Copy)]
pub enum Streak {
    Beam,
    Speed(usize),
}
#[derive(Component, Clone, Copy)]
pub enum Bar {
    Spark(usize, usize),
    Shade,
    Cross(usize),
    Life(usize),
    Dash,
    DashTrack,
    Ammo(usize),
    Threat(usize),
    Top,
}
#[derive(Component, Clone, Copy)]
pub enum Label {
    Zone,
    Wave,
    Score,
    Life,
    Health,
    Ammo,
    Magazine,
    Help,
    Phase,
    Note,
}

pub struct Hud {
    glows: Vec<(Glow, ScreenImageVisual)>,
    bars: Vec<(Bar, ScreenRectangleVisual)>,
    streaks: Vec<(Streak, ScreenLineVisual)>,
    labels: Vec<(Label, ScreenTextVisual)>,
}

impl Hud {
    pub fn new(app: &mut Application<Control>) -> LogicResult<Self> {
        let mut halo = Vec::new();
        let mut edges = Vec::new();
        for y in 0..128 {
            for x in 0..128 {
                let dx = (x as f32 - 63.5) / 63.5;
                let dy = (y as f32 - 63.5) / 63.5;
                let a = (1. - dx.hypot(dy)).max(0.).powi(3);
                let edge = (0.38 * dx.powi(4) + 0.65 * dy.powi(4)).min(0.94);
                halo.extend_from_slice(&[255, 255, 255, (255. * a) as u8]);
                edges.extend_from_slice(&[255, 255, 255, (255. * edge) as u8]);
            }
        }
        let glow = app.register_image_rgba8(128, 128, &halo)?;
        let vignette = app.register_image_rgba8(128, 128, &edges)?;
        let mut glows = vec![Glow::Vignette, Glow::Rift, Glow::Muzzle];
        glows.extend((0..MAX_DRONES).map(Glow::Drone));
        glows.extend((0..MAX_ORBS).map(Glow::Orb));
        glows.extend((0..MAX_BURSTS).map(Glow::Burst));
        glows.extend((0..CELLS.len()).map(Glow::Cell));
        let glows = glows
            .into_iter()
            .map(|kind| -> LogicResult<_> {
                let edge = matches!(kind, Glow::Vignette);
                let image = if edge { vignette } else { glow };
                let mut visual =
                    ScreenImageVisual::new(image, Pos::new(0., 0.), Size::new(1., 1.))?;
                visual.set_filter(ImageFilter::Linear);
                visual.set_layer(Layer::new(if edge { 1 } else { 0 }));
                visual.set_clip(ScreenClip::Empty);
                Ok((kind, visual))
            })
            .collect::<LogicResult<_>>()?;
        let mut bars = vec![Bar::Top, Bar::DashTrack, Bar::Dash, Bar::Shade];
        bars.extend((0..10).map(Bar::Cross));
        for i in 0..MAX_BURSTS {
            bars.extend((0..8).map(|j| Bar::Spark(i, j)));
        }
        bars.extend((0..10).map(Bar::Life));
        bars.extend((0..MAGAZINE as usize).map(Bar::Ammo));
        bars.extend((0..MAX_DRONES).map(Bar::Threat));
        let bars = bars
            .into_iter()
            .map(|kind| -> LogicResult<_> {
                let mut visual = ScreenRectangleVisual::new(
                    Pos::new(0., 0.),
                    Size::new(1., 1.),
                    Color::TRANSPARENT,
                )?;
                visual.set_layer(Layer::new(match kind {
                    Bar::Shade => 5,
                    Bar::DashTrack => 2,
                    Bar::Cross(i) if i >= 5 => 2,
                    _ => 3,
                }));
                Ok((kind, visual))
            })
            .collect::<LogicResult<_>>()?;
        let mut streaks = Vec::new();
        for kind in std::iter::once(Streak::Beam).chain((0..12).map(Streak::Speed)) {
            let mut line = ScreenLineVisual::new(Pos::new(0., 0.), Pos::new(1., 1.), 2., cyan())?;
            line.set_clip(ScreenClip::Empty);
            line.set_layer(Layer::new(2));
            streaks.push((kind, line));
        }
        let small = app.register_font(FONT.to_vec(), TextSettings::new(14.)?)?;
        let medium = app.register_font(FONT.to_vec(), TextSettings::new(24.)?)?;
        let big = app.register_font(FONT.to_vec(), TextSettings::new(38.)?)?;
        let labels = [
            Label::Zone,
            Label::Wave,
            Label::Score,
            Label::Life,
            Label::Health,
            Label::Ammo,
            Label::Magazine,
            Label::Help,
            Label::Phase,
            Label::Note,
        ]
        .into_iter()
        .map(|kind| -> LogicResult<_> {
            let font = match kind {
                Label::Phase | Label::Life | Label::Ammo => &big,
                Label::Wave => &medium,
                _ => &small,
            };
            let mut visual = ScreenTextVisual::new(font.clone(), "", Pos::new(0., 0.))?;
            let align = match kind {
                Label::Zone | Label::Wave | Label::Life | Label::Health => TextAlignment::Left,
                Label::Score | Label::Ammo | Label::Magazine => TextAlignment::Right,
                _ => TextAlignment::Center,
            };
            visual.set_alignment(align)?;
            visual.set_layer(Layer::new(if matches!(kind, Label::Phase | Label::Help) {
                7
            } else {
                4
            }));
            Ok((kind, visual))
        })
        .collect::<LogicResult<_>>()?;
        Ok(Self {
            glows,
            streaks,
            bars,
            labels,
        })
    }

    pub fn spawn(&self, w: &mut WorldBuilder) -> Result<(), WorldBuildError> {
        for pair in &self.glows {
            w.spawn(*pair)?;
        }
        for pair in &self.streaks {
            w.spawn(*pair)?;
        }
        for pair in &self.bars {
            w.spawn(*pair)?;
        }
        for pair in &self.labels {
            w.spawn(pair.clone())?;
        }
        Ok(())
    }
}

struct Screen<'a> {
    game: &'a Match,
    w: f32,
    h: f32,
    focal: f32,
}

fn cyan() -> Color {
    Color::rgb8(77, 245, 255)
}
fn hot() -> Color {
    Color::rgb8(255, 103, 57)
}

impl Screen<'_> {
    fn project(&self, p: Vec2, y: f32) -> Option<(f32, f32, f32)> {
        let d = p - self.game.p;
        let f = self.game.forward();
        let (s, c) = self.game.pitch.sin_cos();
        let depth = d.dot(f) * c + (y - EYE) * s;
        if depth < 0.35 || !clear(self.game.p, p) {
            return None;
        }
        let scale = self.focal / depth;
        Some((
            self.w * 0.5 + d.dot(f.perp()) * scale,
            self.h * 0.5 - ((y - EYE) * c - d.dot(f) * s) * scale,
            scale,
        ))
    }

    fn glow(&self, kind: Glow) -> Option<([f32; 4], Color)> {
        let g = self.game;
        let spot = |x: f32, y: f32, d: f32, color| Some(([x - d * 0.5, y - d * 0.5, d, d], color));
        let halo = |p, y, size: f32, color| {
            let (x, y, scale) = self.project(p, y)?;
            spot(x, y, (scale * size).min(self.h * 1.9), color)
        };
        match kind {
            Glow::Vignette => {
                let c = if g.hurt > 0. {
                    Color::rgb8(237, 23, 10).with_alpha((g.hurt * 2.5).min(1.))
                } else if g.dash > 0. {
                    cyan().with_alpha(0.46)
                } else if g.pickup > 0. {
                    Color::rgb8(57, 236, 143).with_alpha(0.56)
                } else {
                    Color::rgb8(1, 4, 14)
                };
                Some(([0., 0., self.w, self.h], c))
            }
            Glow::Rift => halo(
                Vec2::new(RIFT[0], RIFT[2]),
                RIFT[1],
                26.,
                Color::rgb8(255, 58, 20).with_alpha(0.18),
            ),
            Glow::Muzzle if g.recoil > 0.046 => spot(
                self.w * 0.5 + self.focal * 0.187,
                self.h * 0.5 + self.focal * 0.176,
                self.h * 0.5,
                cyan().with_alpha(0.88),
            ),
            Glow::Muzzle => None,
            Glow::Drone(i) => {
                let drone = g.drones.get(i)?;
                let c = if drone.flash > 0. {
                    Color::WHITE
                } else if drone.kind == Kind::Warden {
                    Color::rgb8(254, 46, 213)
                } else {
                    hot()
                };
                halo(
                    drone.p,
                    drone.y,
                    2.9 * drone.kind.size(),
                    c.with_alpha(0.38),
                )
            }
            Glow::Orb(i) => halo(g.orbs.get(i)?.p, EYE, 1.85, hot().with_alpha(0.87)),
            Glow::Cell(i) if g.cells[i] == 0. => halo(
                CELLS[i],
                0.75,
                2.9,
                Color::rgb8(22, 255, 156).with_alpha(0.42),
            ),
            Glow::Cell(_) => None,
            Glow::Burst(i) => {
                let b = g.bursts.get(i)?;
                let factor = if b.kill { 2. } else { 0.75 };
                halo(
                    b.p,
                    b.y,
                    (1.4 + b.age * 16.) * factor,
                    Color::rgb8(255, 212, 128).with_alpha((1. - b.age / 0.35).max(0.)),
                )
            }
        }
    }

    fn streak(&self, kind: Streak) -> Option<(Pos, Pos, Color)> {
        let (x, y) = (self.w * 0.5, self.h * 0.5);
        match kind {
            Streak::Beam if self.game.recoil > 0.056 => {
                let start = Pos::new(x + self.focal * 0.182, y + self.focal * 0.17);
                Some((start, Pos::new(x, y), cyan().with_alpha(0.78)))
            }
            Streak::Speed(i) if self.game.dash > 0. => {
                let t = self.game.dash / 0.15;
                let (s, c) = ((i as f32 + 0.26) * std::f32::consts::TAU / 12.).sin_cos();
                let point = |r: f32| Pos::new(x * (1. + c * r), y * (1. + s * r));
                Some((
                    point(0.83 - 0.32 * t),
                    point(1.1 - 0.15 * t),
                    cyan().with_alpha(t * 0.52),
                ))
            }
            _ => None,
        }
    }

    fn bar(&self, kind: Bar) -> Option<([f32; 4], Color)> {
        let g = self.game;
        let (w, h) = (self.w, self.h);
        let (cx, cy) = (w * 0.5, h * 0.5);
        let white = Color::WHITE;
        let back = Color::rgb8(46, 58, 74);
        match kind {
            Bar::Shade if g.paused || matches!(g.phase, Phase::Down | Phase::Cleared) => {
                Some(([0., 0., w, h], Color::rgb8(4, 7, 19).with_alpha(0.78)))
            }
            Bar::Shade => None,
            Bar::Spark(i, j) => {
                let b = g.bursts.get(i)?;
                let (x, y, k) = self.project(b.p, b.y)?;
                let angle = j as f32 * 2.4 + i as f32;
                let t = b.age / 0.35;
                let radius = k.min(140.) * if b.kill { 1.45 } else { 0.59 } * (0.15 + t.sqrt());
                let size = (1. - t) * if b.kill { 6. } else { 3. } + 0.5;
                Some((
                    [
                        x + radius * angle.cos(),
                        y + radius * angle.sin() + t * t * 53.,
                        size,
                        size,
                    ],
                    Color::rgb8(255, 225, 160).with_alpha(1. - t),
                ))
            }
            Bar::Top => Some(([24., 20., 4., 47.], hot())),
            Bar::DashTrack => Some(([26., h - 21., 188., 4.], back)),
            Bar::Dash => Some((
                [26., h - 21., (1.88 * g.energy).max(0.1), 4.],
                if g.energy >= DASH_COST { cyan() } else { hot() },
            )),
            Bar::Life(i) => Some((
                [26. + i as f32 * 19., h - 36., 17., 8.],
                if g.hp as usize <= i * 10 {
                    back
                } else if g.hp <= 30 {
                    hot()
                } else {
                    white
                },
            )),
            Bar::Ammo(i) => Some((
                [w - 31. - i as f32 * 7., h - 33., 5., 15.],
                if i >= g.magazine as usize {
                    back
                } else if g.magazine < 6 {
                    hot()
                } else {
                    cyan()
                },
            )),
            Bar::Cross(i) => {
                let d = 6. + g.recoil * 62.;
                let c = if g.hit > 0. { hot() } else { white };
                let [x, y, width, height] = match i % 5 {
                    0 => [cx - 1.5, cy - 1.5, 3., 3.],
                    1 => [cx - d - 7., cy - 1., 7., 2.],
                    2 => [cx + d, cy - 1., 7., 2.],
                    3 => [cx - 1., cy - d - 7., 2., 7.],
                    _ => [cx - 1., cy + d, 2., 7.],
                };
                if i >= 5 {
                    Some((
                        [x - 1., y - 1., width + 2., height + 2.],
                        Color::BLACK.with_alpha(0.74),
                    ))
                } else {
                    Some(([x, y, width, height], c))
                }
            }
            Bar::Threat(i) => {
                let drone = g.drones.get(i)?;
                if let Some((x, y, scale)) = self.project(drone.p, drone.y)
                    && (0.0..w).contains(&x)
                    && (0.0..h).contains(&y)
                {
                    if drone.hp == drone.kind.health() {
                        return None;
                    }
                    let amount = drone.hp as f32 / drone.kind.health() as f32;
                    return Some((
                        [
                            x - 22.,
                            y - scale * 0.82 * drone.kind.size(),
                            44. * amount,
                            3.,
                        ],
                        hot(),
                    ));
                }
                let d = (drone.p - g.p).normalized();
                let f = g.forward();
                Some((
                    [
                        cx + 69. * d.dot(f.perp()) - 3.,
                        cy - 69. * d.dot(f) - 3.,
                        6.,
                        6.,
                    ],
                    hot().with_alpha(0.85),
                ))
            }
        }
    }

    fn label(&self, kind: Label) -> (String, f32, f32, Color) {
        let (w, h, g) = (self.w, self.h, self.game);
        let cx = w * 0.5;
        let white = Color::WHITE;
        let green = Color::rgb8(123, 255, 190);
        match kind {
            Label::Zone => ("RIFT  /  SURGE".into(), 38., 32., cyan()),
            Label::Wave => (format!("WAVE  {:02} / {WAVES:02}", g.wave), 36., 63., white),
            Label::Score => (
                format!("{}  HOSTILES     /     {:06}  PTS", g.drones.len(), g.score),
                w - 24.,
                36.,
                white,
            ),
            Label::Life => (
                format!("{:03}", g.hp),
                23.,
                h - 47.,
                if g.hp <= 30 { hot() } else { white },
            ),
            Label::Health => ("HP    /    DASH".into(), 111., h - 49., cyan()),
            Label::Ammo => (format!("{:02}", g.magazine), w - 23., h - 47., white),
            Label::Magazine => (
                (if g.reload > 0. {
                    "RELOADING"
                } else {
                    "ARC  /  24"
                })
                .into(),
                w - 89.,
                h - 49.,
                cyan(),
            ),
            Label::Phase if g.paused => ("PAUSED".into(), cx, h * 0.5 - 12., white),
            Label::Phase if g.phase == Phase::Down => {
                ("SIGNAL LOST".into(), cx, h * 0.5 - 12., hot())
            }
            Label::Phase if g.phase == Phase::Cleared => {
                ("RIFT SEALED".into(), cx, h * 0.5 - 12., cyan())
            }
            Label::Help if g.paused => (
                "P   /   RESUME                 ESC   /   EXIT".into(),
                cx,
                h * 0.5 + 35.,
                white,
            ),
            Label::Help if matches!(g.phase, Phase::Down | Phase::Cleared) => (
                format!("{} PTS       /       ENTER TO RESTART", g.score),
                cx,
                h * 0.5 + 35.,
                white,
            ),
            Label::Help if g.phase == Phase::Ready => (
                "WASD   MOVE      /      CLICK   FIRE      /      SPACE   DASH".into(),
                cx,
                h - 27.,
                white,
            ),
            Label::Note if g.break_time > 0. => (
                format!("NEXT WAVE   /   {:.1}", g.break_time),
                cx,
                82.,
                white,
            ),
            Label::Note if g.frag > 0. => ("DRONE DOWN".into(), cx, h * 0.5 + 54., hot()),
            Label::Note if g.pickup > 0. => ("CELL ABSORBED".into(), cx, h * 0.5 + 54., green),
            _ => (String::new(), cx, 0., white),
        }
    }
}

pub fn update(
    game: Res<Match>,
    viewport: FrameViewport,
    mut glows: Query<(&Glow, &mut ScreenImageVisual)>,
    mut bars: Query<(&Bar, &mut ScreenRectangleVisual)>,
    mut streaks: Query<(&Streak, &mut ScreenLineVisual)>,
    mut labels: Query<(&Label, &mut ScreenTextVisual)>,
) -> LogicResult {
    let w = viewport.logical().width();
    let h = viewport.logical().height();
    let screen = Screen {
        game: &game,
        w,
        h,
        focal: h * 0.5 / (scene::fov(&game) * 0.5).tan(),
    };
    for (&kind, mut glow) in &mut glows {
        if let Some(([x, y, w, h], c)) = screen.glow(kind) {
            glow.set_clip(ScreenClip::Unclipped);
            glow.set_geometry(Pos::new(x, y), Size::new(w, h))?;
            glow.set_tint(c)?;
        } else {
            glow.set_clip(ScreenClip::Empty);
        }
    }
    for (&kind, mut streak) in &mut streaks {
        if let Some((start, end, color)) = screen.streak(kind) {
            streak.set_clip(ScreenClip::Unclipped);
            streak.set_endpoints(start, end)?;
            streak.set_stroke(Stroke::new(2., color))?;
        } else {
            streak.set_clip(ScreenClip::Empty);
        }
    }
    for (&kind, mut bar) in &mut bars {
        if let Some(([x, y, w, h], c)) = screen.bar(kind) {
            bar.set_clip(ScreenClip::Unclipped);
            bar.set_geometry(Pos::new(x, y), Size::new(w, h))?;
            bar.set_color(c)?;
        } else {
            bar.set_clip(ScreenClip::Empty);
        }
    }
    for (&kind, mut label) in &mut labels {
        let (text, x, y, c) = screen.label(kind);
        if label.text() != text {
            label.set_text(&text)?;
        }
        label.set_position(Pos::new(x, y))?;
        label.set_tint(c)?;
    }
    Ok(())
}
