//! A compact dashboard in logical screen pixels.
use super::{Action, geometry::color};
use crate::model::{Job, Phase, SHIFT};
use sim_logic::prelude::*;

pub const FONT: &[u8] = include_bytes!("../../tests/assets/text/DejaVuSans.ttf");
const INK: u32 = 0x111e30;
const WHITE: u32 = 0xe9f6fb;
const YELLOW: u32 = 0xffca48;
const MINT: u32 = 0x7cf7c4;
const ROSE: u32 = 0xff87c7;

#[derive(Clone, Copy, Component)]
pub enum Panel {
    Header,
    Clock,
    Stripe(u8),
    Footer,
    Result,
}

#[derive(Clone, Copy, Component)]
pub enum Label {
    Title,
    Name,
    Cores,
    Damage,
    Clock,
    Tip,
    Controls,
    Result,
    Again,
}

pub struct Display {
    panels: Vec<(Panel, ScreenRectangleVisual)>,
    labels: Vec<(Label, ScreenTextVisual)>,
}

impl Display {
    pub fn new(app: &mut Application<Action>) -> LogicResult<Self> {
        let large = app.register_font(FONT.to_vec(), TextSettings::new(20.0)?)?;
        let regular = app.register_font_style(&large, TextSettings::new(15.0)?)?;
        let small = app.register_font_style(&large, TextSettings::new(13.0)?)?;
        let viewport = LogicalViewport::new(960.0, 540.0)?;
        let initial = Job::new();
        let mut panels = Vec::new();
        for part in [
            Panel::Header,
            Panel::Footer,
            Panel::Clock,
            Panel::Stripe(0),
            Panel::Stripe(1),
            Panel::Stripe(2),
            Panel::Result,
        ] {
            panels.push((part, panel(part, &initial, viewport)?));
        }
        let mut labels = Vec::new();
        for part in [
            Label::Title,
            Label::Name,
            Label::Cores,
            Label::Damage,
            Label::Clock,
            Label::Tip,
            Label::Controls,
            Label::Result,
            Label::Again,
        ] {
            let font = match part {
                Label::Title | Label::Clock | Label::Result => &large,
                Label::Controls | Label::Name => &small,
                _ => &regular,
            };
            let mut text =
                ScreenTextVisual::new(font.clone(), "", LogicalScreenPosition::new(0.0, 0.0))?;
            text.set_layer(Layer::new(4));
            set_label(part, &mut text, &initial, viewport)?;
            labels.push((part, text));
        }
        Ok(Self { panels, labels })
    }

    pub fn spawn(&self, world: &mut WorldBuilder) -> Result<(), WorldBuildError> {
        for &panel in &self.panels {
            world.spawn(panel)?;
        }
        for label in &self.labels {
            world.spawn(label.clone())?;
        }
        Ok(())
    }
}

pub fn refresh(
    job: Res<Job>,
    viewport: FrameViewport,
    mut panels: Query<(&Panel, &mut ScreenRectangleVisual)>,
    mut labels: Query<(&Label, &mut ScreenTextVisual)>,
) -> LogicResult {
    for (&kind, mut value) in &mut panels {
        *value = panel(kind, &job, viewport.logical())?;
    }
    for (&kind, mut value) in &mut labels {
        set_label(kind, &mut value, &job, viewport.logical())?;
    }
    Ok(())
}

fn panel(kind: Panel, job: &Job, viewport: LogicalViewport) -> LogicResult<ScreenRectangleVisual> {
    let (w, h) = (viewport.width(), viewport.height());
    let fraction = job.seconds_left / SHIFT;
    let (x, y, width, height, tint) = match kind {
        Panel::Header => (0.0, 0.0, w, 42.0, INK),
        Panel::Footer => (0.0, h - 58.0, w, 58.0, INK),
        Panel::Stripe(i) => (16.0 + i as f32 * 7.0, 13.0, 4.0, 17.0, YELLOW),
        Panel::Clock => (
            0.0,
            42.0,
            (w * fraction).max(1.0),
            3.0,
            if fraction > 0.25 { YELLOW } else { 0xff6a51 },
        ),
        Panel::Result => (w * 0.5 - 202.0, h * 0.5 - 46.0, 404.0, 92.0, INK),
    };
    let mut fill = color(tint);
    if matches!(kind, Panel::Result) && !job.finished() {
        fill = Color::TRANSPARENT;
    }
    let mut shape = ScreenRectangleVisual::new(
        LogicalScreenPosition::new(x, y),
        LogicalScreenVector::new(width, height),
        fill,
    )?;
    if !matches!(kind, Panel::Header | Panel::Footer) {
        shape.set_layer(Layer::new(2));
    }
    Ok(shape)
}

fn set_label(
    kind: Label,
    text: &mut ScreenTextVisual,
    job: &Job,
    viewport: LogicalViewport,
) -> LogicResult {
    use Label::*;
    use TextAlignment::{Center, Left, Right};
    let (w, h) = (viewport.width(), viewport.height());
    let tiny = w < 760.0;
    let message = match kind {
        Title => if tiny { "B/S" } else { "BREAKSHIFT" }.to_owned(),
        Name => if tiny { "" } else { "DOCK  09" }.to_owned(),
        Cores => format!("CORES   {} / 3",job.collected()),
        Damage => format!("LOSS   ${}",job.collateral),
        Clock if job.phase == Phase::Free => "FREE".into(),
        Clock => format!("{:02} s",job.seconds_left.ceil() as u32),
        Tip => match job.phase {
            Phase::Escaped => "All three cores delivered.".into(),
            Phase::Late => "Time ran out. Try drilling the low supports first.".into(),
            Phase::Alarm if job.collected() == 3 => "All cores secure! Return to the mint pad on the left.".into(),
            _ if !job.notice.is_empty() => job.notice.into(),
            Phase::Ready => "Cut the striped supports. Collect three pink cores. First hit starts the clock.".into(),
            Phase::Free => format!("Free demolition     /     {} blocks removed     /     {} collapsed",job.removed,job.collapsed),
            Phase::Alarm => "Drive over fallen cores. Keep clear of red fuel tanks to protect the cargo.".into(),
        },
        Controls => if tiny {
            "WASD drive    Space drill    E blast    R reset    Tab mode    Esc exit"
        } else {
            "WASD / arrows   Drive      LMB / Space   Drill      RMB / E   Blast      R   Restart      Tab   Change mode      Esc   Exit"
        }.into(),
        Result if job.phase == Phase::Escaped => format!("EXTRACTED     +${}",3000u32.saturating_sub(job.collateral)),
        Result if job.phase == Phase::Late => "SHIFT OVER".into(),
        Again if job.finished() => "R   Retry job        Tab   Free demolition".into(),
        _ => String::new(),
    };
    let (x, y, tint, align) = match kind {
        Title => (45.0, 29.0, WHITE, Left),
        Name => (196.0, 27.0, YELLOW, Left),
        Cores => (w * 0.48, 27.0, ROSE, Center),
        Damage => (w * 0.70, 27.0, WHITE, Center),
        Clock => (
            w - 18.0,
            29.0,
            if job.seconds_left > 8.0 {
                YELLOW
            } else {
                0xff8966
            },
            Right,
        ),
        Tip => (w * 0.5, h - 34.0, MINT, Center),
        Controls => (w * 0.5, h - 11.0, 0xb1cada, Center),
        Result => (w * 0.5, h * 0.5 - 3.0, YELLOW, Center),
        Again => (w * 0.5, h * 0.5 + 24.0, WHITE, Center),
    };
    if text.text() != message {
        text.set_text(&message)?;
    }
    text.set_position(LogicalScreenPosition::new(x, y))?;
    text.set_alignment(align)?;
    text.set_tint(color(tint))?;
    Ok(())
}
