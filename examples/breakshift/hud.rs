//! A compact dashboard in logical screen pixels.
use super::{Action, geometry::color};
use crate::model::{Job, Phase};
use sim_logic::prelude::*;

pub const FONT: &[u8] = include_bytes!("../../tests/assets/text/DejaVuSans.ttf");
const INK: u32 = 0x181c23;
const WHITE: u32 = 0xe9f6fb;
const YELLOW: u32 = 0xffca48;
const MINT: u32 = 0x7cf7c4;
const ROSE: u32 = 0xff87c7;

#[derive(Clone, Copy, Component)]
pub enum Panel {
    Loadout,
    Meter,
    Clock,
    Bolt(u8),
    Cell(u8),
    Sight(u8),
    Tip,
    Tab,
    Result,
    Accent,
}

#[derive(Clone, Copy, Component)]
pub enum Label {
    Cores,
    Damage,
    Clock,
    Tip,
    Controls,
    Heading,
    Line(usize),
}

const HELP: [&str; 8] = [
    "WASD   Walk and strafe       Space   Jump",
    "Click to lock the pointer. Mouse or arrows aim.",
    "Left click / Q   Drill one block at the crosshair",
    "Right click / E   Blast nearby blocks",
    "F   Load core. First pickup starts a 12 s alarm.",
    "V   Survey dock        Tab   Free demolition",
    "R   Restart       Esc   Quit",
    "H   Resume",
];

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
            Panel::Loadout,
            Panel::Meter,
            Panel::Clock,
            Panel::Bolt(0),
            Panel::Bolt(1),
            Panel::Cell(0),
            Panel::Cell(1),
            Panel::Cell(2),
            Panel::Tip,
            Panel::Tab,
            Panel::Accent,
            Panel::Sight(0),
            Panel::Sight(1),
            Panel::Sight(2),
            Panel::Sight(3),
            Panel::Sight(4),
            Panel::Result,
        ] {
            panels.push((part, panel(part, &initial, viewport)?));
        }
        let mut labels = Vec::new();
        for part in [
            Label::Cores,
            Label::Damage,
            Label::Clock,
            Label::Tip,
            Label::Controls,
            Label::Heading,
        ]
        .into_iter()
        .chain((0..HELP.len()).map(Label::Line))
        {
            let font = match part {
                Label::Clock | Label::Heading => &large,
                Label::Controls | Label::Damage => &small,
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
    let (x, y, width, height, rgb, layer) = match kind {
        Panel::Loadout => (18., 17., 173., 63., INK, 0),
        Panel::Cell(i) => (
            117. + i as f32 * 21.,
            30.,
            16.,
            13.,
            if job.cores[i as usize].taken {
                ROSE
            } else {
                0x555463
            },
            1,
        ),
        Panel::Meter => (w - 151., 17., 133., 48., INK, 0),
        Panel::Clock => (
            w - 147.,
            21.,
            125.,
            40.,
            if job.phase == Phase::Alarm {
                0xff7051
            } else {
                YELLOW
            },
            1,
        ),
        Panel::Bolt(i) => (w - 140. + i as f32 * 106., 38., 5., 5., INK, 2),
        Panel::Tip => (18., h - 55., (w - 36.).clamp(1., 369.), 36., INK, 0),
        Panel::Accent => (18., h - 55., 4., 36., YELLOW, 1),
        Panel::Tab => (w - 207., h - 55., 189., 36., INK, 0),
        Panel::Sight(i) => {
            let (x, y, width, height) = match i {
                0 => (-10., -1., 6., 2.),
                1 => (4., -1., 6., 2.),
                2 => (-1., -10., 2., 6.),
                3 => (-1., 4., 2., 6.),
                _ => (-1., -1., 2., 2.),
            };
            (w * 0.5 + x, h * 0.5 + y, width, height, WHITE, 2)
        }
        Panel::Result if job.guide => (w * 0.5 - 228., h * 0.5 - 168., 456., 336., INK, 5),
        Panel::Result => (w * 0.5 - 202., h * 0.5 - 48., 404., 96., INK, 5),
    };
    let hidden = (matches!(kind, Panel::Result) && !job.guide && !job.finished())
        || (matches!(kind, Panel::Tip | Panel::Accent) && w < 610.)
        || (matches!(kind, Panel::Sight(_)) && (job.survey || job.guide || job.finished()));
    let fill = if hidden {
        Color::TRANSPARENT
    } else {
        color(rgb)
    };
    let mut shape = ScreenRectangleVisual::new(
        LogicalScreenPosition::new(x, y),
        LogicalScreenVector::new(width, height),
        fill,
    )?;
    shape.set_layer(Layer::new(layer));
    Ok(shape)
}

fn hint(job: &Job) -> &'static str {
    if job.survey {
        return "V   Return to the dock. Survey pauses time.";
    }
    if job.finished() {
        return "R   Start another shift";
    }
    if job.collected() == 3 && job.phase == Phase::Alarm {
        return "Return to the mint pad before time runs out.";
    }
    if job.nearby().is_some() {
        return if job.phase == Phase::Ready {
            "F   Load first core and start the 12 s alarm"
        } else {
            "F   Load this core"
        };
    }
    if !job.notice.is_empty() {
        return job.notice;
    }
    if job.phase == Phase::Free {
        return "Free demolition    /    Tab   Return to the job";
    }
    if job.phase == Phase::Alarm {
        return "F   Load each fallen core, then return to base";
    }
    if job.removed == 0 {
        return "Q   Drill both striped supports to drop a core";
    }
    if job.cores.iter().any(|c| c.height == 0.0) {
        return "Scout a route. First pickup starts the alarm.";
    }
    "Aim at the other striped support. Q   Drill"
}

fn set_label(
    kind: Label,
    text: &mut ScreenTextVisual,
    job: &Job,
    viewport: LogicalViewport,
) -> LogicResult {
    use Label::*;
    use TextAlignment::{Center, Left};
    let (w, h) = (viewport.width(), viewport.height());
    let money = 3000u32.saturating_sub(job.collateral);
    let (message, x, y, tint, align) = match kind {
        Cores => (format!("CORES  {}", job.collected()), 32., 42., WHITE, Left),
        Damage => (
            format!("PAY ${money}    LOSS ${}", job.collateral),
            32.,
            67.,
            0xc4d3db,
            Left,
        ),
        Clock => (
            match job.phase {
                Phase::Ready => "PREP".into(),
                Phase::Free => "FREE".into(),
                Phase::Escaped => "CLEAR".into(),
                Phase::Late => "LATE".into(),
                Phase::Alarm => format!("{:.1} s", job.seconds_left),
            },
            w - 84.,
            48.,
            INK,
            Center,
        ),
        Tip => (
            if w >= 610. { hint(job) } else { "" }.into(),
            33.,
            h - 32.,
            WHITE,
            Left,
        ),
        Controls => (
            if job.survey {
                "V   RETURN      H   HELP"
            } else {
                "V   SURVEY      H   HELP"
            }
            .into(),
            w - 112.,
            h - 32.,
            YELLOW,
            Center,
        ),
        Heading => {
            let label = match job.phase {
                _ if job.guide => "BREAKSHIFT   /   CONTROLS".into(),
                Phase::Escaped => format!("EXTRACTED     +${money}"),
                Phase::Late => "SHIFT OVER".into(),
                _ => String::new(),
            };
            (
                label,
                w * 0.5,
                h * 0.5 - if job.guide { 124. } else { 4. },
                YELLOW,
                Center,
            )
        }
        Line(i) if job.guide => (
            HELP[i].into(),
            w * 0.5,
            h * 0.5 - 86. + 30. * i as f32,
            WHITE,
            Center,
        ),
        Line(0) if job.finished() => (
            "R   Retry job       Tab   Free demolition".into(),
            w * 0.5,
            h * 0.5 + 25.,
            MINT,
            Center,
        ),
        Line(_) => (String::new(), 0., 0., WHITE, Center),
    };
    if text.text() != message {
        text.set_text(&message)?;
    }
    text.set_layer(Layer::new(if matches!(kind, Heading | Line(_)) {
        6
    } else {
        3
    }));
    text.set_position(LogicalScreenPosition::new(x, y))?;
    text.set_alignment(align)?;
    text.set_tint(color(tint))?;
    Ok(())
}
