//! A six-second record at the example's default 60 ticks per second.
use sim_logic::prelude::*;
use std::collections::VecDeque;

pub const SAMPLES: usize = 360;

#[derive(Clone, Copy)]
#[cfg_attr(
    test,
    allow(dead_code, reason = "the headless line test has no desktop reader")
)]
pub struct Sample {
    pub position: Vec2,
    pub velocity: Vec2,
    pub acceleration: Vec2,
}

// The headless line test shares this module without the desktop reader.
#[derive(Resource, Default)]
pub struct Trace(pub VecDeque<Sample>);

impl Trace {
    pub fn clear(&mut self) {
        self.0.clear();
    }

    pub fn record(&mut self, position: Vec2, velocity: Vec2, acceleration: Vec2) {
        if self.0.len() == SAMPLES {
            self.0.pop_front();
        }
        self.0.push_back(Sample {
            position,
            velocity,
            acceleration,
        });
    }

    // Start with a complete graph. Reverse the same two Euler steps used by
    // the orbit, first undoing the position change, then the velocity change.
    pub fn prime(&mut self, mut p: Vec2, mut v: Vec2, dt: f32) {
        self.clear();
        for _ in 0..SAMPLES {
            let previous = p - v * dt;
            let a = -previous;
            self.0.push_front(Sample {
                position: p,
                velocity: v,
                acceleration: a,
            });
            v -= a * dt;
            p = previous;
        }
    }
}
