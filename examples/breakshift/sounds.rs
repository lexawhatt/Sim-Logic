//! A drill stroke, a blast and a structural collapse have distinct attacks.
use crate::{
    app::Action,
    feedback::{self, Cue, cue, sweep},
    model::{Job, Phase},
};
use sim_logic::{audio::AudioPlayback, prelude::*};
pub const BANK: [Cue; 6] = [
    cue(0.18, |t, h, l| {
        (0.38 * h + 0.8 * l + 0.16 * sweep(t, 525., -1750.)) * (-16. * t).exp()
    }),
    cue(0.93, |t, h, l| {
        0.53 * h * (-21. * t).exp()
            + 1.72 * l * (-4.4 * t).exp()
            + 0.58 * sweep(t, 97., -105.) * (-6.7 * t).exp()
    }),
    cue(1.25, |t, h, l| {
        let grit = (sweep(t, 11., -3.) * sweep(t, 18., 7.)).abs();
        (grit + 0.18) * (0.38 * h + 1.6 * l) * (-2.6 * t).exp()
    }),
    cue(0.33, |t, h, _| {
        (0.27 * sweep(t, 770., 1040.) + 0.13 * h) * (-14. * t).exp()
    }),
    cue(0.68, |t, _, _| {
        0.13 * sweep(t, 345., 550.) * (-2.7 * t).exp()
    }),
    cue(0.15, |t, h, _| {
        (0.14 * h + 0.14 * sweep(t, 980., 0.)) * (-26. * t).exp()
    }),
];
pub fn connect(app: &mut Application<Action>) -> Option<AudioPlayback> {
    let (fx, output) = feedback::open(BANK)?;
    let mut previous = None;
    app.add_frame_system(move |g: Res<Job>| {
        let now = (
            g.impact,
            g.collapsed,
            g.collected(),
            g.phase,
            g.seconds_left.ceil() as u32,
        );
        let Some((impact, collapsed, cargo, phase, left)) = previous.replace(now) else {
            return;
        };
        if g.impact.is_some() && g.impact != impact {
            fx.play(usize::from(g.cooldown > 0.25))
        }
        if g.collapsed > collapsed {
            fx.play(2)
        }
        if now.2 > cargo || g.phase == Phase::Escaped && phase != g.phase {
            fx.play(3)
        }
        if g.phase == Phase::Alarm && phase != g.phase {
            fx.play(4)
        }
        if g.phase == Phase::Alarm && now.4 < left && now.4 <= 5 {
            fx.play(5)
        }
    });
    Some(output)
}
