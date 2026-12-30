//! A short stroke marks an order. A heavier stamp marks a rival leaving the map.
use crate::{
    feedback::{self, Cue, cue, sweep},
    game::{
        Action,
        campaign::{Campaign, PLAYER, Phase},
    },
};
use sim_logic::{audio::AudioPlayback, prelude::*};
pub const BANK: [Cue; 5] = [
    cue(0.10, |t, h, l| {
        (0.19 * h + 0.6 * l + 0.13 * sweep(t, 585., -220.)) * (-70. * t).exp()
    }),
    cue(0.30, |t, h, l| {
        (0.13 * h + 0.34 * l) * (-18. * (t - 0.11).abs()).exp()
    }),
    cue(0.31, |t, h, l| {
        (1.4 * l + 0.45 * h + 0.32 * sweep(t, 175., -345.)) * (-24. * t).exp()
    }),
    cue(0.36, |t, h, l| {
        (0.24 * h + 0.86 * l + 0.22 * sweep(t, 96., -151.)) * (-14. * t).exp()
    }),
    cue(0.17, |t, h, _| {
        (0.19 * h + 0.12 * sweep(t, 1320., -230.)) * (-26. * t).exp()
    }),
];

pub fn connect(app: &mut Application<Action>) -> Option<AudioPlayback> {
    let (fx, output) = feedback::open(BANK)?;
    let mut previous = None;
    app.add_frame_system(move |g: Res<Campaign>| {
        let now = (g.orders, g.eliminated, g.percent, g.phase, g.area[PLAYER]);
        let Some((orders, eliminated, percent, phase, area)) = previous.replace(now) else {
            return;
        };
        if g.phase == Phase::Ready && phase != Phase::Ready {
            return;
        }
        if phase != g.phase && g.phase == Phase::Victory {
            fx.play(2);
        } else if phase != g.phase && g.phase == Phase::Defeat {
            fx.play(3);
        } else if g.eliminated > eliminated {
            fx.play(if g.area[PLAYER] >= area { 2 } else { 3 });
        } else if orders < g.orders {
            fx.play(1);
        } else if phase != g.phase {
            fx.play(4);
        } else if percent / 10 != g.percent / 10 {
            fx.play(0);
        }
    });
    Some(output)
}
