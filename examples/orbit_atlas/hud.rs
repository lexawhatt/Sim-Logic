//! Scientific readout in screen space. H leaves a clear optical view.
use super::game::{AU, Control, Flight, LY, SPEEDS, SYSTEMS};
use sim_logic::prelude::*;

const FONT: &[u8] = include_bytes!("../../tests/assets/text/DejaVuSans.ttf");
const SIZES: [f32; 11] = [8., 10., 12., 14., 16., 19., 23., 28., 34., 42., 54.];
pub fn scale(view: LogicalViewport) -> f32 {
    (view.width() / 960.).min(view.height() / 540.)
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
struct Caption(usize, bool);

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
        let mut shadow = self.blank.clone();
        shadow
            .set_draw_order_depth(-1.)
            .map_err(|e| WorldBuildError::user(e.to_string()))?;
        for i in 0..13 {
            world.spawn((Caption(i, true), shadow.clone()))?;
            world.spawn((Caption(i, false), self.blank.clone()))?;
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

fn distance(km: f64) -> String {
    if km >= LY * 0.005 {
        format!("{:.3} ly", km / LY)
    } else if km >= 0.05 * AU {
        format!("{:.3} AU", km / AU)
    } else if km < 1. {
        format!("{:.0} m", km * 1000.)
    } else {
        let mut digits = format!("{km:.0}");
        for i in (1..digits.len()).rev().skip(2).step_by(3) {
            digits.insert(i, ',');
        }
        format!("{digits} km")
    }
}

fn update(
    view: FrameViewport,
    f: Res<Flight>,
    fonts: Res<Typefaces>,
    mut labels: Query<(&Caption, &mut ScreenTextVisual)>,
) -> LogicResult {
    use TextAlignment::{Left, Right};
    let view = view.logical();
    let zoom = scale(view);
    let (w, h) = (view.width() / zoom, view.height() / zoom);
    let p = f.goal();
    let d = f.distance();
    let cyan = Color::rgb8(133, 204, 232);
    let white = Color::rgb8(240, 244, 251);
    let fog = Color::rgb8(180, 198, 214);
    let mode = if f.travelling {
        "Approaching"
    } else if f.orbit {
        "Orbiting"
    } else {
        "Free flight"
    };
    let angular = 2. * (p.radius / d).min(1.).asin().to_degrees();
    let apparent = if angular >= 1. {
        format!("{angular:.2}°")
    } else if angular > 1. / 60. {
        format!("{:.2} arcmin", angular * 60.)
    } else {
        format!("{:.2} arcsec", angular * 3600.)
    };
    for (Caption(id, shadow), mut label) in &mut labels {
        if f.hidden {
            if !label.text().is_empty() {
                label.set_text("")?;
            }
            continue;
        }
        let mut write = |text: &str, x: f32, y: f32, em: f32, align, color| -> LogicResult {
            let inset = if *shadow { 1. } else { 0. };
            let color = if *shadow {
                Color::BLACK.with_alpha(0.91)
            } else {
                color
            };
            let anchor =
                LogicalScreenPosition::new((x * zoom).round() + inset, (y * zoom).round() + inset);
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
        match *id {
            0 => write(p.name, 26., 42., 28., Left, white)?,
            1 => write(
                &format!("{}   ·   {}", p.class, SYSTEMS[p.system]),
                27.,
                65.,
                14.,
                Left,
                cyan,
            )?,
            2 => write("Radius", 27., 97., 14., Left, fog)?,
            3 => write(&distance(p.radius), 135., 97., 14., Left, white)?,
            4 => write("Distance", 27., 118., 14., Left, fog)?,
            5 => write(&distance(d), 135., 118., 14., Left, white)?,
            6 => write("Apparent size", 27., 139., 14., Left, fog)?,
            7 => write(&apparent, 135., 139., 14., Left, white)?,
            8 => write(mode, 27., h - 47., 16., Left, cyan)?,
            9 => write(
                "WASD   Fly      Tab   Select      G   Approach      O   Orbit",
                27.,
                h - 23.,
                14.,
                Left,
                white,
            )?,
            10 => write(
                &format!("{}/s", distance(SPEEDS[f.speed_index])),
                w - 26.,
                h - 47.,
                16.,
                Right,
                white,
            )?,
            11 => write(
                &format!("FOV   {:.1}°", f.fov.to_degrees()),
                w - 26.,
                h - 23.,
                14.,
                Right,
                cyan,
            )?,
            12 => write("H   Hide info", w - 26., 35., 12., Right, fog)?,
            _ => write("", 0., 0., 12., Left, white)?,
        }
    }
    Ok(())
}
