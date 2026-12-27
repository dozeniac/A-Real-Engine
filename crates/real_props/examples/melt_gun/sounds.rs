//! The sounds of the guns, made from filtered noise and soft tones.
//! What goes on for as long as a trigger is held repeats without a seam: its
//! tones have whole waves in it, and its noise runs through the filters in a
//! circle.

use std::f32::consts::TAU;

const RATE: u32 = 22_050;
/// Length of the sounds that repeat, in seconds. Tones in them are multiples
/// of a quarter Hz.
const ROUND: f32 = 4.0;

/// What a sound is made of, from -1 to 1.
type Samples = Vec<f32>;

/// By the names of their files.
pub fn all() -> [(&'static str, Samples); 5] {
    [
        ("heat_beam", heat_beam()),
        ("laser", laser()),
        ("plasma", plasma()),
        ("thermite", thermite()),
        ("burning", burning()),
    ]
}

/// As a `.wav` with one channel and 16 bits.
pub fn wav(samples: &[f32]) -> Vec<u8> {
    let bytes = samples.len() as u32 * 2;
    let mut file = Vec::with_capacity(44 + bytes as usize);
    file.extend(b"RIFF");
    file.extend((36 + bytes).to_le_bytes());
    file.extend(b"WAVEfmt ");
    file.extend(16u32.to_le_bytes());
    file.extend([1u16, 1].map(u16::to_le_bytes).as_flattened());
    file.extend([RATE, RATE * 2].map(u32::to_le_bytes).as_flattened());
    file.extend([2u16, 16].map(u16::to_le_bytes).as_flattened());
    file.extend(b"data");
    file.extend(bytes.to_le_bytes());
    for sample in samples {
        file.extend(((sample * 32767.0) as i16).to_le_bytes());
    }
    file
}

/// A gas flame under pressure: a deep roar, and a little air above it.
fn heat_beam() -> Vec<f32> {
    let count = samples(ROUND);
    let roar = band(noise(count, 1), 110.0, 420.0, true);
    let body = band(noise(count, 2), 380.0, 1100.0, true);
    let air = band(noise(count, 3), 1800.0, 4200.0, true);
    let flicker = low(noise(count, 4), 7.0, true);
    let sound = (0..count).map(|i| {
        let waver = 1.0 + 0.22 * flicker[i].clamp(-2.0, 2.0);
        let hum = tone(i, 55.0) * 0.5 + tone(i, 110.25) * 0.25;
        (roar[i] * 0.75 + body[i] * 0.38) * waver + air[i] * 0.09 + hum
    });
    level(sound.collect(), 0.3)
}

/// An even hum of tones that beat slowly against each other.
fn laser() -> Vec<f32> {
    let count = samples(ROUND);
    let air = band(noise(count, 5), 2200.0, 5200.0, true);
    let sound = (0..count).map(|i| {
        let sway = 1.0 + 0.12 * tone(i, 5.5);
        let low = tone(i, 98.0) + tone(i, 98.75) * 0.8;
        let middle = tone(i, 196.25) * 0.5 + tone(i, 294.0) * 0.28;
        let high = tone(i, 588.5) * 0.08 + tone(i, 882.0) * 0.045;
        (low * 0.6 + middle + high) * sway + air[i] * 0.05
    });
    level(sound.collect(), 0.26)
}

/// A round bolt that falls in pitch, with a puff of air as it leaves.
fn plasma() -> Vec<f32> {
    let count = samples(0.5);
    let puff = band(noise(count, 6), 200.0, 1500.0, false);
    let (mut phase, mut wobble) = (0.0f32, 0.0f32);
    let sound = (0..count).map(|i| {
        let time = i as f32 / RATE as f32;
        let pitch = 95.0 + 620.0 * (-time * 13.0).exp();
        phase = (phase + pitch / RATE as f32).fract();
        wobble = (wobble + pitch * 1.5 / RATE as f32).fract();
        let bend = (wobble * TAU).sin() * 0.9 * (-time * 9.0).exp();
        let bolt = (phase * TAU + bend).sin() * (-time * 7.5).exp();
        bolt + puff[i] * 0.3 * (-time * 24.0).exp()
    });
    level(ends(sound.collect(), 0.004), 0.5)
}

/// A launcher: a short push and a hollow thump.
fn thermite() -> Vec<f32> {
    let count = samples(0.45);
    let push = band(noise(count, 7), 120.0, 800.0, false);
    let mut phase = 0.0f32;
    let sound = (0..count).map(|i| {
        let time = i as f32 / RATE as f32;
        let pitch = 58.0 + 130.0 * (-time * 22.0).exp();
        phase = (phase + pitch / RATE as f32).fract();
        (phase * TAU).sin() * (-time * 9.0).exp() + push[i] * 0.5 * (-time * 15.0).exp()
    });
    level(ends(sound.collect(), 0.003), 0.55)
}

/// A bright fire that hisses and spits.
fn burning() -> Vec<f32> {
    let count = samples(ROUND);
    let fire = band(noise(count, 8), 160.0, 700.0, true);
    let hiss = band(noise(count, 9), 1500.0, 5000.0, true);
    let gusts = low(noise(count, 10), 9.0, true);
    let sound = (0..count).map(|i| {
        let gust = gusts[i].clamp(-2.0, 2.0);
        fire[i] * (0.7 + 0.25 * gust) + hiss[i] * (0.3 + 0.12 * gust)
    });
    level(sound.collect(), 0.28)
}

fn samples(seconds: f32) -> usize {
    (seconds * RATE as f32) as usize
}

fn tone(sample: usize, frequency: f32) -> f32 {
    // In f64: after four seconds an f32 would no longer end on a whole wave.
    let waves = sample as f64 * frequency as f64 / RATE as f64;
    (waves.fract() as f32 * TAU).sin()
}

fn noise(count: usize, seed: u32) -> Vec<f32> {
    let mut state = seed.wrapping_mul(0x9E37_79B9) | 1;
    let next = |_| {
        state ^= state << 13;
        state ^= state >> 17;
        state ^= state << 5;
        state as f32 / u32::MAX as f32 * 2.0 - 1.0
    };
    (0..count).map(next).collect()
}

/// Leaves out what is higher than `cutoff`, twice, and evens out the loudness.
/// In a circle, the end already knows how the beginning goes on.
fn low(mut sound: Vec<f32>, cutoff: f32, circle: bool) -> Vec<f32> {
    let follow = 1.0 - (-TAU * cutoff / RATE as f32).exp();
    for _ in 0..2 {
        let mut value = 0.0;
        if circle {
            sound.iter().for_each(|v| value += (v - value) * follow);
        }
        for sample in &mut sound {
            value += (*sample - value) * follow;
            *sample = value;
        }
    }
    even(sound)
}

/// Leaves out what is lower than `from` or higher than `to`.
fn band(sound: Vec<f32>, from: f32, to: f32, circle: bool) -> Vec<f32> {
    let mut sound = low(sound, to, circle);
    let follow = 1.0 - (-TAU * from / RATE as f32).exp();
    let mut deep = 0.0;
    if circle {
        sound.iter().for_each(|v| deep += (v - deep) * follow);
    }
    for sample in &mut sound {
        deep += (*sample - deep) * follow;
        *sample -= deep;
    }
    even(sound)
}

/// The same loudness on average for every noise.
fn even(mut sound: Vec<f32>) -> Vec<f32> {
    let power = sound.iter().map(|v| v * v).sum::<f32>() / sound.len().max(1) as f32;
    let gain = 1.0 / power.sqrt().max(1e-6);
    sound.iter_mut().for_each(|v| *v *= gain);
    sound
}

/// Begins and ends at zero.
fn ends(mut sound: Vec<f32>, attack: f32) -> Vec<f32> {
    let (count, rise, fall) = (sound.len(), samples(attack), samples(0.05));
    for (i, sample) in sound.iter_mut().enumerate() {
        let start = i as f32 / rise as f32;
        let end = (count - 1 - i) as f32 / fall as f32;
        *sample *= start.min(end).min(1.0);
    }
    sound
}

/// Sets the loudest point.
fn level(mut sound: Vec<f32>, volume: f32) -> Vec<f32> {
    let loudest = sound.iter().fold(0.0f32, |most, v| most.max(v.abs()));
    let gain = volume / loudest.max(1e-6);
    sound.iter_mut().for_each(|v| *v *= gain);
    sound
}
