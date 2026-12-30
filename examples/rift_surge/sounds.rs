//! Read the result of combat once per frame, including the ticks between redraws.
use crate::{
    app::Control,
    combat::{Match, Phase},
    feedback::{self, Cue, cue, sweep},
};
use sim_logic::{audio::AudioPlayback, prelude::*};

pub const BANK: [Cue; 9] = [
    // The cannon combines a pressure pulse, a short crack and a metallic tail.
    cue(0.25, |t, h, l| {
        0.61 * sweep(t, 174., -910.) * (-26. * t).exp()
            + 0.68 * h * (-78. * t).exp()
            + 0.68 * l * (-14. * t).exp()
            + 0.095 * sweep(t, 1650., -5600.) * (-33. * t).exp()
    }),
    cue(0.32, |t, h, l| {
        (0.16 * h + 1.25 * l) * (t * 23.).min(1.) * (-10. * t).exp()
    }),
    cue(0.4, |t, h, l| {
        (l + 0.26 * h) * (-15. * t).exp() + 0.31 * sweep(t, 83., -120.) * (-9. * t).exp()
    }),
    cue(0.45, |t, h, l| {
        0.19 * sweep(t, 128., -160.) * (-7. * t).exp() + (0.45 * h + l) * (-13. * t).exp()
    }),
    cue(0.45, |t, _, l| {
        (0.22 * sweep(t, 235., 2300.) + 0.44 * l) * (-7. * t).exp()
    }),
    cue(0.27, |t, h, l| {
        (0.4 * h + 0.5 * l) * (-65. * (t - 0.105).abs()).exp() + 0.32 * h * (-38. * t).exp()
    }),
    cue(0.16, |t, h, _| {
        (0.1 * sweep(t, 2130., -2400.) + 0.2 * h) * (-32. * t).exp()
    }),
    cue(0.42, |t, h, l| {
        (1.25 * l + 0.44 * h + 0.37 * sweep(t, 134., 675.)) * (-9. * t).exp()
    }),
    cue(0.82, |t, h, l| {
        0.66 * h * (-28. * t).exp()
            + 1.42 * l * (-5.1 * t).exp()
            + 0.52 * sweep(t, 93., -135.) * (-7.4 * t).exp()
    }),
];

pub fn connect(app: &mut Application<Control>) -> Option<AudioPlayback> {
    let (fx, output) = feedback::open(BANK)?;
    #[derive(Clone, Copy)]
    struct Snapshot {
        magazine: u8,
        jump: f32,
        hurt: f32,
        score: u32,
        charge: f32,
        reload: f32,
        hit: f32,
        rocket: f32,
        blast: f32,
    }
    let mut previous = None;
    app.add_frame_system(move |g: Res<Match>| {
        let current = Snapshot {
            magazine: g.magazine,
            jump: g.jump,
            hurt: g.hurt,
            score: g.score,
            charge: g.charge,
            reload: g.reload,
            hit: g.hit,
            rocket: g.rocket_cooldown,
            blast: g.blast,
        };
        let Some(last) = previous.replace(current) else {
            return;
        };
        if g.paused || g.phase == Phase::Ready {
            return;
        }
        if g.magazine < last.magazine {
            fx.play(0);
        }
        if g.jump > last.jump {
            fx.play(1);
        }
        if g.hurt > last.hurt {
            fx.play(2);
        }
        if g.score > last.score {
            fx.play(3);
        }
        if g.charge > last.charge {
            fx.play(4);
        }
        if g.reload > last.reload {
            fx.play(5);
        }
        if g.hit > last.hit {
            fx.play(6);
        }
        if g.rocket_cooldown > last.rocket {
            fx.play(7);
        }
        if g.blast > last.blast {
            fx.play(8);
        }
    });
    Some(output)
}
