//! Filters: they let some tones through and take away others.

use std::f64::consts::PI;

use super::param::Param;
use super::{Block, Moment, Samples, BLOCK};

/// How often a filter whose settings move is set anew, in samples.
const PIECE: usize = 16;
/// It is set anew at once when they jump by more than this share.
const JUMP: f32 = 0.01;
/// Quieter than this, nothing is left of a sound.
const NOTHING: f64 = 1e-8;

/// What a filter does to each sample: the shares of the last ones that came
/// in, and of the last ones that went out.
#[derive(Clone, Copy, PartialEq)]
struct Shares {
    came: [f64; 3],
    went: [f64; 2],
}

impl Shares {
    const ALL: Self = Self::flat(1.0);

    const fn flat(gain: f64) -> Self {
        Self {
            came: [gain, 0.0, 0.0],
            went: [0.0; 2],
        }
    }

    /// The formulas of the standard for Web Audio. `at` is the frequency from 0
    /// to 1, where 1 is the highest one there is.
    fn of(kind: u32, at: f64, q: f64, gain: f64) -> Self {
        let at = at.clamp(0.0, 1.0);
        let loud = 10f64.powf(gain / 40.0);
        let (is_low, is_high) = (at <= 0.0, at >= 1.0);
        // Where the formulas have no answer.
        match kind {
            0 if is_high => return Self::ALL,
            0 if is_low => return Self::flat(0.0),
            1 if is_high => return Self::flat(0.0),
            1 if is_low => return Self::ALL,
            2 if is_low || is_high => return Self::flat(0.0),
            2 if q <= 0.0 => return Self::ALL,
            3 if is_high => return Self::flat(loud * loud),
            3 if is_low => return Self::ALL,
            4 if is_high => return Self::ALL,
            4 if is_low => return Self::flat(loud * loud),
            5..=7 if is_low || is_high => return Self::ALL,
            5 if q <= 0.0 => return Self::flat(loud * loud),
            6 if q <= 0.0 => return Self::flat(0.0),
            7 if q <= 0.0 => return Self::flat(-1.0),
            _ => {}
        }
        let (sin, cos) = (PI * at).sin_cos();
        let wide = match kind {
            // The Q of these two is in decibels.
            0 | 1 => sin / (2.0 * 10f64.powf(q / 20.0)),
            3 | 4 => sin / 2.0 * 2f64.sqrt(),
            _ => sin / (2.0 * q),
        };
        let root = 2.0 * loud.sqrt() * wide;
        let (up, down) = (loud + 1.0, loud - 1.0);
        let (came, went) = match kind {
            0 => (
                [(1.0 - cos) / 2.0, 1.0 - cos, (1.0 - cos) / 2.0],
                [1.0 + wide, -2.0 * cos, 1.0 - wide],
            ),
            1 => (
                [(1.0 + cos) / 2.0, -1.0 - cos, (1.0 + cos) / 2.0],
                [1.0 + wide, -2.0 * cos, 1.0 - wide],
            ),
            2 => ([wide, 0.0, -wide], [1.0 + wide, -2.0 * cos, 1.0 - wide]),
            3 => (
                [
                    loud * (up - down * cos + root),
                    2.0 * loud * (down - up * cos),
                    loud * (up - down * cos - root),
                ],
                [
                    up + down * cos + root,
                    -2.0 * (down + up * cos),
                    up + down * cos - root,
                ],
            ),
            4 => (
                [
                    loud * (up + down * cos + root),
                    -2.0 * loud * (down + up * cos),
                    loud * (up + down * cos - root),
                ],
                [
                    up - down * cos + root,
                    2.0 * (down - up * cos),
                    up - down * cos - root,
                ],
            ),
            5 => (
                [1.0 + wide * loud, -2.0 * cos, 1.0 - wide * loud],
                [1.0 + wide / loud, -2.0 * cos, 1.0 - wide / loud],
            ),
            6 => ([1.0, -2.0 * cos, 1.0], [1.0 + wide, -2.0 * cos, 1.0 - wide]),
            _ => (
                [1.0 - wide, -2.0 * cos, 1.0 + wide],
                [1.0 + wide, -2.0 * cos, 1.0 - wide],
            ),
        };
        Self {
            came: came.map(|share| share / went[0]),
            went: [went[1] / went[0], went[2] / went[0]],
        }
    }
}

/// The last samples of a channel.
#[derive(Clone, Copy, Default)]
struct Past {
    came: [f64; 2],
    went: [f64; 2],
}

/// By their numbers in `three/sounds.js`: low pass, high pass, band pass, low
/// shelf, high shelf, peaking, notch, all pass.
pub(super) struct Filter {
    pub kind: u32,
    shares: Shares,
    known: [f32; 4],
    past: [Past; 2],
}

impl Filter {
    pub fn new() -> Self {
        Self {
            kind: 0,
            shares: Shares::ALL,
            known: [f32::NAN; 4],
            past: Default::default(),
        }
    }

    /// `params` are the frequency, the detuning, Q and the gain.
    pub fn process(
        &mut self,
        moment: &Moment,
        params: &mut [Param],
        input: &Block,
        out: &mut Block,
    ) {
        let is_ringing = || {
            let ends = self.past.iter().flat_map(|past| past.went);
            ends.fold(0.0f64, |most, value| most.max(value.abs())) > NOTHING
        };
        if input.channels == 0 && !is_ringing() {
            self.past = Default::default();
            return;
        }
        let mut lists = [[0.0; BLOCK]; 4];
        let mut moves = false;
        for (list, param) in lists.iter_mut().zip(params) {
            match param.fill(moment.time, moment.rate, list) {
                Some(value) => list.fill(value),
                None => moves = true,
            }
        }
        // What rings on does so on both sides.
        let channels = input.channels.max(1 + usize::from(self.rings_right()));
        let samples = out.start(channels);
        let mut next = 0;
        while next < BLOCK {
            let from = next;
            next = match moves {
                true => until_jump(&lists, from),
                false => BLOCK,
            };
            let values = lists.each_ref().map(|list| list[from]);
            if values != self.known {
                self.known = values;
                let [frequency, detune, q, gain] = values.map(f64::from);
                let frequency = frequency * (detune / 1200.0).exp2();
                self.shares = Shares::of(self.kind, frequency * 2.0 / moment.rate, q, gain);
            }
            let Shares { came, went } = self.shares;
            for (channel, (past, out)) in self.past.iter_mut().zip(samples.iter_mut()).enumerate() {
                let input = input.side(channel);
                let mut last = *past;
                for (out, &value) in out[from..next].iter_mut().zip(&input[from..next]) {
                    let value = value as f64;
                    let result = came[0] * value + came[1] * last.came[0] + came[2] * last.came[1]
                        - went[0] * last.went[0]
                        - went[1] * last.went[1];
                    last.came = [value, last.came[0]];
                    last.went = [result, last.went[0]];
                    *out = result as f32;
                }
                // One bad number would keep it silent for good.
                if !last.went[0].is_finite() {
                    last = Past::default();
                    out.fill(0.0);
                }
                *past = last;
            }
        }
        if channels == 1 {
            self.past[1] = self.past[0];
        }
    }

    /// Whether the two sides still differ.
    fn rings_right(&self) -> bool {
        let [left, right] = self.past;
        (left.went[0] - right.went[0]).abs() > NOTHING
    }

    /// Called when the page chooses another kind.
    pub fn choose(&mut self, kind: u32) {
        self.kind = kind;
        self.known = [f32::NAN; 4];
    }
}

/// Where the piece from here on ends.
fn until_jump(lists: &[[f32; BLOCK]; 4], from: usize) -> usize {
    let end = (from + PIECE).min(BLOCK);
    let jumps = |at: &usize| {
        let mut pairs = lists.iter().map(|list| (list[at - 1], list[*at]));
        pairs.any(|(before, now)| (now - before).abs() > JUMP * before.abs())
    };
    (from + 1..end).find(jumps).unwrap_or(end)
}

/// A filter whose shares the page gives itself.
pub(super) struct Shared {
    came: Vec<f64>,
    went: Vec<f64>,
    past: [Vec<(f64, f64)>; 2],
}

impl Shared {
    pub fn new(shares: &Samples) -> Self {
        let first = shares.channels.get(1).map_or(1.0, |went| went[0]) as f64;
        let list = |index: usize| -> Vec<f64> {
            let list = shares.channels.get(index);
            list.map(|list| list.iter().map(|&share| share as f64 / first).collect())
                .unwrap_or_default()
        };
        let (came, went) = (list(0), list(1));
        let most = came.len().max(went.len());
        Self {
            came,
            went,
            past: [vec![(0.0, 0.0); most], vec![(0.0, 0.0); most]],
        }
    }

    pub fn process(&mut self, input: &Block, out: &mut Block) {
        let is_ringing = self
            .past
            .iter()
            .flatten()
            .any(|(_, went)| went.abs() > NOTHING);
        if input.channels == 0 && !is_ringing {
            return;
        }
        let samples = out.start(2);
        for (channel, (past, out)) in self.past.iter_mut().zip(samples).enumerate() {
            for (out, &value) in out.iter_mut().zip(input.side(channel)) {
                past.rotate_right(1);
                past[0].0 = value as f64;
                let came: f64 = self.came.iter().zip(&*past).map(|(s, p)| s * p.0).sum();
                let went: f64 = (1..self.went.len()).map(|k| self.went[k] * past[k].1).sum();
                let result = came - went;
                past[0].1 = if result.is_finite() { result } else { 0.0 };
                *out = past[0].1 as f32;
            }
        }
    }
}
