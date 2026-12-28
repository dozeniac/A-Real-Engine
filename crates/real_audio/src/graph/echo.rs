//! Makes a sound ring like in a room, from how the room answers to a clap. The
//! answer is cut into blocks, and each is applied to the tones of the sound.

use super::fft::Fft;
use super::{Block, Samples, BLOCK};

const SIZE: usize = BLOCK * 2;
/// The tones of a block. The rest mirrors them.
const TONES: usize = BLOCK + 1;

#[derive(Clone)]
struct Tones {
    re: [f32; TONES],
    im: [f32; TONES],
}

impl Tones {
    const NONE: Self = Self {
        re: [0.0; TONES],
        im: [0.0; TONES],
    };

    fn of(fft: &Fft, samples: &[f32]) -> Self {
        let (mut re, mut im) = ([0.0; SIZE], [0.0; SIZE]);
        re[..samples.len()].copy_from_slice(samples);
        fft.run(&mut re, &mut im);
        let mut tones = Self::NONE;
        tones.re.copy_from_slice(&re[..TONES]);
        tones.im.copy_from_slice(&im[..TONES]);
        tones
    }
}

/// One side of the sound that comes in.
struct Side {
    /// The last two blocks.
    recent: [f32; SIZE],
    /// The tones of all blocks that still ring. `at` is the newest.
    past: Vec<Tones>,
}

pub(super) struct Echo {
    fft: Fft,
    /// The answer of the room for each side, in blocks.
    answers: Vec<Vec<Tones>>,
    sides: [Side; 2],
    at: usize,
    /// Blocks since something came in.
    silent: usize,
    /// The other side is as old as the first one.
    is_stereo: bool,
}

impl Echo {
    /// `even` makes all rooms about as loud.
    pub fn new(answer: &Samples, even: bool, rate: f64) -> Self {
        let fft = Fft::new(SIZE);
        let scale = match even {
            true => evened(answer, rate),
            false => 1.0,
        };
        let answers: Vec<Vec<Tones>> = answer
            .channels
            .iter()
            .take(2)
            .map(|channel| {
                let blocks = channel.chunks(BLOCK).map(|block| {
                    let block: Vec<f32> = block.iter().map(|value| value * scale).collect();
                    Tones::of(&fft, &block)
                });
                blocks.collect()
            })
            .collect();
        let blocks = answers[0].len();
        let side = || Side {
            recent: [0.0; SIZE],
            past: vec![Tones::NONE; blocks],
        };
        Self {
            fft,
            answers,
            sides: [side(), side()],
            at: 0,
            silent: usize::MAX,
            is_stereo: false,
        }
    }

    pub fn process(&mut self, input: &Block, out: &mut Block) {
        let blocks = self.answers[0].len();
        self.silent = match input.channels {
            0 => self.silent.saturating_add(1),
            _ => 0,
        };
        if self.silent > blocks {
            self.is_stereo = false;
            return;
        }
        self.at = (self.at + blocks - 1) % blocks;
        if input.channels == 2 && !self.is_stereo {
            self.is_stereo = true;
            let [left, right] = &mut self.sides;
            right.recent = left.recent;
            right.past.clone_from_slice(&left.past);
        }
        let heard = if self.is_stereo { 2 } else { 1 };
        for (channel, side) in self.sides[..heard].iter_mut().enumerate() {
            side.recent.copy_within(BLOCK.., 0);
            side.recent[BLOCK..].copy_from_slice(input.side(channel));
            side.past[self.at] = Tones::of(&self.fft, &side.recent);
        }
        let channels = heard.max(self.answers.len());
        for (channel, out) in out.start(channels).iter_mut().enumerate() {
            let past = &self.sides[channel.min(heard - 1)].past;
            let answer = &self.answers[channel.min(self.answers.len() - 1)];
            let mut sum = Tones::NONE;
            let newest_first = past[self.at..].iter().chain(&past[..self.at]);
            for (sound, room) in newest_first.zip(answer) {
                for k in 0..TONES {
                    sum.re[k] += sound.re[k] * room.re[k] - sound.im[k] * room.im[k];
                    sum.im[k] += sound.re[k] * room.im[k] + sound.im[k] * room.re[k];
                }
            }
            let (mut re, mut im) = ([0.0; SIZE], [0.0; SIZE]);
            re[..TONES].copy_from_slice(&sum.re);
            im[..TONES].copy_from_slice(&sum.im);
            for k in 1..BLOCK {
                re[SIZE - k] = sum.re[k];
                im[SIZE - k] = -sum.im[k];
            }
            self.fft.run(&mut im, &mut re);
            for (out, value) in out.iter_mut().zip(&re[BLOCK..]) {
                *out = value / SIZE as f32;
            }
        }
    }
}

/// The same measure as in browsers.
fn evened(answer: &Samples, rate: f64) -> f32 {
    const LOUDNESS: f32 = 0.00125;
    const RATE: f64 = 44100.0;
    let channels = &answer.channels;
    let all: f32 = channels.iter().flatten().map(|value| value * value).sum();
    let power = (all / (channels.len() * channels[0].len()) as f32).sqrt();
    let power = if power.is_finite() {
        power.max(0.000125)
    } else {
        1.0
    };
    LOUDNESS / power * (RATE / rate) as f32
}
