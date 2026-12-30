//! The body and acceleration shaft come from the World. Add instruments
//! after extraction, using the same interpolated origin as the body.
use crate::game::{
    BodyAction, Mode, paper,
    trace::{SAMPLES, Sample, Trace},
};
use sim_engine::{Scene, ShapeStyle};
use sim_logic::prelude::*;

pub fn draw(snapshot: DesktopSnapshot<BodyAction>, pass: &mut WorldPass) -> LogicResult {
    let scale = (snapshot.viewport.width() / 960.).min(snapshot.viewport.height() / 540.);
    pass.set_camera(Camera2d::new(paper::CENTER, paper::ZOOM * scale)?);
    let page = &mut Plot {
        scene: pass.geometry(),
        scale,
    };
    let mode = snapshot.runner.resource::<Mode>().ok_or("missing mode")?;
    let trace = snapshot.runner.resource::<Trace>().ok_or("missing trace")?;
    let [body] = snapshot.frame.resolved_circles() else {
        return Err("expected one marker".into());
    };
    let center = body.position();
    let ink = Color::rgb8(22, 45, 60);
    let cyan = Color::rgb8(0, 133, 160);
    let red = paper::acceleration_ink();
    for (x, active) in [
        (618., *mode == Mode::Orbit),
        (726., *mode == Mode::Manual),
        (845., snapshot.runner.is_paused()),
    ] {
        page.dot(
            point(x, 51.),
            6.,
            if active {
                red
            } else {
                Color::rgb8(206, 211, 203)
            },
        )?;
    }
    if let Some(current) = trace.0.back() {
        page.path(trace, ink)?;
        page.channel(trace, 241., cyan, |s| s.velocity.length())?;
        page.channel(trace, 433., red, |s| s.acceleration.length())?;

        // A second of velocity, shortened only at the boundary of the plot.
        let v = current.velocity;
        let mut fraction: f32 = 1.;
        for (p, speed, edge) in [(center.x(), v.x(), 15.7_f32), (center.y(), v.y(), 8.7_f32)] {
            if speed != 0. {
                fraction = fraction.min((edge.copysign(speed) - p) / speed);
            }
        }
        page.arrow(center, v * fraction, 6., cyan)?;
        // Redraw over the wider cyan line when both vectors are parallel.
        if let [line] = snapshot.frame.resolved_lines() {
            page.arrow(line.from(), line.to() - line.from(), 3.5, red)?;
        }
    }
    for (radius, color) in [(12., ink), (8., Color::rgb8(255, 251, 238)), (4., ink)] {
        page.dot(center, radius, color)?;
    }
    Ok(())
}

// Map positions on the original sheet to metres, with +Y pointing up.
fn point(x: f32, y: f32) -> Vec2 {
    Vec2::new(x - 360., 270. - y) / paper::ZOOM
}

struct Plot<'a> {
    scene: &'a mut Scene,
    scale: f32,
}

impl Plot<'_> {
    fn dot(&mut self, p: Vec2, radius: f32, color: Color) -> LogicResult {
        self.scene
            .try_circle(p, radius / paper::ZOOM, ShapeStyle::filled(color))?;
        Ok(())
    }

    fn stroke(&mut self, from: Vec2, to: Vec2, width: f32, color: Color) -> LogicResult {
        if (to - from).length() > 0.001 {
            self.scene.try_line(from, to, width * self.scale, color)?;
        }
        Ok(())
    }

    fn arrow(&mut self, p: Vec2, offset: Vec2, width: f32, color: Color) -> LogicResult {
        let tip = p + offset;
        self.stroke(p, tip, width, color)?;
        let head = offset.normalized() * (offset.length() * 0.4).min(0.85);
        for sign in [-1., 1.] {
            self.stroke(tip, tip - head + head.perp() * (sign * 0.55), width, color)?;
        }
        Ok(())
    }

    fn path(&mut self, trace: &Trace, ink: Color) -> LogicResult {
        let mut previous = None;
        for (age, sample) in trace.0.iter().rev().enumerate().step_by(3) {
            let strength = 1. - age as f32 / SAMPLES as f32;
            let p = sample.position;
            // Leave a gap across a wrap. Older observations fade to pencil.
            if let Some(last) = previous
                && (p - last).length() < 2.0
            {
                self.stroke(p, last, 2., ink.with_alpha(0.22 + 0.62 * strength))?;
            }
            if age % 15 == 0 {
                self.dot(
                    p,
                    2. + 2. * strength,
                    ink.with_alpha(0.35 + 0.65 * strength),
                )?;
            }
            previous = Some(p);
        }
        Ok(())
    }

    fn channel(
        &mut self,
        trace: &Trace,
        baseline: f32,
        ink: Color,
        read: fn(&Sample) -> f32,
    ) -> LogicResult {
        let mut previous = None;
        for (age, sample) in trace.0.iter().rev().enumerate().step_by(2) {
            let x = 928. - 216. * age as f32 / SAMPLES as f32;
            let y = baseline - 6.5 * read(sample).min(10.);
            let p = point(x, y);
            if let Some(last) = previous {
                self.stroke(p, last, 2.4, ink)?;
            } else {
                self.dot(p, 4., ink)?;
                self.number(read(sample), baseline - 109., ink)?;
            }
            previous = Some(p);
        }
        Ok(())
    }

    // Seven-segment meter with two decimal places. Above its range the
    // display shows dashes, never an invented speed or a wrapped digit.
    fn number(&mut self, value: f32, top: f32, ink: Color) -> LogicResult {
        const DIGITS: [u8; 10] = [0x3f, 0x06, 0x5b, 0x4f, 0x66, 0x6d, 0x7d, 0x07, 0x7f, 0x6f];
        let hundredths = (value * 100.).round() as usize;
        for (i, divisor) in [1000, 100, 10, 1].into_iter().enumerate() {
            let mask = if hundredths >= 10000 {
                0x40
            } else if i == 0 && hundredths < 1000 {
                0
            } else {
                DIGITS[hundredths / divisor % 10]
            };
            let x = 716. + i as f32 * 29. + if i >= 2 { 10. } else { 0. };
            for (bit, (x1, y1, x2, y2)) in [
                (2., 0., 16., 0.),
                (18., 2., 18., 12.),
                (18., 16., 18., 26.),
                (2., 28., 16., 28.),
                (0., 16., 0., 26.),
                (0., 2., 0., 12.),
                (2., 14., 16., 14.),
            ]
            .into_iter()
            .enumerate()
            {
                let color = if mask & (1 << bit) != 0 {
                    ink
                } else {
                    ink.with_alpha(0.08)
                };
                self.stroke(point(x + x1, top + y1), point(x + x2, top + y2), 4., color)?;
            }
        }
        if hundredths < 10000 {
            self.dot(point(773., top + 27.), 3., ink)?;
        }
        Ok(())
    }
}
