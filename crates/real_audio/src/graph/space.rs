//! Where a sound comes from: left or right, near or far.

use real_engine::prelude::Vec3;
use std::f32::consts::FRAC_PI_2;

use super::param::Param;
use super::{Block, Moment, BLOCK};

/// Shares of the left and right side that come in, for both that go out.
type Shares = [[f32; 2]; 2];

/// `pan` goes from -1, left, to 1, right.
fn panned(pan: f32, is_mono: bool) -> Shares {
    let turn = |x: f32| (x * FRAC_PI_2).sin_cos();
    if is_mono {
        let (right, left) = turn((pan + 1.0) / 2.0);
        [[left, 0.0], [right, 0.0]]
    } else if pan <= 0.0 {
        let (right, left) = turn(pan + 1.0);
        [[1.0, left], [0.0, right]]
    } else {
        let (right, left) = turn(pan);
        [[left, 0.0], [right, 1.0]]
    }
}

pub(super) fn pan(moment: &Moment, params: &mut [Param], input: &Block, out: &mut Block) {
    if input.channels == 0 {
        return;
    }
    let is_mono = input.channels == 1;
    let mut pans = [0.0; BLOCK];
    let steady = params[0].fill(moment.time, moment.rate, &mut pans);
    let mut shares = panned(steady.unwrap_or(0.0), is_mono);
    let (left, right) = (*input.side(0), *input.side(1));
    let samples = out.start(2);
    for k in 0..BLOCK {
        if steady.is_none() {
            shares = panned(pans[k], is_mono);
        }
        samples[0][k] = left[k] * shares[0][0] + right[k] * shares[0][1];
        samples[1][k] = left[k] * shares[1][0] + right[k] * shares[1][1];
    }
}

/// Who listens. Its nine values are its place, where it looks, and what is up.
pub(super) fn listener(params: &mut [Param], time: f64) -> [Vec3; 3] {
    let mut value = |index: usize| params[index].now(time);
    [0, 3, 6].map(|at| Vec3::new(value(at), value(at + 1), value(at + 2)))
}

/// Settings of a sound with a place, by the numbers in `three/sounds.js`.
pub(super) struct Place {
    /// 0 linear, 1 inverse, 2 exponential.
    pub distance: u32,
    pub near: f32,
    pub far: f32,
    pub falloff: f32,
    /// In degrees, and how loud it is outside.
    pub inner: f32,
    pub outer: f32,
    pub outer_gain: f32,
    last: Option<Shares>,
}

impl Place {
    pub fn new() -> Self {
        Self {
            distance: 1,
            near: 1.0,
            far: 10000.0,
            falloff: 1.0,
            inner: 360.0,
            outer: 360.0,
            outer_gain: 0.0,
            last: None,
        }
    }

    pub fn set(&mut self, name: u32, value: f32) {
        match name {
            0 => self.distance = value as u32,
            1 => self.near = value,
            2 => self.far = value,
            3 => self.falloff = value,
            4 => self.inner = value,
            5 => self.outer = value,
            _ => self.outer_gain = value,
        }
    }

    fn loud(&self, away: f32) -> f32 {
        let (near, far) = (self.near.min(self.far), self.near.max(self.far));
        match self.distance {
            0 if near == far => 1.0 - self.falloff.clamp(0.0, 1.0),
            0 => 1.0 - self.falloff.clamp(0.0, 1.0) * (away.clamp(near, far) - near) / (far - near),
            _ if self.near <= 0.0 => 0.0,
            1 => self.near / (self.near + self.falloff * (away.max(self.near) - self.near)),
            _ => (away.max(self.near) / self.near).powf(-self.falloff),
        }
    }

    fn cone(&self, towards: Vec3, facing: Vec3) -> f32 {
        if facing == Vec3::ZERO || (self.inner >= 360.0 && self.outer >= 360.0) {
            return 1.0;
        }
        let angle = towards.angle_between(facing).to_degrees();
        let (inner, outer) = (self.inner.abs() / 2.0, self.outer.abs() / 2.0);
        if angle <= inner {
            1.0
        } else if angle >= outer {
            self.outer_gain
        } else {
            let share = (angle - inner) / (outer - inner);
            1.0 - share + self.outer_gain * share
        }
    }

    fn shares(&self, [ears, forward, up]: [Vec3; 3], at: Vec3, facing: Vec3, mono: bool) -> Shares {
        let apart = at - ears;
        let gain = self.loud(apart.length()) * self.cone(-apart, facing);
        let mut pan = 0.0;
        let right = forward.cross(up).normalize_or_zero();
        if let (Some(way), true) = (apart.try_normalize(), right != Vec3::ZERO) {
            let forward = forward.normalize_or_zero();
            let level = way - way.dot(right.cross(forward)) * right.cross(forward);
            if let Some(level) = level.try_normalize() {
                // From -180 to 180, where what is behind counts like in front.
                let mut angle = level.dot(right).atan2(level.dot(forward)).to_degrees();
                if angle > 90.0 {
                    angle = 180.0 - angle;
                } else if angle < -90.0 {
                    angle = -180.0 - angle;
                }
                pan = angle / 90.0;
            }
        }
        panned(pan, mono).map(|side| side.map(|share| share * gain))
    }

    /// `params` are its place and where it points to.
    pub fn process(
        &mut self,
        moment: &Moment,
        params: &mut [Param],
        listener: [Vec3; 3],
        input: &Block,
        out: &mut Block,
    ) {
        if input.channels == 0 {
            self.last = None;
            return;
        }
        let mut value = |index: usize| params[index].now(moment.time);
        let at = Vec3::new(value(0), value(1), value(2));
        let facing = Vec3::new(value(3), value(4), value(5));
        let goal = self.shares(listener, at, facing, input.channels == 1);
        let from = self.last.replace(goal).unwrap_or(goal);
        let samples = out.start(2);
        for (side, out) in samples.iter_mut().enumerate() {
            for (k, out) in out.iter_mut().enumerate() {
                // What moves would crackle if it jumped with each block.
                let share = (k + 1) as f32 / BLOCK as f32;
                let of = |other: usize| {
                    let (from, goal) = (from[side][other], goal[side][other]);
                    (from + (goal - from) * share) * input.side(other)[k]
                };
                *out = of(0) + of(1);
            }
        }
    }
}
