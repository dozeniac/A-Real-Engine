//! Makes loud moments quieter, so that everything together can be louder. The
//! same method as in browsers, so that games sound the same.

use std::f32::consts::FRAC_PI_2;

use super::param::Param;
use super::{Block, Moment, BLOCK};

/// It hears a sound this many seconds before it lets it through.
const AHEAD: f64 = 0.006;
/// How often it decides anew, in samples.
const PIECE: usize = 32;
/// How long each part of the way back takes, as a share of the release time.
const ZONES: [f32; 4] = [0.09, 0.16, 0.42, 0.98];
/// Decibels per part.
const STEP: f32 = 5.0;
const QUICK_RELEASE: f32 = 0.0025;

fn amplitude(decibels: f32) -> f32 {
    10f32.powf(decibels / 20.0)
}

fn decibels(amplitude: f32) -> f32 {
    match amplitude > 0.0 {
        true => 20.0 * amplitude.log10(),
        false => -1000.0,
    }
}

/// How loud something is afterwards.
#[derive(Clone, Copy, Default)]
struct Curve {
    /// Threshold, knee and ratio.
    from: [f32; 3],
    threshold: f32,
    bend: f32,
    knee_end: f32,
    knee_end_decibels: f32,
    after_knee: f32,
    makeup: f32,
}

impl Curve {
    fn new(from: [f32; 3]) -> Self {
        let [threshold, knee, ratio] = from;
        let mut curve = Self {
            from,
            threshold: amplitude(threshold),
            knee_end: amplitude(threshold + knee),
            knee_end_decibels: threshold + knee,
            ..Self::default()
        };
        curve.bend = curve.bend_for(1.0 / ratio);
        curve.after_knee = decibels(curve.knee(curve.knee_end));
        curve.makeup = (1.0 / curve.after(1.0)).powf(0.6);
        curve
    }

    fn knee(&self, loud: f32) -> f32 {
        if loud < self.threshold {
            return loud;
        }
        self.threshold + (1.0 - (-self.bend * (loud - self.threshold)).exp()) / self.bend
    }

    fn after(&self, loud: f32) -> f32 {
        if loud < self.knee_end {
            return self.knee(loud);
        }
        amplitude(self.after_knee + (decibels(loud) - self.knee_end_decibels) / self.from[2])
    }

    /// The bend with which the knee ends as steep as what follows.
    fn bend_for(mut self, slope: f32) -> f32 {
        let (mut least, mut most) = (0.1f32, 10000.0f32);
        self.bend = 5.0;
        for _ in 0..15 {
            let (a, b) = (self.knee_end, self.knee_end * 1.001);
            let is_past = a >= self.threshold;
            let here = match is_past {
                true => {
                    (decibels(self.knee(b)) - decibels(self.knee(a))) / (decibels(b) - decibels(a))
                }
                false => 1.0,
            };
            match here < slope {
                true => most = self.bend,
                false => least = self.bend,
            }
            self.bend = (least * most).sqrt();
        }
        self.bend
    }
}

pub(super) struct Compressor {
    curve: Curve,
    /// What it heard and has not let through yet.
    waiting: [Vec<f32>; 2],
    at: usize,
    heard: f32,
    gain: f32,
    most_attack: f32,
    /// Samples since something came in.
    silent: usize,
    /// How much quieter it makes everything now, in decibels.
    pub reduction: f32,
}

impl Compressor {
    pub fn new(rate: f64) -> Self {
        let ahead = (AHEAD * rate) as usize;
        Self {
            curve: Curve::default(),
            waiting: [vec![0.0; ahead], vec![0.0; ahead]],
            at: 0,
            // As in browsers, it is quiet at first and opens up in a moment.
            heard: 0.0,
            gain: 1.0,
            most_attack: -1.0,
            silent: 0,
            reduction: 0.0,
        }
    }

    /// `params` are the threshold, the knee, the ratio, the attack and the
    /// release.
    pub fn process(
        &mut self,
        moment: &Moment,
        params: &mut [Param],
        input: &Block,
        out: &mut Block,
    ) {
        self.silent = match input.channels {
            0 => self.silent.saturating_add(BLOCK),
            _ => 0,
        };
        if self.silent > moment.rate as usize {
            self.reduction = 0.0;
            return;
        }
        let rate = moment.rate as f32;
        let mut value = |index: usize| params[index].now(moment.time);
        let from = [value(0), value(1), value(2)];
        let (attack, release) = (value(3).max(0.001) * rate, value(4) * rate);
        if self.curve.from != from {
            self.curve = Curve::new(from);
        }
        let quick = QUICK_RELEASE * rate;
        let samples = out.start(2);
        for from in (0..BLOCK).step_by(PIECE) {
            if !self.heard.is_finite() {
                self.heard = 1.0;
            }
            if !self.gain.is_finite() {
                self.gain = 1.0;
            }
            let wanted = self.heard.min(1.0).asin() / FRAC_PI_2;
            let is_releasing = wanted > self.gain;
            let apart = decibels(self.gain / wanted.max(f32::MIN_POSITIVE));
            let speed = if is_releasing {
                self.most_attack = -1.0;
                let x = 0.25 * (apart.clamp(-12.0, 0.0) + 12.0);
                amplitude(STEP / release_samples(release, x))
            } else {
                let apart = if wanted <= 0.0 { 1.0 } else { apart };
                if self.most_attack == -1.0 || self.most_attack < apart {
                    self.most_attack = apart;
                }
                1.0 - (0.25 / self.most_attack.max(0.5)).powf(1.0 / attack)
            };
            // Both channels are read at the same place.
            #[allow(clippy::needless_range_loop)]
            for k in from..from + PIECE {
                let mut loud = 0.0f32;
                let mut waited = [0.0; 2];
                for (channel, waiting) in self.waiting.iter_mut().enumerate() {
                    let value = input.side(channel)[k];
                    waited[channel] = std::mem::replace(&mut waiting[self.at], value);
                    loud = loud.max(value.abs());
                }
                self.at = (self.at + 1) % self.waiting[0].len();

                let less = match loud <= 0.0001 {
                    true => 1.0,
                    false => self.curve.after(loud) / loud,
                };
                let share = match less > self.heard {
                    true => amplitude((-decibels(less)).max(2.0) / quick) - 1.0,
                    false => 1.0,
                };
                self.heard = (self.heard + (less - self.heard) * share).min(1.0);
                self.gain = match speed < 1.0 {
                    true => self.gain + (wanted - self.gain) * speed,
                    false => (self.gain * speed).min(1.0),
                };
                let smooth = (FRAC_PI_2 * self.gain).sin();
                self.reduction = decibels(smooth);
                let gain = self.curve.makeup * smooth;
                samples[0][k] = waited[0] * gain;
                samples[1][k] = waited[1] * gain;
            }
        }
    }
}

/// How long it takes to get [`STEP`] decibels louder, which is longer the
/// closer it is. `x` goes from 0 to 3.
fn release_samples(release: f32, x: f32) -> f32 {
    let [a, b, c, d] = ZONES.map(|zone| zone * release);
    let shares = [
        a,
        -1.578_832 * a + 2.330_583_7 * b - 0.914_119_4 * c + 0.162_367_75 * d,
        0.533_414_3 * a - 1.272_736_8 * b + 0.925_885_6 * c - 0.186_563_1 * d,
        0.087_834_63 * a - 0.169_416_3 * b + 0.085_880_58 * c - 0.004_298_914 * d,
        -0.042_416_88 * a + 0.111_569_38 * b - 0.097_646_76 * c + 0.028_494_263 * d,
    ];
    shares.iter().rev().fold(0.0, |sum, share| sum * x + share)
}
