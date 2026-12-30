//! Short, synthesized sound effects for the desktop examples.
//! Each game supplies a sound bank and observes its own published game state.
//! Rendering the waveforms once keeps allocation and synthesis off the audio thread.
use sim_logic::audio::{AudioOutput, AudioOutputConfig, AudioPlayback};
use std::f32::consts::TAU;
use std::sync::{
    Arc,
    atomic::{AtomicU32, Ordering},
};

pub struct Cue {
    seconds: f32,
    waveform: fn(f32, f32, f32) -> f32,
}

/// Waveform arguments are seconds since the trigger, white noise and low-passed noise.
pub const fn cue(seconds: f32, waveform: fn(f32, f32, f32) -> f32) -> Cue {
    Cue { seconds, waveform }
}

/// A chirp with a linear pitch ramp. Use exponential decay for a hard attack.
pub fn sweep(t: f32, start_hz: f32, hz_per_second: f32) -> f32 {
    (TAU * t * (start_hz + hz_per_second * t * 0.5)).sin()
}

impl Cue {
    fn render(&self, rate: u32) -> Vec<f32> {
        let mut seed = 0x4a51_5e21_u32;
        let mut low = 0.0;
        let speed = (2900.0 / rate as f32).min(1.0);
        let count = (self.seconds * rate as f32).round() as usize;
        (0..count)
            .map(|i| {
                seed ^= seed << 13;
                seed ^= seed >> 17;
                seed ^= seed << 5;
                let noise = seed as f32 * (2.0 / u32::MAX as f32) - 1.0;
                low += speed * (noise - low);
                let t = i as f32 / rate as f32;
                let fade =
                    (t * 2000.0).min(1.0) * ((count - 1 - i) as f32 * 60.0 / rate as f32).min(1.0);
                (self.waveform)(t, noise, low) * fade
            })
            .collect()
    }
}

#[derive(Clone)]
pub struct Triggers(Arc<AtomicU32>);

impl Triggers {
    // Repeated events in one audio block share one attack instead of queuing up.
    pub fn play(&self, index: usize) {
        self.0.fetch_or(1 << index, Ordering::Relaxed);
    }
}

struct Mixer<const N: usize> {
    events: Triggers,
    bank: [Vec<f32>; N],
    positions: [usize; N],
    sample: u32,
}

impl<const N: usize> Mixer<N> {
    fn new(rate: u32, cues: [Cue; N]) -> Self {
        assert!(N <= u32::BITS as usize);
        let bank = cues.map(|cue| cue.render(rate));
        let positions = std::array::from_fn(|i| bank[i].len());
        Self {
            events: Triggers(Arc::default()),
            bank,
            positions,
            sample: 0,
        }
    }
}

impl<const N: usize> Iterator for Mixer<N> {
    type Item = f32;
    fn next(&mut self) -> Option<f32> {
        if self.sample.is_multiple_of(32) {
            let active = self.events.0.swap(0, Ordering::Relaxed);
            for (i, cursor) in self.positions.iter_mut().enumerate() {
                if active & (1 << i) != 0 {
                    *cursor = 0;
                }
            }
        }
        self.sample = self.sample.wrapping_add(1);
        let mut sum = 0.0;
        for (wave, cursor) in self.bank.iter().zip(&mut self.positions) {
            if let Some(value) = wave.get(*cursor) {
                sum += value;
                *cursor += 1;
            }
        }
        // Soft saturation keeps simultaneous impacts below full scale.
        Some(sum / (1.0 + sum.abs()))
    }
}

pub fn open<const N: usize>(cues: [Cue; N]) -> Option<(Triggers, AudioPlayback)> {
    if std::env::args_os().any(|arg| arg == "--silent") {
        return None;
    }
    let output = AudioOutput::open(AudioOutputConfig::default().with_device_buffer_fallback(true))
        .map_err(|err| eprintln!("Sound output unavailable. Continuing silently. {err}"))
        .ok()?;
    let mixer = Mixer::new(output.info().sample_rate().get(), cues);
    Some((mixer.events.clone(), output.play_mono(mixer)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_effect_is_finite_audible_and_returns_to_silence_without_a_device() {
        for rate in [44100, 48000] {
            let mut mixer = Mixer::new(rate, crate::sounds::BANK);
            assert_eq!(mixer.next(), Some(0.));
            for i in 0..mixer.bank.len() {
                mixer.events.play(i);
                let count = mixer.bank[i].len() + 32;
                let mut peak = 0.0_f32;
                for x in mixer.by_ref().take(count) {
                    assert!(x.is_finite() && x.abs() < 1.);
                    peak = peak.max(x.abs());
                }
                assert!(peak > 0.035, "quiet cue {i}");
                assert_eq!(mixer.next(), Some(0.0));
            }
        }
    }
}
