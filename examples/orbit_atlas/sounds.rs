//! Only the observer controls make a sound. Free flight itself is silent.
use crate::{
    feedback::{self, Cue, cue, sweep},
    game::{Control, Flight},
};
use sim_logic::{audio::AudioPlayback, prelude::*};

pub const BANK: [Cue; 5] = [
    cue(0.09, |t, h, l| (0.17 * h + 0.5 * l) * (-76. * t).exp()),
    cue(0.29, |t, h, _| {
        (0.12 * sweep(t, 720., 1200.) + 0.05 * h) * (-12. * t).exp()
    }),
    cue(0.55, |t, _, l| {
        (0.15 * sweep(t, 480., 2900.) + 0.16 * l) * (-5.2 * t).exp()
    }),
    cue(0.91, |t, h, l| {
        (0.27 * h + 1.7 * l + 0.17 * sweep(t, 135., -95.)) * (16. * t).min(1.) * (-3.5 * t).exp()
    }),
    cue(0.17, |t, h, l| {
        (0.12 * h + 0.24 * l) * (t * 24.).min(1.) * (-14. * t).exp()
    }),
];

pub fn connect(app: &mut Application<Control>) -> Option<AudioPlayback> {
    let (fx, output) = feedback::open(BANK)?;
    let mut previous = None;
    app.add_frame_system(move |f: Res<Flight>| {
        let now = (f.selected, f.speed_index, f.travelling, f.hidden);
        let Some((selection, speed, moving, hidden)) = previous.replace(now) else {
            return;
        };
        if f.hidden != hidden {
            fx.play(4);
        }
        if f.hidden {
            return;
        }
        if f.travelling && !moving {
            fx.play(3);
        } else if !f.travelling && moving {
            fx.play(2);
        } else if selection != f.selected {
            fx.play(1);
        } else if speed != f.speed_index {
            fx.play(0);
        }
    });
    Some(output)
}
