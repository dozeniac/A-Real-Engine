//! What a player has to do with a control until the action is performed.

use std::sync::Arc;

use crate::step::{setting, Register, Step};

/// What an interaction sees each time.
#[derive(Debug, Clone, Copy)]
pub struct Moment {
    /// Whether the control is pressed now, and was the last time.
    pub on: bool,
    pub was: bool,
    /// Seconds since the last time.
    pub delta: f32,
}

/// What an interaction remembers. Each binding and player has one of its own.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Memory {
    /// It has begun and is not over. The action ends when none is busy.
    pub busy: bool,
    /// Free to use.
    pub time: f32,
    pub count: u32,
    pub done: bool,
}

pub trait Interaction: Send + Sync {
    /// Whether the action is performed now. Say in [`Memory::busy`] if it goes on.
    fn step(&self, now: Moment, memory: &mut Memory) -> bool;
}

/// As soon as the control is pressed.
pub(crate) struct Press;

impl Interaction for Press {
    fn step(&self, now: Moment, memory: &mut Memory) -> bool {
        memory.busy = now.on;
        now.on && !now.was
    }
}

struct Release;

impl Interaction for Release {
    fn step(&self, now: Moment, memory: &mut Memory) -> bool {
        let done = memory.busy && !now.on;
        memory.busy = now.on;
        done
    }
}

struct Hold {
    time: f32,
}

impl Interaction for Hold {
    fn step(&self, now: Moment, memory: &mut Memory) -> bool {
        if now.on && !now.was {
            *memory = Memory {
                busy: true,
                ..Default::default()
            };
            return false;
        }
        if !now.on {
            memory.busy = false;
        }
        if !memory.busy || memory.done {
            return false;
        }
        memory.time += now.delta;
        memory.done = memory.time >= self.time;
        memory.done
    }
}

/// One short press, or several.
struct Taps {
    count: u32,
    time: f32,
    gap: f32,
}

impl Interaction for Taps {
    fn step(&self, now: Moment, memory: &mut Memory) -> bool {
        if now.on && !now.was {
            memory.count = if memory.busy { memory.count } else { 0 };
            memory.busy = true;
            memory.time = 0.0;
            return false;
        }
        if !memory.busy {
            return false;
        }
        memory.time += now.delta;
        if !now.on && now.was {
            // The time of a press that ended just now still counts for it.
            if memory.time > self.time {
                memory.busy = false;
                return false;
            }
            memory.count += 1;
            memory.time = 0.0;
            if memory.count >= self.count {
                memory.busy = false;
                return true;
            }
            return false;
        }
        let limit = if now.on { self.time } else { self.gap };
        if memory.time > limit {
            memory.busy = false;
        }
        false
    }
}

fn time(step: &Step, name: &str, usual: f32) -> Result<f32, String> {
    let time = step.number(name, usual)?;
    match time > 0.0 {
        true => Ok(time),
        false => Err(format!("`{name}` of `{}` is above 0", step.name)),
    }
}

pub(crate) fn builtin() -> Register<dyn Interaction> {
    const TIME: crate::step::Setting =
        setting("time", "0.2", "The longest a press may last, in seconds");
    let mut all: Register<dyn Interaction> = Register(Default::default());
    all.add("press", "As soon as it is pressed", &[], |_| {
        Ok(Arc::new(Press))
    });
    all.add("release", "When it is let go", &[], |_| {
        Ok(Arc::new(Release))
    });
    all.add(
        "hold",
        "After it was held for a while",
        const { &[setting("time", "0.4", "How long, in seconds")] },
        |step| {
            Ok(Arc::new(Hold {
                time: time(step, "time", 0.4)?,
            }))
        },
    );
    all.add(
        "tap",
        "When it is let go quickly",
        const { &[TIME] },
        |step| {
            Ok(Arc::new(Taps {
                count: 1,
                time: time(step, "time", 0.2)?,
                gap: 0.0,
            }))
        },
    );
    all.add(
        "multi tap",
        "After several quick presses",
        const {
            &[
                setting("count", "2", "How many"),
                TIME,
                setting("gap", "0.3", "The longest time between two, in seconds"),
            ]
        },
        |step| {
            let count = step.number("count", 2.0)?;
            if !(1.0..=10.0).contains(&count) {
                return Err("`count` of a multi tap is from 1 to 10".into());
            }
            Ok(Arc::new(Taps {
                count: count as u32,
                time: time(step, "time", 0.2)?,
                gap: time(step, "gap", 0.3)?,
            }))
        },
    );
    all
}
