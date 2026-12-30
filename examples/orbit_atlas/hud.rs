//! Baselines and instruments share the 960 by 540 design coordinates.
//! Font styles share a single bundled DejaVu face.
use super::{
    game::{Control, Flight, JUMP_COST, SCAN_SPEED, SYSTEMS, TOTAL},
    scene::{cyan, fog, gold, mint},
};
use sim_logic::prelude::*;

const FONT: &[u8] = include_bytes!("../../tests/assets/text/DejaVuSans.ttf");
const SIZES: [f32; 11] = [8., 10., 12., 14., 16., 19., 23., 28., 34., 42., 54.];
pub const KEYS: [(&str, &str, f32, f32); 8] = [
    ("A D", "Turn", 32., 42.),
    ("W", "Thrust", 137., 28.),
    ("S", "Brake", 250., 28.),
    ("Tab", "Target", 352., 42.),
    ("F", "Pilot", 476., 28.),
    ("Space", "Survey", 571., 61.),
    ("J", "Jump", 715., 28.),
    ("R", "Restart", 814., 28.),
];

pub fn scale(view: LogicalViewport) -> f32 {
    (view.width() / 960.).min(view.height() / 540.)
}

pub fn target_tag(f: &Flight) -> Option<Vec2> {
    let goal = f.goal();
    let delta = goal.position - f.position;
    let tag = delta - Vec2::Y * (goal.radius + 28.);
    (delta.x().abs() < 380.
        && delta.y().abs() < 174.
        && tag.y() > -137.
        && tag.length() > 92.
        && f.scan == 0.)
        .then_some(tag)
}

pub fn configure(config: &mut AppConfig) {
    config.set_text_limits(TextLimits::new(SIZES.len(), FONT.len()));
    config.update_render_limits(|limits| {
        limits
            .with_max_screen_texts(40)
            .with_max_screen_text_bytes(2048)
            .with_max_screen_text_glyphs(1024)
    });
}

#[derive(Clone, Resource)]
pub struct Typefaces {
    styles: Vec<TextFont>,
    blank: ScreenTextVisual,
}

#[derive(Component)]
struct Caption(usize);

pub fn captions(app: &mut Application<Control>) -> LogicResult<Typefaces> {
    app.approve_component::<Caption>()?;
    let face = app.register_font(FONT.to_vec(), TextSettings::new(SIZES[0])?)?;
    let mut styles = vec![face.clone()];
    for size in &SIZES[1..] {
        styles.push(app.register_font_style(&face, TextSettings::new(*size)?)?);
    }
    let blank = ScreenTextVisual::new(face, "", LogicalScreenPosition::new(0., 0.))?;
    app.add_fallible_frame_system(update);
    Ok(Typefaces { styles, blank })
}

impl Typefaces {
    pub fn spawn(&self, world: &mut WorldBuilder) -> Result<(), WorldBuildError> {
        world.insert_resource(self.clone())?;
        for i in 0..26 {
            world.spawn((Caption(i), self.blank.clone()))?;
        }
        Ok(())
    }

    fn style(&self, desired: f32) -> &TextFont {
        let next = SIZES
            .windows(2)
            .position(|v| desired < (v[0] + v[1]) * 0.5)
            .unwrap_or(SIZES.len() - 1);
        &self.styles[next]
    }
}

fn instruction(f: &Flight) -> (std::borrow::Cow<'static, str>, Color) {
    let p = f.goal();
    if f.surveyed() {
        if f.fuel >= JUMP_COST {
            return ("J    Jump to the next system".into(), mint());
        }
        return ("Refuel near a charted planet".into(), gold());
    }
    if f.fuel < 0.1 {
        return ("S    Brake for reserve power".into(), gold());
    }
    if f.autopilot {
        return ("Autopilot engaged    /    F to cancel".into(), cyan());
    }
    if f.charted[p.id] {
        return ("Tab    Choose an uncharted planet".into(), mint());
    }
    if f.scan > 0. {
        return ("Keep holding Space".into(), cyan());
    }
    if !f.in_range(p) {
        return ("F    Engage autopilot".into(), cyan());
    }
    if f.velocity.length() > SCAN_SPEED {
        return (
            format!("S    Brake to {SCAN_SPEED} km/s or less").into(),
            gold(),
        );
    }
    ("Hold Space to survey".into(), gold())
}

fn update(
    view: FrameViewport,
    f: Res<Flight>,
    fonts: Res<Typefaces>,
    mut labels: Query<(&Caption, &mut ScreenTextVisual)>,
) -> LogicResult {
    use TextAlignment::{Center, Left, Right};
    let view = view.logical();
    let zoom = scale(view);
    let planet = f.goal();
    let range = (planet.position - f.position).length();
    let (action, tone) = instruction(&f);
    for (Caption(id), mut label) in &mut labels {
        let mut write = |text: &str, x: f32, y: f32, em: f32, align, color| -> LogicResult {
            let anchor = LogicalScreenPosition::new(
                (view.width() * 0.5 + (x - 480.) * zoom).round(),
                (view.height() * 0.5 + (y - 270.) * zoom).round(),
            );
            let style = fonts.style(em * zoom);
            if label.font() != style {
                label.set_font(style.clone())?;
            }
            if label.text() != text {
                label.set_text(text)?;
            }
            if label.position() != anchor {
                label.set_position(anchor)?;
            }
            if label.alignment() != align {
                label.set_alignment(align)?;
            }
            if label.tint() != color {
                label.set_tint(color)?;
            }
            Ok(())
        };
        if f.complete() || f.warp > 0. {
            let destination = SYSTEMS[(f.system + 1).min(SYSTEMS.len() - 1)];
            let (title, subtitle) = if f.complete() {
                (
                    "ATLAS COMPLETE",
                    "Nine worlds charted    /    R to fly again",
                )
            } else {
                (destination, "Jump drive engaged")
            };
            match *id {
                0 => write(title, 480., 272., 34., Center, Color::WHITE)?,
                1 => write(subtitle, 480., 310., 16., Center, cyan())?,
                2 if f.complete() => {
                    let discovery = f.planets[f.last_scan.unwrap_or(f.target)];
                    write(
                        &format!("{}   /   {}", discovery.name, discovery.discovery),
                        480.,
                        356.,
                        14.,
                        Center,
                        gold(),
                    )?;
                }
                _ => write("", 0., 0., 12., Left, Color::WHITE)?,
            }
            continue;
        }
        match *id {
            0 => write("O R B I T   A T L A S", 85., 40., 19., Left, Color::WHITE)?,
            1 => write(
                &format!("0{}   /   {}", f.system + 1, SYSTEMS[f.system]),
                85.,
                62.,
                14.,
                Left,
                cyan(),
            )?,
            2 => write(
                &format!("SURVEYS      {}  /  {TOTAL}", f.count()),
                480.,
                39.,
                12.,
                Center,
                Color::WHITE,
            )?,
            3 => write(
                &format!("FUEL    {:.0}%", f.fuel),
                32.,
                446.,
                14.,
                Left,
                if f.fuel < JUMP_COST {
                    gold()
                } else {
                    Color::WHITE
                },
            )?,
            4 => write(
                &format!("{:.0} km/s", f.velocity.length()),
                230.,
                446.,
                14.,
                Right,
                fog(),
            )?,
            5 => write(
                if f.refuelling {
                    "Refuelling"
                } else if f.fuel < 15. {
                    "Low fuel"
                } else {
                    ""
                },
                248.,
                464.,
                14.,
                Left,
                if f.refuelling { mint() } else { gold() },
            )?,
            6 => {
                let title = if f.surveyed() {
                    format!("{}   /   COMPLETE", SYSTEMS[f.system])
                } else {
                    format!("{}    /    {:.0} km", planet.name, range)
                };
                write(&title, 928., 442., 19., Right, Color::WHITE)?;
            }
            7 => write(&action, 928., 466., 16., Right, tone)?,
            8 => {
                if let Some(tag) = target_tag(&f) {
                    let state = if f.charted[planet.id] {
                        "CHARTED"
                    } else {
                        "TARGET"
                    };
                    write(
                        &format!("{}   /   {state}", planet.name),
                        480. + tag.x(),
                        274. - tag.y(),
                        12.,
                        Center,
                        gold(),
                    )?;
                } else {
                    write("", 0., 0., 12., Center, Color::WHITE)?;
                }
            }
            9 => write(
                if f.notice_time > 0. { f.notice } else { "" },
                480.,
                116.,
                14.,
                Center,
                mint(),
            )?,
            10..=25 => {
                let (key, help, x, w) = KEYS[(*id - 10) / 2];
                if id % 2 == 0 {
                    write(key, x + w * 0.5, 518., 14., Center, cyan())?;
                } else {
                    write(help, x + w + 9., 518., 14., Left, Color::WHITE)?;
                }
            }
            _ => write("", 0., 0., 12., Center, Color::WHITE)?,
        }
    }
    Ok(())
}
