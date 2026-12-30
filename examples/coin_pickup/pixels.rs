//! Original pixel art for the example. Everything is drawn once at startup.
//! Coordinates here are texels from the top left, with positive y pointing down.

struct Sheet(Vec<u8>);

impl Sheet {
    fn dot(&mut self, x: i32, y: i32, rgb: u32) {
        self.alpha(x, y, rgb, 255);
    }

    fn alpha(&mut self, x: i32, y: i32, rgb: u32, alpha: u8) {
        if (0..320).contains(&x) && (0..292).contains(&y) {
            let i = (y * 320 + x) as usize * 4;
            let [_, r, g, b] = rgb.to_be_bytes();
            self.0[i..i + 4].copy_from_slice(&[r, g, b, alpha]);
        }
    }

    fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, color: u32) {
        for row in y..y + h {
            for col in x..x + w {
                self.dot(col, row, color);
            }
        }
    }

    fn oval(&mut self, x: i32, y: i32, w: i32, h: i32, color: u32) {
        for j in -h..=h {
            for i in -w..=w {
                if i * i * h * h + j * j * w * w <= w * w * h * h {
                    self.dot(x + i, y + j, color);
                }
            }
        }
    }

    fn glint(&mut self, x: i32, y: i32, color: u32) {
        self.rect(x, y - 2, 1, 5, color);
        self.rect(x - 1, y, 3, 1, color);
    }

    fn glow(&mut self, x: i32, y: i32, radius: i32, color: u32, peak: f32) {
        for row in -radius..=radius {
            for col in -radius..=radius {
                let d = ((col * col + row * row) as f32).sqrt() / radius as f32;
                if d < 1. {
                    self.alpha(x + col, y + row, color, (peak * (1. - d).powi(2)) as u8);
                }
            }
        }
    }
}

// A stable little dither pattern, independent of the gameplay and its clock.
fn noise(x: i32, y: i32) -> i32 {
    let n = ((x * 977 + y * 211) as u32).wrapping_mul(0x9e37_79b9);
    ((n ^ (n >> 13)).wrapping_mul(0x85eb_ca6b) >> 24) as i32
}

fn mix(a: u32, b: u32, weight: f32) -> u32 {
    let w = weight.clamp(0., 1.);
    let channel = |bit| {
        let start = ((a >> bit) & 255_u32) as f32;
        let end = ((b >> bit) & 255_u32) as f32;
        (start + (end - start) * w) as u32
    };
    channel(16) << 16 | channel(8) << 8 | channel(0)
}

fn pine(s: &mut Sheet, x: i32, y: i32, height: i32, width: i32, shade: u32, light: u32) {
    let top = y - height;
    let trunk = (width / 6).max(1);
    s.rect(x - trunk, top + 2, 2 * trunk, height - 1, shade);
    for tier in 0..6 {
        let start = top + tier * height / 9;
        let length = height * (11 + tier) / 50;
        for row in 0..length {
            let span = row * width * (4 + tier) / (9 * length);
            for side in [-1, 1] {
                let edge = (noise(x + side, start + row / 3) % 3).min(span);
                for dx in 0..=span - edge {
                    let dy = (noise(x + side * dx / 2, start) % (trunk + 1)).min(dx);
                    let rim = side * (160 - x) > 0 && dx + 2 >= span && tier < 5;
                    let color = if rim && noise(x + dx, row) > 60 {
                        light
                    } else {
                        shade
                    };
                    s.dot(x + side * dx, start + row + dy, color);
                }
            }
        }
    }
}

fn sky(s: &mut Sheet) {
    for y in 0..64 {
        for x in 0..320 {
            let d = ((x - 160) as f32).hypot((y - 27) as f32);
            let glow = (1. - d / 80.).max(0.);
            let haze = mix(0x141e43, 0x28acb4, y as f32 / 58.);
            let band = (glow * glow * 12.).floor() / 12.;
            s.dot(x, y, mix(haze, 0xacffdd, band));
        }
    }
    for i in 0..40 {
        let x = 36 + noise(i, 2);
        let y = noise(i, 3) % 35;
        if i % 11 == 0 {
            s.glint(x, y, 0xcafbed);
        } else {
            s.dot(x, y, 0x80cdd4);
        }
    }
    s.oval(160, 25, 12, 12, 0x9bf9dc);
    s.oval(160, 25, 11, 11, 0xfff9c9);
    s.oval(162, 23, 8, 8, 0xfffee5);
    for (x, y, r) in [(154, 26, 2), (163, 18, 1), (158, 31, 2), (166, 29, 1)] {
        s.oval(x, y, r, r, 0xf7f2bd);
    }
    for (x, y, w) in [
        (105, 23, 19),
        (117, 22, 14),
        (126, 28, 9),
        (166, 31, 26),
        (181, 30, 16),
        (192, 20, 14),
        (130, 36, 23),
    ] {
        s.rect(x, y, w, 1, 0x96e6d7);
    }
    for (layer, spacing, height, shade, light) in [
        (0, 8, 12, 0x338b96, 0x59bbad),
        (1, 12, 19, 0x236379, 0x36979a),
        (2, 15, 25, 0x154459, 0x26767a),
        (3, 22, 38, 0x102c42, 0x186066),
    ] {
        for i in 0..(320 / spacing + 2) {
            let x = i * spacing + noise(i, layer) % 7 - 3;
            let edge = (x - 160).abs();
            if edge < layer * layer * 10 {
                continue;
            }
            let y = 53 + layer * 3 + edge / 28;
            let h = height + edge / 6 + noise(x, layer) % 12;
            s.rect(x - spacing / 2, y - 7, spacing + 6, 13, shade);
            pine(s, x, y, h, spacing, shade, light);
        }
    }
}

fn meadow(s: &mut Sheet) {
    for y in 50..180 {
        for x in 0..320 {
            let dx = (x - 160) as f32;
            let dy = (y - 96) as f32;
            let mottling = (noise(x / 6, y / 2) % 7) as f32 - 3.;
            let d = dx.hypot(dy * 2.) + mottling;
            let path = (dx - 13. * (dy / 10.).sin()).abs();
            if y < 52 + (dx.abs() / 13.) as i32 + noise(x / 4, 2) % 3 && path > 10. {
                continue;
            }
            let level = ((1. - d / 185.) * 10.).round() / 10.;
            let shade = mix(0x0d2839, 0x27826a, level);
            let pool = (1. - path / 80.).max(0.) * (1. - (y - 50) as f32 / 70.).max(0.);
            let color = mix(shade, 0x66c68c, pool);
            s.dot(x, y, color);
        }
    }

    // Glimmering horizontal grass strokes and short tufts.
    for i in 0..1450 {
        let x = (noise(i, 1) + i * 7) % 320;
        let y = 55 + noise(i, 3) % 121;
        let tone = match noise(i, 4) % 6 {
            0 => 0x439472,
            1 => 0x358065,
            2 => 0x247762,
            3 => 0x14605a,
            _ => 0x124751,
        };
        s.rect(x, y, 1 + noise(i, 5) % 4, 1, tone);
        if i % 7 == 0 {
            s.dot(x - 1, y - 1, tone);
            s.rect(x + 1, y - 2, 1, 2, tone);
            s.dot(x + 3, y - 1, tone);
        }
    }
    // Frame the play area with tree shadows and trunks.
    for side in [-1, 1] {
        for (distance, base, height, width) in
            [(124, 83, 73, 19), (149, 97, 112, 33), (158, 121, 123, 31)]
        {
            let x = 160 + side * distance;
            let y = base + if side == 1 { 5 } else { 0 };
            s.oval(x, y, width, 4, 0x0e3444);
            pine(s, x, y, height, width, 0x091e35, 0x17505b);
            s.rect(x - side * (width / 6), y - 21, 1, 20, 0x244654);
        }
    }
    // Plant the foreground in overlapping bands, with clusters of mushrooms.
    for (base, shade, leaf) in [
        (155, 0x103948, 0x258064),
        (166, 0x0a293d, 0x185351),
        (176, 0x081b31, 0x103950),
    ] {
        for i in -1..34 {
            let x = 10 * i + noise(i, base) % 5;
            let y = base + 9 + noise(i, base + 1) % 9 - (x - 160).abs().pow(3) / 70_000;
            let r = 7 + noise(x, base) % 7;
            s.oval(x, y, r, r - 2, shade);
            for j in -4..5 {
                let k = x + j * 2;
                let top = y - r + noise(k, base) % 6;
                s.rect(k, top, 2, 5, shade);
                if noise(k, base + 2) > 92 {
                    s.rect(k, top, 2, 1, leaf);
                    s.dot(k - 1, top - 1, leaf);
                }
            }
        }
    }
    for (x, y) in [(22, 111), (38, 134), (64, 151), (265, 150), (297, 121)] {
        for (dx, dy, r) in [(0, 0, 4), (6, 3, 2)] {
            let (u, v) = (x + dx, y + dy);
            s.rect(u - 1, v - 3, 2, 4, 0xffdab1);
            s.oval(u, v - 4, r, 2, 0xe75855);
            s.rect(u - r + 1, v - 5, r, 1, 0xff885a);
            s.dot(u - 1, v - 5, 0xffe7bd);
            s.dot(u + 1, v - 4, 0xffe7bd);
        }
    }
    for (x, y) in [
        (85, 79),
        (39, 81),
        (90, 118),
        (38, 105),
        (201, 81),
        (232, 148),
        (278, 108),
        (286, 92),
        (137, 132),
        (184, 65),
        (118, 151),
    ] {
        for (i, j) in [(0, 0), (3, -2), (5, 1)] {
            s.rect(x + i, y + j, 1, 3, 0x4caa78);
            s.rect(x + i - 1, y + j, 2, 1, 0xa1c9ee);
            s.dot(x + i, y + j - 1, 0xfff4e8);
        }
    }
}

fn fox(s: &mut Sheet, step: i32) {
    let x = 180 + 28 * step;
    let y = 181 - i32::from(step == 1);
    s.oval(x + 14, 203, 10, 2, 0x103e44);
    for (j, row) in [
        ".........##..........##.",
        ".........#o#........#o#.",
        ".........#ro##....##ro#.",
        ".........#rwoo####oowr#.",
        ".........#rwwooooowwwr#.",
        ".........#roooyyyoooor#.",
        "........#roooyyyyyoooor#",
        "........#rooyyoyoyyoorr#",
        ".####...#oo##oooooo##or#",
        ".#ww#..#roo##oowwoo##orr#",
        ".#wwww##wwoowwwwwwwwooww#",
        ".#wwwo#.#wwwwww##wwwwww#",
        "..#ooo#..#wwwwwwwwwwww#.",
        "..#oyoo#.##rrwwwwwwrr##.",
        "...#yoo##tt####tttt##...",
        "...#roo#tt#eeeeeeee#....",
        "....#rr###oowwwwwro#....",
        ".....##r#roowwwwwro#....",
        ".......##rwowwwwwow#....",
        ".........##roooorr##....",
    ]
    .iter()
    .enumerate()
    {
        for (i, c) in row.bytes().enumerate() {
            let color = match c {
                b'#' => 0x261c31,
                b'o' => 0xff8938,
                b'y' => 0xffb342,
                b'r' => 0xc44229,
                b'w' => 0xfff4cf,
                b't' => 0x3ff4d4,
                b'e' => 0x1197a4,
                _ => continue,
            };
            s.dot(x + i as i32, y + j as i32, color);
        }
    }
    let stride = if step == 1 {
        1
    } else if step == 2 {
        -1
    } else {
        0
    };
    s.rect(x + 10 + stride, y + 20, 4, 2, 0x241d33);
    s.rect(x + 17 - stride, y + 20, 4, 2, 0x241d33);
    s.rect(x + 11 + stride, y + 20, 2, 1, 0xfce2bf);
    s.rect(x + 18 - stride, y + 20, 2, 1, 0xfce2bf);
}

fn coin(s: &mut Sheet, x: i32, y: i32, phase: i32) {
    let bob = [0, -1, -1, 0, 1, 1][phase as usize];
    s.oval(x, y + 8, 5, 1, 0x124846);
    s.glow(x, y, 13, 0xffc024, 138.);
    let y = y + bob;
    s.oval(x, y, 6, 6, 0x68311e);
    s.oval(x, y, 5, 5, 0xf97b15);
    s.oval(x, y - 1, 5, 5, 0xffe65a);
    s.oval(x, y - 1, 4, 4, 0xd77814);
    s.oval(x, y, 4, 4, 0xffb729);
    s.rect(x - 2, y - 5, 4, 1, 0xfffee3);
    s.rect(x - 4, y - 4, 2, 1, 0xfffee3);
    s.oval(x, y, 2, 2, 0xe88613);
    s.rect(x - 1, y - 2, 3, 4, 0xffed6a);
    s.rect(x, y - 3, 1, 5, 0xffffc7);
    s.rect(x - 2, y - 1, 5, 1, 0xffffc7);
    if phase == 0 {
        s.glint(x + 5, y - 5, 0xfffbd4);
    }
    if phase == 1 {
        s.dot(x + 7, y - 6, 0xffffff);
    }
}

fn label(s: &mut Sheet, x: i32, y: i32, text: &str, scale: i32, color: u32) {
    for (index, ch) in text.chars().enumerate() {
        let rows = match ch {
            '0' | 'O' => [14, 17, 17, 17, 17, 17, 14],
            '1' => [4, 12, 4, 4, 4, 4, 14],
            '2' => [14, 17, 1, 2, 4, 8, 31],
            '3' => [30, 1, 1, 14, 1, 1, 30],
            '4' => [2, 6, 10, 18, 31, 2, 2],
            '5' => [31, 16, 16, 30, 1, 1, 30],
            '6' => [14, 16, 16, 30, 17, 17, 14],
            '7' => [31, 1, 2, 4, 4, 8, 8],
            '8' => [14, 17, 17, 14, 17, 17, 14],
            '9' => [14, 17, 17, 15, 1, 1, 14],
            '/' => [1, 1, 2, 4, 8, 16, 16],
            'A' => [14, 17, 17, 31, 17, 17, 17],
            'C' => [15, 16, 16, 16, 16, 16, 15],
            'D' => [30, 17, 17, 17, 17, 17, 30],
            'E' => [31, 16, 16, 30, 16, 16, 31],
            'G' => [15, 16, 16, 23, 17, 17, 14],
            'I' => [14, 4, 4, 4, 4, 4, 14],
            'L' => [16, 16, 16, 16, 16, 16, 31],
            'M' => [17, 27, 21, 21, 17, 17, 17],
            'N' => [17, 25, 21, 21, 19, 17, 17],
            'P' => [30, 17, 17, 30, 16, 16, 16],
            'R' => [30, 17, 17, 30, 20, 18, 17],
            'S' => [15, 16, 16, 14, 1, 1, 30],
            'T' => [31, 4, 4, 4, 4, 4, 4],
            'V' => [17, 17, 17, 17, 10, 10, 4],
            'W' => [17, 17, 17, 21, 21, 21, 10],
            'Y' => [17, 17, 10, 4, 4, 4, 4],
            _ => [0; 7],
        };
        for (j, row) in rows.iter().enumerate() {
            for i in 0..5 {
                if row & (16 >> i) != 0 {
                    s.rect(
                        x + (6 * index as i32 + i) * scale,
                        y + j as i32 * scale,
                        scale,
                        scale,
                        color,
                    );
                }
            }
        }
    }
}

fn panel(s: &mut Sheet, x: i32, y: i32, w: i32, h: i32) {
    for (i, c) in [(0, 0x061726), (1, 0x53847a), (2, 0x102535)] {
        s.rect(x + i + 2, y + i, w - 2 * i - 4, h - 2 * i, c);
        s.rect(x + i, y + i + 2, w - 2 * i, h - 2 * i - 4, c);
    }
}

fn interface(s: &mut Sheet) {
    let parchment = 0xfff1cc;
    let mint = 0x9bdcbd;
    panel(s, 72, 160, 176, 16);
    label(s, 80, 165, "WASD / ARROWS", 1, parchment);
    label(s, 162, 165, "MOVE", 1, mint);
    s.rect(191, 164, 1, 9, 0x49746d);
    label(s, 199, 165, "R", 1, parchment);
    label(s, 211, 165, "RESET", 1, mint);
    for n in 0..10 {
        let (x, y) = (n % 5 * 48, 210 + n / 5 * 20);
        panel(s, x, y, 48, 20);
        s.oval(x + 11, y + 10, 6, 6, 0xe88421);
        s.oval(x + 11, y + 9, 5, 5, 0xffdf5b);
        s.oval(x + 11, y + 9, 3, 3, 0xf79816);
        s.glint(x + 11, y + 9, 0xfff58a);
        label(s, x + 21, y + 6, &n.to_string(), 1, parchment);
        label(s, x + 29, y + 6, "/", 1, 0x639388);
        label(s, x + 37, y + 6, "9", 1, 0xffe27c);
    }
    panel(s, 0, 250, 136, 42);
    label(s, 39, 257, "CLEAR", 2, 0xffe27c);
    s.glint(23, 264, 0xffe27c);
    s.glint(112, 264, 0xffe27c);
    label(s, 27, 278, "R   PLAY AGAIN", 1, parchment);
}

pub(super) fn atlas() -> Vec<u8> {
    let mut sheet = Sheet(vec![0; 320 * 292 * 4]);
    sky(&mut sheet);
    meadow(&mut sheet);
    sheet.0[320 * 180 * 4..].fill(0);
    for frame in 0..6 {
        coin(&mut sheet, 15 + 30 * frame, 195, frame);
    }
    for step in 0..3 {
        fox(&mut sheet, step);
    }
    for glow in 0..4 {
        let x = 271 + 14 * glow;
        sheet.glow(x, 187, 6, 0xb4fc58, 75. + 28. * glow as f32);
        sheet.dot(x, 187, 0xf4ffab);
        if glow == 3 {
            sheet.glint(x, 187, 0xf7ffae);
        }
    }
    interface(&mut sheet);
    sheet.0
}
