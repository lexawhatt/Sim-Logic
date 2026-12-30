//! Translate one campaign snapshot into reusable screen images, shapes and labels.

use super::{
    Action, BUTTONS, Layout, TOP, Target,
    campaign::{
        CAPITALS, Campaign, DAY, FREE, GOAL, MILL_COST, PLAYER, Phase, RECRUIT_COST, SQUAD, TRAVEL,
    },
    map::{Atlas, COUNT, TOWNS},
};
use TextAlignment::{Center, Left, Right};
use sim_logic::prelude::*;

#[path = "cartography.rs"]
mod cartography;
use cartography::Region;
#[path = "panels.rs"]
mod panels;

const BOXES: usize = 260;
const LINES: usize = 200;
const LABELS: usize = 150;
const FONT: &[u8] = include_bytes!("../../tests/assets/text/DejaVuSans.ttf");

const INK: u32 = 0x101e27;
const PANEL: u32 = 0x192c37;
const RULE: u32 = 0x38505d;
const PAPER: u32 = 0xfff4d9;
const GOLD: u32 = 0xfad17b;
const MUTED: u32 = 0xa1b9bf;
const COLORS: [u32; 5] = [0x47d2bb, 0xfa7b62, 0xfcbd59, 0xb59ae8, 0xddcfae];
const SMALL: usize = 0;
const BODY: usize = 1;
const LARGE: usize = 2;

fn rgb(code: u32) -> Color {
    let [_, r, g, b] = code.to_be_bytes();
    Color::rgb8(r, g, b)
}

pub fn configure(config: &mut AppConfig) {
    config.set_text_limits(TextLimits::new(12, FONT.len()));
    config.set_render_limits(
        RenderLimits::default()
            .with_max_screen_texts(LABELS)
            .with_max_screen_text_bytes(8192)
            .with_max_screen_text_glyphs(4096)
            .with_max_screen_images(COUNT + 1)
            .with_max_screen_lines(LINES)
            .with_max_screen_rectangles(BOXES)
            .with_screen_scene_budget(SceneBudget::new(
                BOXES + LINES,
                0,
                180_000,
                4 << 20,
                8 << 20,
                16 << 20,
                1024,
            ))
            .with_frame_limits(FrameLimits::new(
                256,
                4096,
                500_000,
                48 << 20,
                80 << 20,
                4096,
            )),
    );
}

#[derive(Component, Clone, Copy)]
struct Slot(usize);

#[derive(Resource, Clone)]
struct Fonts(Vec<TextFont>);

pub struct Display {
    chart: Vec<(Region, ScreenImageVisual)>,
    fonts: Fonts,
    panel: ScreenRectangleVisual,
    line: ScreenLineVisual,
    label: ScreenTextVisual,
    background: WorldBackground,
}

pub fn prepare(app: &mut Application<Action>, map: &Atlas) -> LogicResult<Display> {
    app.approve_components::<(Slot, Region)>()?;
    app.add_fallible_frame_system(draw);
    let first = app.register_font(FONT.to_vec(), TextSettings::new(13.)?)?;
    let mut fonts = vec![first.clone()];
    for size in [16., 25., 10., 12., 19., 8., 10., 15., 16., 20., 31.] {
        fonts.push(app.register_font_style(&first, TextSettings::new(size)?)?);
    }
    let origin = LogicalScreenPosition::new(0., 0.);
    let mut panel =
        ScreenRectangleVisual::new(origin, LogicalScreenVector::new(1., 1.), Color::BLACK)?;
    panel.set_clip(ScreenClip::Empty);
    let mut line =
        ScreenLineVisual::new(origin, LogicalScreenPosition::new(1., 0.), 1., Color::BLACK)?;
    line.set_clip(ScreenClip::Empty);
    Ok(Display {
        chart: cartography::chart(app, map)?,
        fonts: Fonts(fonts),
        panel,
        line,
        label: ScreenTextVisual::new(first, "", origin)?,
        background: WorldBackground::new(rgb(INK))?,
    })
}

impl Display {
    pub fn spawn(&self, world: &mut WorldBuilder) -> Result<(), WorldBuildError> {
        world.insert_resource(self.background)?;
        world.insert_resource(self.fonts.clone())?;
        for &tile in &self.chart {
            world.spawn(tile)?;
        }
        for i in 0..BOXES {
            world.spawn((Slot(i), self.panel))?;
        }
        for i in 0..LINES {
            world.spawn((Slot(i), self.line))?;
        }
        for i in 0..LABELS {
            world.spawn((Slot(i), self.label.clone()))?;
        }
        Ok(())
    }
}

struct Label {
    content: String,
    at: LogicalScreenPosition,
    font: usize,
    tint: Color,
    align: TextAlignment,
}

struct Canvas {
    layout: Layout,
    boxes: Vec<ScreenRectangleVisual>,
    lines: Vec<ScreenLineVisual>,
    labels: Vec<Label>,
}

impl Layout {
    fn point(self, x: f32, y: f32) -> LogicalScreenPosition {
        LogicalScreenPosition::new(self.left + x * self.scale, self.top + y * self.scale)
    }

    fn extent(self, width: f32, height: f32) -> LogicalScreenVector {
        LogicalScreenVector::new(width * self.scale, height * self.scale)
    }
}

impl Canvas {
    fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, color: u32, radius: f32) -> LogicResult {
        // Quantize overlay geometry on the logical pixel grid. A full half-size
        // radius can collapse the straight edge of a tiny moving marker after
        // projection, leaving an invalid triangle in a retained screen scene.
        let point = self.layout.point(x, y).to_vec2();
        let width = (w * self.layout.scale).round().max(1.);
        let height = (h * self.layout.scale).round().max(1.);
        let corner = (radius * self.layout.scale)
            .round()
            .min((width.min(height) * 0.32).floor());
        let mut rect = ScreenRectangleVisual::rounded(
            LogicalScreenPosition::new(point.x().round(), point.y().round()),
            LogicalScreenVector::new(width, height),
            rgb(color),
            corner,
        )?;
        rect.set_draw_order_depth((self.lines.len() + self.boxes.len()) as f32)?;
        self.boxes.push(rect);
        Ok(())
    }

    fn line(&mut self, a: Vec2, b: Vec2, width: f32, color: u32) -> LogicResult {
        let snap = |p: Vec2| {
            let point = self.layout.point(p.x(), p.y()).to_vec2();
            LogicalScreenPosition::new(point.x().round(), point.y().round())
        };
        let start = snap(a);
        let end = snap(b);
        if start == end {
            return Ok(());
        }
        let mut line =
            ScreenLineVisual::new(start, end, (width * self.layout.scale).max(1.), rgb(color))?;
        line.set_draw_order_depth((self.lines.len() + self.boxes.len()) as f32)?;
        self.lines.push(line);
        Ok(())
    }

    fn text(
        &mut self,
        x: f32,
        y: f32,
        font: usize,
        align: TextAlignment,
        tint: u32,
        content: impl ToString,
    ) {
        let scale = self.layout.scale;
        let offset = if scale < 0.69 {
            6
        } else if scale < 0.93 {
            3
        } else if scale > 1.22 {
            9
        } else {
            0
        };
        self.labels.push(Label {
            content: content.to_string(),
            at: self.layout.point(x, y),
            font: font + offset,
            align,
            tint: rgb(tint),
        });
    }
}

fn position(i: usize) -> Vec2 {
    let (_, x, y) = TOWNS[i];
    Vec2::new(x as f32, y as f32 + TOP)
}

fn counters(
    canvas: &mut Canvas,
    game: &Campaign,
    map: &Atlas,
    hover: Option<Target>,
) -> LogicResult {
    let origin = position(game.selected);
    for (i, &adjacent) in map.borders[game.selected].iter().enumerate() {
        if adjacent && !game.finished() {
            let offset = (position(i) - origin).normalized() * 32.;
            canvas.line(origin + offset, position(i) - offset, 3., INK)?;
            canvas.line(origin + offset, position(i) - offset, 1.5, GOLD)?;
        }
    }
    for (from, route) in game.routes.iter().enumerate() {
        let Some(army) = route else { continue };
        let direction = (position(army.target) - position(from)).normalized();
        let normal = Vec2::new(-direction.y(), direction.x());
        let a = position(from) + direction * 30.;
        let b = position(army.target) - direction * 30.;
        let progress = 1.0 - (army.arrival - game.tick) as f32 / TRAVEL as f32;
        let head = a.lerp(b, progress);
        canvas.line(a, b, 6., INK)?;
        canvas.line(a, b, 3., COLORS[army.owner])?;
        for sign in [-1., 1.] {
            canvas.line(b, b - direction * 9. + normal * (sign * 6.), 3., INK)?;
        }
        canvas.rect(head.x() - 6., head.y() - 6., 12., 12., INK, 6.)?;
        canvas.rect(head.x() - 4., head.y() - 4., 8., 8., PAPER, 4.)?;
    }

    for (i, province) in game.tiles.iter().enumerate() {
        let (name, x, y) = TOWNS[i];
        let (x, y) = (x as f32, y as f32 + TOP);
        let capital = CAPITALS.get(province.owner) == Some(&i);
        let highlighted = i == game.selected || hover == Some(Target::Land(i));
        let linked = !game.finished() && map.borders[game.selected][i];
        let width = if capital || province.troops >= 100 {
            54.
        } else {
            40.
        };
        if highlighted || linked {
            canvas.rect(
                x - width * 0.5 - 3.,
                y - 15.,
                width + 6.,
                30.,
                if highlighted { PAPER } else { GOLD },
                7.,
            )?;
        }
        let field = if i == game.selected {
            GOLD
        } else if province.owner == FREE {
            0x4c493c
        } else {
            INK
        };
        let ink = if field == GOLD { INK } else { PAPER };
        canvas.rect(x - width * 0.5, y - 12., width, 24., field, 5.)?;
        canvas.text(
            x + if capital { 7. } else { 0. },
            y + 5.5,
            BODY,
            Center,
            ink,
            province.troops,
        );
        if capital {
            canvas.text(
                x - 15.,
                y + 5.5,
                BODY,
                Center,
                if field == GOLD { INK } else { GOLD },
                "★",
            );
        }
        if province.mill {
            canvas.rect(x + width * 0.5 - 5., y - 15., 9., 9., INK, 2.)?;
            canvas.rect(x + width * 0.5 - 3., y - 13., 5., 5., GOLD, 1.)?;
        }
        let label = if province.owner != FREE && !province.linked {
            "CUT OFF"
        } else {
            name
        };
        canvas.text(x, y + 28., SMALL, Center, INK, label);
    }
    Ok(())
}

#[allow(
    clippy::too_many_arguments,
    reason = "one frame samples the model and updates four disjoint visual pools"
)]
fn draw(
    input: FrameInput<Action>,
    viewport: FrameViewport,
    map: Res<Atlas>,
    game: Res<Campaign>,
    fonts: Res<Fonts>,
    mut images: Query<(&Region, &mut ScreenImageVisual)>,
    mut rectangles: Query<(&Slot, &mut ScreenRectangleVisual)>,
    mut lines: Query<(&Slot, &mut ScreenLineVisual)>,
    mut labels: Query<(&Slot, &mut ScreenTextVisual)>,
) -> LogicResult {
    let hover = input
        .pointer()
        .and_then(|p| Layout::hit(p, &map))
        .filter(|target| {
            // Native launchers often leave the pointer over the middle of the map.
            // Keep the opening hint until a legal target is under the pointer.
            game.phase != Phase::Ready
                || !matches!(target, Target::Land(i) if !map.borders[game.selected][*i])
        });
    let layout = Layout::new(viewport.logical());
    for (region, mut image) in &mut images {
        image.set_geometry(
            layout.point(region.x, region.y),
            layout.extent(region.width, region.height),
        )?;
        if let Some(i) = region.id {
            let tile = game.tiles[i];
            let color = if i == game.selected && !game.finished() {
                0x79ffe0
            } else if hover == Some(Target::Land(i)) {
                0xffe39d
            } else if tile.owner != FREE && !tile.linked {
                0x927a78
            } else {
                COLORS[tile.owner]
            };
            image.set_tint(rgb(color))?;
        }
    }
    let mut canvas = Canvas {
        layout,
        boxes: Vec::new(),
        lines: Vec::new(),
        labels: Vec::new(),
    };
    counters(&mut canvas, &game, &map, hover)?;
    panels::paint(&mut canvas, &game, &map, hover)?;
    if canvas.boxes.len() > BOXES || canvas.lines.len() > LINES || canvas.labels.len() > LABELS {
        return Err("dashboard exceeds its reserved visual slots".into());
    }
    for (slot, mut panel) in &mut rectangles {
        if let Some(&next) = canvas.boxes.get(slot.0) {
            *panel = next;
        } else {
            panel.set_clip(ScreenClip::Empty);
        }
    }
    for (slot, mut line) in &mut lines {
        if let Some(&next) = canvas.lines.get(slot.0) {
            *line = next;
        } else {
            line.set_clip(ScreenClip::Empty);
        }
    }
    for (slot, mut text) in &mut labels {
        if let Some(label) = canvas.labels.get(slot.0) {
            text.set_font(fonts.0[label.font].clone())?;
            text.set_text(&label.content)?;
            text.set_position(label.at)?;
            text.set_tint(label.tint)?;
            text.set_alignment(label.align)?;
            // Text is above all counters, grouped by font for atlas reuse.
            text.set_layer(Layer::new(1 + label.font as i32));
        } else {
            text.set_text("")?;
        }
    }
    Ok(())
}
