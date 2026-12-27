//! Shows what others move smoothly, although news of it comes only now and
//! then, late, and sometimes not at all.

use std::collections::VecDeque;

use real_engine::prelude::*;

use super::wire::Place;

/// Seconds between two states that are sent.
pub(super) const STEP: f64 = 1.0 / 30.0;
/// A pause that is longer than this many steps was a rest.
const REST: f64 = 4.0;
/// Whoever is further away after one step has jumped, in meters.
const JUMP: f32 = 4.0;
const MOST: usize = 64;

/// How the time of another computer relates to the one here.
#[derive(Default)]
pub(super) struct Clock {
    /// What to take away from the time here, for messages that came quickly.
    late: Option<f64>,
}

impl Clock {
    pub(super) fn hear(&mut self, now: f64, sent: f64) {
        let late = now - sent;
        self.late = Some(match self.late {
            Some(known) if late > known => known + (late - known) * 0.01,
            _ => late,
        });
    }

    /// The time there, when what arrives now was sent.
    pub(super) fn there(&self, now: f64) -> f64 {
        now - self.late.unwrap_or_default()
    }
}

/// Where an object was, for one that somebody else moves.
#[derive(Component, Default)]
pub(super) struct Motion {
    states: VecDeque<(f64, Place, bool)>,
}

impl Motion {
    pub(super) fn add(&mut self, time: f64, place: Place) {
        if let Some((last, before, _)) = self.states.back().copied() {
            // Messages overtake each other.
            if time <= last {
                return;
            }
            if time - last > STEP * REST {
                self.states.push_back((time - STEP, before, false));
            }
            let steps = ((time - last) / STEP).clamp(1.0, REST) as f32;
            let jumped = before.at.distance(place.at) > JUMP * steps;
            self.states.push_back((time, place, jumped));
        } else {
            self.states.push_back((time, place, true));
        }
        while self.states.len() > MOST {
            self.states.pop_front();
        }
    }

    pub(super) fn last(&self) -> Option<Place> {
        self.states.back().map(|(_, place, _)| *place)
    }

    /// The place at a time, and whether the object jumped there.
    pub(super) fn at(&mut self, time: f64) -> Option<(Place, bool)> {
        let mut jumped = false;
        while self.states.get(1).is_some_and(|(next, ..)| *next <= time) {
            self.states.pop_front();
            jumped |= self.states.front().is_some_and(|(.., jump)| *jump);
        }
        let (from, place, _) = self.states.front()?;
        let Some((to, next, jumps)) = self.states.get(1) else {
            return Some((*place, jumped));
        };
        if *jumps || *from > time {
            return Some((*place, jumped));
        }
        let part = ((time - from) / (to - from)) as f32;
        Some((place.between(next, part), jumped))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn place(x: f32) -> Place {
        Place {
            at: Vec3::X * x,
            turn: Quat::IDENTITY,
            scale: Vec3::ONE,
        }
    }

    #[test]
    fn it_moves_evenly_rests_and_jumps() {
        let mut motion = Motion::default();
        // One step in between is lost.
        for step in [0, 1, 3, 4] {
            motion.add(f64::from(step) * STEP, place(step as f32 * 0.1));
        }
        motion.add(2.0 * STEP, place(9.0));
        let mut x = |steps: f64| {
            let (place, jumped) = motion.at(steps * STEP).unwrap();
            assert!(!jumped || steps == 0.0);
            place.at.x
        };
        assert!((x(0.5) - 0.05).abs() < 1e-5);
        assert!((x(2.0) - 0.2).abs() < 1e-5);
        assert!((x(8.0) - 0.4).abs() < 1e-5);

        // After a long rest it does not creep towards the next place.
        motion.add(10.0, place(0.5));
        assert_eq!(motion.at(5.0).unwrap().0.at.x, 0.4);
        // Nothing is seen between two ends of a jump.
        motion.add(10.0 + STEP, place(100.0));
        assert_eq!(motion.at(10.0 + STEP * 0.9).unwrap(), (place(0.5), false));
        assert_eq!(motion.at(10.0 + STEP).unwrap(), (place(100.0), true));
    }

    #[test]
    fn a_clock_follows_the_quickest_messages() {
        let mut clock = Clock::default();
        for (step, delay) in [0.08, 0.05, 0.09, 0.05].into_iter().enumerate() {
            let sent = 100.0 + step as f64;
            clock.hear(sent - 90.0 + delay, sent);
        }
        assert!((clock.there(20.0) - 109.95).abs() < 0.001);
    }
}
