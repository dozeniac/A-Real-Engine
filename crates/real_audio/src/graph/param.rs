//! A value of a node that can change over time, such as a volume that fades.

use std::collections::VecDeque;
use std::sync::Arc;

use super::{Samples, BLOCK};

/// Times that differ by less are the same.
const SAME: f64 = 1e-9;

#[derive(Clone)]
pub(super) enum Change {
    Set(f32),
    Linear(f32),
    Exponential(f32),
    /// Comes closer to a goal and never reaches it.
    Target {
        goal: f32,
        seconds: f64,
    },
    Curve {
        values: Arc<Samples>,
        seconds: f64,
    },
}

struct Event {
    time: f64,
    change: Change,
}

/// What it does when no ramp is on.
enum Hold {
    Still,
    Target { goal: f32, seconds: f64 },
    Curve { values: Arc<Samples>, seconds: f64 },
}

pub(super) struct Param {
    /// The value at `since`.
    value: f32,
    since: f64,
    hold: Hold,
    events: VecDeque<Event>,
    range: (f32, f32),
    /// What sound that is connected to it adds.
    pub added: Option<Box<[f32; BLOCK]>>,
}

impl Param {
    pub fn new(value: f32, least: f32, most: f32) -> Self {
        Self {
            value,
            since: 0.0,
            hold: Hold::Still,
            events: VecDeque::new(),
            range: (least, most),
            added: None,
        }
    }

    pub fn change(&mut self, time: f64, change: Change) {
        let at = self.events.partition_point(|event| event.time <= time);
        self.events.insert(at, Event { time, change });
    }

    /// At once, whatever is planned.
    pub fn set(&mut self, now: f64, value: f32) {
        if self.events.is_empty() {
            (self.value, self.since, self.hold) = (value, now, Hold::Still);
        } else {
            self.change(now, Change::Set(value));
        }
    }

    pub fn cancel(&mut self, from: f64) {
        self.events.retain(|event| event.time < from);
    }

    /// Stays at the value that it has at a time.
    pub fn cancel_and_hold(&mut self, now: f64, from: f64) {
        self.advance(now);
        let before = self.events.partition_point(|event| event.time < from);
        let next = self.events.get(before).map(|event| event.change.clone());
        // The value is only known if nothing else happens before.
        let value = (before == 0).then(|| self.at(from));
        self.events.truncate(before);
        match (next, value) {
            (Some(Change::Linear(_)), Some(value)) => self.change(from, Change::Linear(value)),
            (Some(Change::Exponential(_)), Some(value)) => {
                self.change(from, Change::Exponential(value))
            }
            (_, Some(value)) => self.change(from, Change::Set(value)),
            _ => {}
        }
    }

    fn held(&self, time: f64) -> f32 {
        let passed = (time - self.since).max(0.0);
        match &self.hold {
            Hold::Still => self.value,
            Hold::Target { seconds, goal } if *seconds <= 0.0 => *goal,
            Hold::Target { goal, seconds } => {
                goal + (self.value - goal) * (-passed / seconds).exp() as f32
            }
            Hold::Curve { values, seconds } => {
                let values = &values.channels[0];
                let last = values.len() - 1;
                let place = (passed / seconds).min(1.0) * last as f64;
                let at = (place as usize).min(last);
                let next = values[(at + 1).min(last)];
                values[at] + (next - values[at]) * (place - at as f64) as f32
            }
        }
    }

    /// Puts what has happened behind it.
    fn advance(&mut self, time: f64) {
        while self
            .events
            .front()
            .is_some_and(|event| event.time <= time + SAME)
        {
            let Some(Event { time, change }) = self.events.pop_front() else {
                return;
            };
            let before = self.held(time);
            self.since = time;
            (self.value, self.hold) = match change {
                Change::Set(value) | Change::Linear(value) | Change::Exponential(value) => {
                    (value, Hold::Still)
                }
                Change::Target { goal, seconds } => (before, Hold::Target { goal, seconds }),
                Change::Curve { values, seconds } => (before, Hold::Curve { values, seconds }),
            };
        }
    }

    /// Where the ramp to the next event begins.
    fn ramp_from(&self) -> (f64, f32) {
        match self.hold {
            Hold::Curve { seconds, .. } => {
                let end = self.since + seconds;
                (end, self.held(end))
            }
            _ => (self.since, self.value),
        }
    }

    /// The value at a time that is not before what `advance` was told.
    fn at(&self, time: f64) -> f32 {
        let Some(next) = self.events.front() else {
            return self.held(time);
        };
        let (start, value) = self.ramp_from();
        if time < start {
            return self.held(time);
        }
        let share = ((time - start) / (next.time - start).max(SAME)).clamp(0.0, 1.0);
        match next.change {
            Change::Linear(goal) => value + (goal - value) * share as f32,
            Change::Exponential(goal) if value * goal > 0.0 => {
                value * ((goal / value) as f64).powf(share) as f32
            }
            _ => self.held(time),
        }
    }

    /// The value now, for what does not need it for each sample.
    pub fn now(&mut self, time: f64) -> f32 {
        self.advance(time);
        let added = self.added.as_ref().map_or(0.0, |added| added[0]);
        self.fit(self.at(time) + added)
    }

    fn fit(&self, value: f32) -> f32 {
        match value.is_nan() {
            true => self.range.0.max(0.0),
            false => value.clamp(self.range.0, self.range.1),
        }
    }

    /// The values for a block of samples. If all are the same, it returns that
    /// one and leaves `out` alone.
    pub fn fill(&mut self, time: f64, rate: f64, out: &mut [f32; BLOCK]) -> Option<f32> {
        self.advance(time);
        let end = time + BLOCK as f64 / rate;
        let is_quiet = match self.events.front() {
            None => true,
            Some(next) => {
                next.time >= end
                    && !matches!(next.change, Change::Linear(_) | Change::Exponential(_))
            }
        };
        if is_quiet && matches!(self.hold, Hold::Still) && self.added.is_none() {
            return Some(self.fit(self.value));
        }
        let mut at = 0;
        while at < BLOCK {
            let from = time + at as f64 / rate;
            self.advance(from);
            let left = match self.events.front() {
                // A little less, or a sample before a sound begins would be as
                // loud as if nothing was planned.
                Some(next) => ((next.time - from - SAME) * rate).ceil().max(1.0) as usize,
                None => BLOCK,
            };
            let until = (at + left).min(BLOCK);
            self.piece(from, rate, &mut out[at..until]);
            at = until;
        }
        if let Some(added) = &self.added {
            out.iter_mut()
                .zip(&**added)
                .for_each(|(out, added)| *out += added);
        }
        for value in out {
            *value = self.fit(*value);
        }
        None
    }

    /// Between two events. Steps from value to value, which is much faster than
    /// finding out each one.
    fn piece(&self, from: f64, rate: f64, out: &mut [f32]) {
        let first = self.at(from);
        let ramp = self.events.front().and_then(|next| {
            let (start, value) = self.ramp_from();
            let steps = ((next.time - start) * rate).max(1.0);
            match next.change {
                _ if from < start => None,
                Change::Linear(goal) => Some((1.0, (goal - value) as f64 / steps)),
                Change::Exponential(goal) if value * goal > 0.0 => {
                    Some((((goal / value) as f64).powf(1.0 / steps), 0.0))
                }
                _ => None,
            }
        });
        let (times, plus) = match (ramp, &self.hold) {
            (Some(ramp), _) => ramp,
            (None, Hold::Still) => (1.0, 0.0),
            (None, Hold::Target { goal, seconds }) => {
                let times = match *seconds > 0.0 {
                    true => (-1.0 / (seconds * rate)).exp(),
                    false => 0.0,
                };
                (times, *goal as f64 * (1.0 - times))
            }
            (None, Hold::Curve { .. }) => {
                for (k, out) in out.iter_mut().enumerate() {
                    *out = self.held(from + k as f64 / rate);
                }
                return;
            }
        };
        let mut value = first as f64;
        for out in out {
            *out = value as f32;
            value = value * times + plus;
        }
    }
}
