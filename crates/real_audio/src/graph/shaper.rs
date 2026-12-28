//! Bends the wave of a sound, such as to round off what is too loud.

use std::sync::Arc;

use super::{Block, Samples, BLOCK};

/// Samples of the filter between the usual and the doubled rate. Every second
/// one is 0, except the middle.
const TAPS: usize = 47;
const MOST: usize = BLOCK * 4;

/// Doubles the samples of a sound, or halves them again, without tones that
/// were not there.
struct Doubling {
    taps: [f32; TAPS],
    /// The last samples of before.
    past: [f32; TAPS - 1],
}

impl Doubling {
    fn new() -> Self {
        let middle = (TAPS / 2) as f32;
        let mut taps = [0.0; TAPS];
        for (k, tap) in taps.iter_mut().enumerate() {
            let x = k as f32 - middle;
            let turn = std::f32::consts::PI * x;
            let wave = if x == 0.0 {
                0.5
            } else {
                (turn / 2.0).sin() / turn
            };
            let window = 0.42
                + 0.5 * (turn / (middle + 1.0)).cos()
                + 0.08 * (2.0 * turn / (middle + 1.0)).cos();
            *tap = wave * window;
        }
        let sum: f32 = taps.iter().sum();
        taps.iter_mut().for_each(|tap| *tap /= sum);
        Self {
            taps,
            past: [0.0; TAPS - 1],
        }
    }

    /// Filters `samples` in place.
    fn filter(&mut self, samples: &mut [f32]) {
        let mut all = [0.0; MOST + TAPS - 1];
        let all = &mut all[..samples.len() + TAPS - 1];
        all[..TAPS - 1].copy_from_slice(&self.past);
        all[TAPS - 1..].copy_from_slice(samples);
        for (out, window) in samples.iter_mut().zip(all.windows(TAPS)) {
            *out = window.iter().zip(&self.taps).map(|(a, b)| a * b).sum();
        }
        self.past.copy_from_slice(&all[samples.len()..]);
    }

    fn up(&mut self, samples: &mut [f32; MOST], count: usize) {
        for k in (0..count).rev() {
            samples[2 * k + 1] = 0.0;
            samples[2 * k] = samples[k] * 2.0;
        }
        self.filter(&mut samples[..count * 2]);
    }

    fn down(&mut self, samples: &mut [f32; MOST], count: usize) {
        self.filter(&mut samples[..count]);
        for k in 0..count / 2 {
            samples[k] = samples[2 * k];
        }
    }
}

#[derive(Default)]
pub(super) struct Shaper {
    pub curve: Option<Arc<Samples>>,
    /// For each side, the filters of each doubling: up and down.
    sides: [Vec<(Doubling, Doubling)>; 2],
    silent: usize,
}

impl Shaper {
    /// 1, 2 or 4 times as many samples while bending.
    pub fn oversample(&mut self, times: u32) {
        let doublings = times.clamp(1, 4).trailing_zeros();
        for side in &mut self.sides {
            *side = (0..doublings)
                .map(|_| (Doubling::new(), Doubling::new()))
                .collect();
        }
    }

    pub fn process(&mut self, input: &Block, out: &mut Block) {
        self.silent = match input.channels {
            0 => self.silent + 1,
            _ => 0,
        };
        // What the filters still hold is shorter than a block.
        if self.silent > 1 {
            self.silent = 2;
            return;
        }
        let Some(curve) = &self.curve else {
            out.clone_from(input);
            return;
        };
        let curve = &curve.channels[0];
        // Both sides stay the same as long as only one comes in.
        let channels = match self.sides[0].is_empty() {
            true => input.channels.max(1),
            false => 2,
        };
        for (channel, out) in out.start(channels).iter_mut().enumerate() {
            let mut samples = [0.0; MOST];
            samples[..BLOCK].copy_from_slice(input.side(channel));
            let doublings = &mut self.sides[channel];
            let mut count = BLOCK;
            for (up, _) in doublings.iter_mut() {
                up.up(&mut samples, count);
                count *= 2;
            }
            for sample in &mut samples[..count] {
                *sample = bent(curve, *sample);
            }
            for (_, down) in doublings.iter_mut().rev() {
                down.down(&mut samples, count);
                count /= 2;
            }
            out.copy_from_slice(&samples[..BLOCK]);
        }
    }
}

fn bent(curve: &[f32], value: f32) -> f32 {
    let last = curve.len() - 1;
    let place = ((value + 1.0) / 2.0 * last as f32).clamp(0.0, last as f32);
    let index = place as usize;
    let next = curve[(index + 1).min(last)];
    curve[index] + (next - curve[index]) * (place - index as f32)
}
