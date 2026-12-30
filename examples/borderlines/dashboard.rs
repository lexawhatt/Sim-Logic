//! Translate one campaign snapshot into reusable screen images, shapes and labels.

use super::{
    Action, CELL, EAST, Layout, SLIDER, TRACK,
    campaign::{Campaign, GOAL, PLAYER, Phase, SECOND},
    map::{Atlas, HEIGHT, SIDES, WIDTH, distance, index, neighbors},
};
use TextAlignment::{Center, Left, Right};
use sim_logic::prelude::*;

#[path = "cartography.rs"]
mod cartography;
use cartography::Region;
#[path = "panels.rs"]
mod panels;

const BOXES: usize = 3900;
const LINES: usize = 48;
const LABELS: usize = 80;
const FONT: &[u8] = include_bytes!("../../tests/assets/text/DejaVuSans.ttf");

const INK: u32 = 0x182429;
const PANEL: u32 = 0x213238;
const RULE: u32 = 0x41545a;
const PAPER: u32 = 0xfff4d9;
const GOLD: u32 = 0xfad17b;
const MUTED: u32 = 0xa1b9bf;
const COLORS: [u32; SIDES] = [
    0x36f0c2, 0xf97875, 0xbca1fc, 0xffbd65, 0x94cced, 0xf1a1c6, 0xb1da6a, 0xf08d55, 0xa1aedf,
    0x80d5e0, 0xe9d65b, 0xe486a1,
];
const NAMES: [&str; SIDES] = [
    "YOU", "Mere", "Rill", "Tarn", "Isen", "Vale", "Ember", "Lune", "Fell", "Aster", "Glen",
    "Oriel",
];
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
            .with_max_screen_images(2)
            .with_max_screen_lines(LINES)
            .with_max_screen_rectangles(BOXES)
            .with_screen_scene_budget(SceneBudget::new(
                BOXES + LINES,
                0,
                180_000,
                4 << 20,
                8 << 20,
                16 << 20,
                4096,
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
        let end = self.layout.point(x + w, y + h).to_vec2();
        let width = (end.x().round() - point.x().round()).max(1.);
        let height = (end.y().round() - point.y().round()).max(1.);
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
        let baseline = self.layout.point(x, y).to_vec2();
        self.labels.push(Label {
            content: content.to_string(),
            at: LogicalScreenPosition::new(baseline.x().round(), baseline.y().round()),
            font: font + offset,
            align,
            tint: rgb(tint),
        });
    }
}

fn center(p: usize) -> Vec2 {
    Vec2::new(
        ((p % WIDTH) as f32 + 0.5) * CELL,
        ((p / WIDTH) as f32 + 0.5) * CELL,
    )
}

fn shade(color: u32) -> u32 {
    ((color >> 1) & 0x7f7f7f) + ((color >> 3) & 0x1f1f1f)
}

// A horizontal run of the same color needs one rectangle, regardless of length.
// Two passes give every territory a dark silhouette and a crisp colored fill.
fn territories(canvas: &mut Canvas, game: &Campaign) -> LogicResult {
    let mut totals = [(0, 0); SIDES];
    let mut rows = Vec::new();
    for y in 0..HEIGHT {
        let mut x = 0;
        while x < WIDTH {
            let side = game.owner[index(x, y)];
            if side >= SIDES {
                x += 1;
                continue;
            }
            let first = x;
            while x < WIDTH && game.owner[index(x, y)] == side {
                totals[side].0 += x;
                totals[side].1 += y;
                x += 1;
            }
            rows.push((
                side,
                first as f32 * CELL,
                y as f32 * CELL,
                (x - first) as f32 * CELL,
            ));
        }
    }
    for &(side, x, y, w) in &rows {
        if side != PLAYER && rows.len() * 2 + 90 > BOXES {
            continue;
        }
        canvas.rect(
            x - 2.,
            y - 2.,
            w + 4.,
            CELL + 4.,
            if side == PLAYER {
                INK
            } else {
                shade(COLORS[side])
            },
            0.,
        )?;
    }
    for &(side, x, y, w) in &rows {
        canvas.rect(x, y, w, CELL, COLORS[side], 0.)?;
    }

    // Mark shared fronts inside the two fills, so even adjacent opponents
    // with similar colors have a clear dividing line. Coalesce straight runs.
    let mut fronts = Vec::new();
    for (rows, cols, stride, step) in [(HEIGHT, WIDTH, WIDTH, 1), (WIDTH, HEIGHT, 1, WIDTH)] {
        for row in 1..rows {
            let mut start = 0;
            let mut previous = None;
            for col in 0..=cols {
                let p = row * stride + col * step;
                let front = if col == cols {
                    None
                } else {
                    let a = game.owner[p];
                    let b = game.owner[p - stride];
                    if a != b && a < SIDES && b < SIDES {
                        Some(if a == PLAYER || b == PLAYER {
                            INK
                        } else {
                            0x514b48
                        })
                    } else {
                        None
                    }
                };
                if previous == front {
                    continue;
                }
                if let Some(color) = previous {
                    let along = start as f32 * CELL;
                    let border = if color == INK { 3. } else { 1. };
                    let across = row as f32 * CELL - border * 0.5;
                    let len = (col - start) as f32 * CELL;
                    fronts.push(if step == 1 {
                        (along, across, len, border, color)
                    } else {
                        (across, along, border, len, color)
                    });
                }
                start = col;
                previous = front;
            }
        }
    }
    fronts.sort_unstable_by_key(|segment| segment.4 != INK);
    let available = BOXES.saturating_sub(canvas.boxes.len() + 80);
    for (x, y, w, h, color) in fronts.into_iter().take(available) {
        canvas.rect(x, y, w, h, color, 0.)?;
    }

    // Anchor a label to an interior cell near the center of mass. A crescent's
    // geometric center may actually belong to the sea or to another player.
    let mut anchors = [(i32::MAX, 0); SIDES];
    for (p, &side) in game.owner.iter().enumerate() {
        if side >= SIDES {
            continue;
        }
        let area = game.area[side];
        let mid = index(totals[side].0 / area, totals[side].1 / area);
        let exposed = neighbors(p)
            .into_iter()
            .filter(|&q| game.owner[q] != side)
            .count() as i32;
        let score = distance(p, mid) + 70 * exposed;
        anchors[side] = anchors[side].min((score, p));
    }
    for (side, &(_, p)) in anchors.iter().enumerate() {
        if game.area[side] == 0 {
            continue;
        }
        let c = center(p);
        let (x, y) = (c.x(), c.y());
        if game.finished() && (390.0..890.).contains(&x) && (235.0..401.).contains(&y) {
            continue;
        }
        if game.area[side] > 100 {
            canvas.text(x, y - 4., SMALL, Center, INK, NAMES[side]);
            canvas.text(
                x,
                y + 17.,
                if side == PLAYER { LARGE } else { BODY },
                Center,
                INK,
                game.reserve[side],
            );
        } else {
            canvas.rect(x - 17., y - 10., 34., 18., INK, 0.)?;
            canvas.text(x, y + 4., SMALL, Center, COLORS[side], game.reserve[side]);
        }
    }

    if let Some(wave) = game.waves[PLAYER] {
        let focus = center(wave.focus);
        let radius = 9. + (game.tick % 8) as f32;
        for sign in [-1., 1.] {
            for other in [-1., 1.] {
                let corner = focus + Vec2::new(sign * radius, other * radius);
                canvas.line(corner, corner - Vec2::new(sign * 6., 0.), 3., INK)?;
                canvas.line(corner, corner - Vec2::new(0., other * 6.), 3., INK)?;
            }
        }
    } else if game.phase == Phase::Ready {
        let target = center(EAST);
        let start = target - Vec2::new(50., 0.);
        for (width, ink) in [(8., INK), (4., COLORS[PLAYER])] {
            canvas.line(start, target, width, ink)?;
            for sign in [-1., 1.] {
                canvas.line(target, target + Vec2::new(-11., sign * 9.), width, ink)?;
            }
        }
    }
    Ok(())
}

#[allow(
    clippy::too_many_arguments,
    reason = "one frame samples the model and updates four disjoint visual pools"
)]
fn draw(
    viewport: FrameViewport,
    map: Res<Atlas>,
    game: Res<Campaign>,
    fonts: Res<Fonts>,
    mut images: Query<(&Region, &mut ScreenImageVisual)>,
    mut rectangles: Query<(&Slot, &mut ScreenRectangleVisual)>,
    mut lines: Query<(&Slot, &mut ScreenLineVisual)>,
    mut labels: Query<(&Slot, &mut ScreenTextVisual)>,
) -> LogicResult {
    let layout = Layout::new(viewport.logical());
    for (_, mut image) in &mut images {
        image.set_geometry(layout.point(0., 0.), layout.extent(1280., 640.))?;
    }
    let mut canvas = Canvas {
        layout,
        boxes: Vec::new(),
        lines: Vec::new(),
        labels: Vec::new(),
    };
    territories(&mut canvas, &game)?;
    panels::paint(&mut canvas, &game, &map)?;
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
