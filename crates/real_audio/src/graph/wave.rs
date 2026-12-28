//! Oscillators: a steady tone. The shapes come from tables that leave out what
//! is too high to be heard. Otherwise high tones would sound rough.

use std::f32::consts::{PI, TAU};
use std::sync::{Arc, OnceLock};

use super::fft::Fft;
use super::param::Param;
use super::source::Span;
use super::{Block, Moment, BLOCK};

const TABLE: usize = 4096;
/// The overtones of the fullest table. Enough for 24 Hz.
const MOST_TONES: usize = 1024;
const TABLES_PER_OCTAVE: f32 = 3.0;
const TABLES: usize = 31;

pub(crate) struct Wave {
    /// Each with fewer overtones than the one before.
    tables: Vec<Vec<f32>>,
}

fn tones_of(table: usize) -> usize {
    ((MOST_TONES as f32 * 2f32.powf(-(table as f32) / TABLES_PER_OCTAVE)) as usize).max(1)
}

impl Wave {
    /// From how loud each overtone is. The first one is the tone itself, after
    /// one that is ignored. The loudest place becomes 1 if it is `even`.
    pub fn new(cosines: &[f32], sines: &[f32], even: bool) -> Self {
        let fft = Fft::new(TABLE);
        let mut scale = 1.0;
        let tables = (0..TABLES).map(|table| {
            let (mut re, mut im) = (vec![0.0; TABLE], vec![0.0; TABLE]);
            for tone in 1..=tones_of(table) {
                re[tone] = cosines.get(tone).copied().unwrap_or(0.0);
                im[tone] = -sines.get(tone).copied().unwrap_or(0.0);
            }
            // Only the real half of the result is used.
            fft.run(&mut im, &mut re);
            if table == 0 && even {
                let most = re.iter().fold(0.0f32, |most, value| most.max(value.abs()));
                scale = 1.0 / most.max(f32::MIN_POSITIVE);
            }
            re.iter_mut().for_each(|value| *value *= scale);
            // For what lies between the last and the first.
            re.push(re[0]);
            re
        });
        Self {
            tables: tables.collect(),
        }
    }

    fn usual(loud: fn(f32) -> f32) -> Arc<Self> {
        let sines: Vec<f32> = (0..=MOST_TONES)
            .map(|tone| if tone == 0 { 0.0 } else { loud(tone as f32) })
            .collect();
        Arc::new(Self::new(&[], &sines, true))
    }

    /// The table for tones up to this many turns per sample.
    fn table(&self, step: f32) -> &[f32] {
        let tones = 0.5 / step.max(1e-6);
        let table = (MOST_TONES as f32 / tones).log2() * TABLES_PER_OCTAVE;
        &self.tables[(table.max(0.0).ceil() as usize).min(TABLES - 1)]
    }
}

#[derive(Clone)]
pub(super) enum Shape {
    Sine,
    Table(Arc<Wave>),
}

impl Shape {
    /// By the numbers in `three/sounds.js`.
    pub fn of(number: u32) -> Self {
        static USUAL: [OnceLock<Arc<Wave>>; 3] = [const { OnceLock::new() }; 3];
        let loud: fn(f32) -> f32 = match number {
            // Square, sawtooth and triangle.
            1 => |tone| (1.0 - (tone * PI).cos()) * 2.0 / (PI * tone),
            2 => |tone| -(tone * PI).cos() * 2.0 / (PI * tone),
            3 => |tone| (tone * PI / 2.0).sin() * 8.0 / (PI * tone).powi(2),
            _ => return Self::Sine,
        };
        let wave = USUAL[number as usize - 1].get_or_init(|| Wave::usual(loud));
        Self::Table(wave.clone())
    }
}

pub(super) struct Oscillator {
    pub shape: Shape,
    pub span: Span,
    /// Where in a turn it is, from 0 to 1.
    place: f32,
}

impl Oscillator {
    pub fn new() -> Self {
        Self {
            shape: Shape::Sine,
            span: Span::default(),
            place: 0.0,
        }
    }

    /// `params` are the frequency and the detuning in hundredths of a halftone.
    pub fn process(&mut self, moment: &Moment, params: &mut [Param], out: &mut Block) {
        let Some(part) = self.span.part(moment) else {
            return;
        };
        let (mut steps, mut detunes) = ([0.0; BLOCK], [0.0; BLOCK]);
        if let Some(value) = params[0].fill(moment.time, moment.rate, &mut steps) {
            steps.fill(value);
        }
        match params[1].fill(moment.time, moment.rate, &mut detunes) {
            Some(0.0) => {}
            Some(value) => {
                let times = (value / 1200.0).exp2();
                steps.iter_mut().for_each(|step| *step *= times);
            }
            None => steps
                .iter_mut()
                .zip(&detunes)
                .for_each(|(step, detune)| *step *= (detune / 1200.0).exp2()),
        }
        let per_sample = 1.0 / moment.rate as f32;
        steps.iter_mut().for_each(|step| *step *= per_sample);
        let samples = out.start(1);
        let steps = &steps[part.clone()];
        let mut place = self.place;
        match &self.shape {
            Shape::Sine => {
                for (out, step) in samples[0][part].iter_mut().zip(steps) {
                    *out = (place * TAU).sin();
                    place += step;
                    place -= place.floor();
                }
            }
            Shape::Table(wave) => {
                let most = steps.iter().fold(0.0f32, |most, step| most.max(step.abs()));
                let table = wave.table(most);
                for (out, step) in samples[0][part].iter_mut().zip(steps) {
                    let at = place * TABLE as f32;
                    let index = (at as usize).min(TABLE - 1);
                    *out = table[index] + (table[index + 1] - table[index]) * (at - index as f32);
                    place += step;
                    place -= place.floor();
                }
            }
        }
        self.place = place;
    }
}
