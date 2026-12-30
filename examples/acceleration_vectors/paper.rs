//! Draw the ruled sheet once. One immutable sprite sits behind the moving body.
use sim_logic::prelude::*;

#[path = "../support/bitmap_font.rs"]
mod bitmap_font;

const WIDTH: usize = 960;
const HEIGHT: usize = 540;
pub const ZOOM: f32 = 20.0;
pub const CENTER: Vec2 = Vec2::new(6.0, 0.0);

type Ink = [u8; 3];
const PAPER: Ink = [249, 248, 241];
const INK: Ink = [22, 45, 60];
const PENCIL: Ink = [77, 94, 97];
const RED: Ink = [211, 66, 33];
const CYAN: Ink = [0, 122, 146];

pub fn acceleration_ink() -> Color {
    Color::rgb8(RED[0], RED[1], RED[2])
}

pub fn limits() -> RenderLimits {
    RenderLimits::default()
        .with_max_world_sprites(1)
        .with_frame_limits(FrameLimits::new(8, 4096, 512_000, 32 << 20, 4 << 20, 4096))
}

pub fn prepare<A: Action>(
    app: &mut Application<A>,
) -> LogicResult<(Transform2d, WorldSpriteVisual)> {
    let mut page = Paper(vec![255; WIDTH * HEIGHT * 4]);
    page.block(0, 0, WIDTH, HEIGHT, PAPER);
    page.heading();
    page.plot();
    page.instrument(90, "VELOCITY", CYAN);
    page.instrument(282, "ACCELERATION", RED);
    page.controls();
    let image = app.register_image_rgba8(WIDTH as u32, HEIGHT as u32, &page.0)?;
    let mut sheet = WorldSpriteVisual::new(image, Vec2::new(WIDTH as f32, HEIGHT as f32) / ZOOM)?;
    sheet.set_order(Layer::BACKGROUND, 0);
    Ok((Transform2d::new(CENTER)?, sheet))
}

struct Paper(Vec<u8>);

impl Paper {
    fn block(&mut self, x: usize, y: usize, w: usize, h: usize, ink: Ink) {
        for row in y..y + h {
            let start = (row * WIDTH + x) * 4;
            for pixel in self.0[start..start + w * 4].chunks_exact_mut(4) {
                pixel[..3].copy_from_slice(&ink);
            }
        }
    }

    fn label(&mut self, x: usize, y: usize, word: &str, scale: usize, ink: Ink) {
        for (i, letter) in word.bytes().enumerate() {
            for (row, bits) in bitmap_font::glyph(letter).into_iter().enumerate() {
                for col in 0..5 {
                    if bits & (16 >> col) != 0 {
                        self.block(
                            x + (i * 6 + col) * scale,
                            y + row * scale,
                            scale,
                            scale,
                            ink,
                        );
                    }
                }
            }
        }
    }

    fn heading(&mut self) {
        self.block(40, 19, 24, 7, RED);
        self.label(75, 19, "FIG. 01   /   PLANAR KINEMATICS", 1, PENCIL);
        self.label(40, 38, "MOTION VECTORS", 4, INK);
        for (x, name) in [(634, "ORBIT"), (742, "MANUAL"), (861, "PAUSE")] {
            self.label(x, 44, name, 2, PENCIL);
        }
    }

    fn plot(&mut self) {
        self.block(40, 90, 640, 360, [255, 252, 242]);
        let rule = |offset| match offset % 100 {
            0 => [218, 178, 151],
            20 | 40 | 60 | 80 => [234, 207, 184],
            _ => [247, 235, 217],
        };
        for x in (40..=680).step_by(5) {
            self.block(x, 90, 1, 360, rule(x + 40));
        }
        for y in (90..=450).step_by(5) {
            self.block(40, y, 640, 1, rule(y + 30));
        }
        for x in [40, 360, 680] {
            self.block(x, 90, 1, 360, PENCIL);
        }
        for y in [90, 270, 450] {
            self.block(40, y, 641, 1, PENCIL);
        }
        for x in (40..=680).step_by(20) {
            self.block(x, 267, 1, 7, PENCIL);
            self.block(x, 450, 1, 5, PENCIL);
        }
        for y in (90..=450).step_by(20) {
            self.block(357, y, 7, 1, PENCIL);
            self.block(36, y, 4, 1, PENCIL);
        }
        for (i, number) in ["-15", "-10", "-5", "0", "5", "10", "15"]
            .iter()
            .enumerate()
        {
            self.label(60 + i * 100 - number.len() * 3, 461, number, 1, PENCIL);
        }
        for (y, number) in [(170, "5"), (270, "0"), (370, "-5")] {
            self.label(29 - number.len() * 3, y - 3, number, 1, PENCIL);
        }
        self.label(20, 91, "Y", 2, INK);
        self.label(673, 460, "X", 2, INK);
        self.label(49, 100, "1 DIV / 1 M", 1, PENCIL);
    }

    fn instrument(&mut self, y: usize, name: &str, ink: Ink) {
        let x = 712;
        self.block(x, y, 216, 2, INK);
        self.block(x, y + 18, 36, 3, ink);
        for i in 0..8 {
            self.block(x + 28 + i, y + 12 + i, 1, 15 - i * 2, ink);
        }
        self.label(x + 50, y + 13, name, 2, ink);
        self.label(863, y + 50, "M/S", 2, PENCIL);
        if ink == RED {
            self.label(902, y + 46, "2", 1, PENCIL);
        }
        let baseline = y + 151;
        self.block(x, baseline - 65, 216, 65, [255, 252, 242]);
        for i in 0..=6 {
            self.block(x + 36 * i, baseline - 65, 1, 66, [222, 200, 178]);
        }
        for i in 0..=5 {
            self.block(x, baseline - 13 * i, 216, 1, [222, 200, 178]);
        }
        self.block(x, baseline, 217, 1, PENCIL);
        self.label(x - 16, baseline - 68, "10", 1, PENCIL);
        self.label(x - 10, baseline - 3, "0", 1, PENCIL);
        self.label(x, baseline + 10, "-6 S", 1, PENCIL);
        self.label(x + 199, baseline + 10, "NOW", 1, PENCIL);
    }

    fn controls(&mut self) {
        self.block(40, 483, 888, 1, PENCIL);
        for (x, key, action) in [
            (40, "WASD", "THRUST"),
            (259, "R", "REST"),
            (418, "SPACE", "ORBIT"),
            (642, "P", "PAUSE"),
            (819, "ESC", "EXIT"),
        ] {
            let width = 12 * key.len() + 16;
            self.block(x, 498, width, 28, INK);
            self.label(x + 9, 505, key, 2, PAPER);
            self.label(x + width + 10, 505, action, 2, INK);
        }
    }
}
