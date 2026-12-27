//! What changes a value on its way from the control to the action.

use std::sync::Arc;

use real_engine::prelude::*;

use crate::step::{choice, setting, Register, Step};
use crate::value::Value;

pub trait Processor: Send + Sync {
    /// `delta` are the seconds since the last time.
    fn apply(&self, value: Value, delta: f32) -> Value;
}

/// Leaves out the middle, where worn sticks never quite rest, and the rim.
struct DeadZone {
    min: f32,
    max: f32,
    /// Look at each direction on its own, which makes it easy to go straight.
    axial: bool,
}

impl DeadZone {
    fn stretch(&self, amount: f32) -> f32 {
        let share = (amount.abs() - self.min) / (self.max - self.min);
        share.clamp(0.0, 1.0) * amount.signum()
    }
}

impl Processor for DeadZone {
    fn apply(&self, value: Value, _delta: f32) -> Value {
        value.map(|way| match self.axial {
            true => Vec3::new(
                self.stretch(way.x),
                self.stretch(way.y),
                self.stretch(way.z),
            ),
            false => way.normalize_or_zero() * self.stretch(way.length()),
        })
    }
}

/// Never longer than 1, and always 1 with `full`.
struct Normalize {
    full: bool,
}

impl Processor for Normalize {
    fn apply(&self, value: Value, _delta: f32) -> Value {
        value.map(|way| match self.full {
            true => way.normalize_or_zero(),
            false => way.clamp_length_max(1.0),
        })
    }
}

struct Multiply(Vec3);

impl Processor for Multiply {
    fn apply(&self, value: Value, _delta: f32) -> Value {
        value.map(|way| way * self.0)
    }
}

struct PerSecond(f32);

impl Processor for PerSecond {
    fn apply(&self, value: Value, delta: f32) -> Value {
        value.map(|way| way * self.0 * delta)
    }
}

struct Clamp {
    min: f32,
    max: f32,
}

impl Processor for Clamp {
    fn apply(&self, value: Value, _delta: f32) -> Value {
        value.map(|way| way.clamp(Vec3::splat(self.min), Vec3::splat(self.max)))
    }
}

struct Sensitivity {
    by: f32,
    curve: f32,
}

impl Processor for Sensitivity {
    fn apply(&self, value: Value, _delta: f32) -> Value {
        value.map(|way| way.normalize_or_zero() * way.length().powf(self.curve) * self.by)
    }
}

fn dead_zone(step: &Step) -> Result<Arc<dyn Processor>, String> {
    let (min, max) = (step.number("min", 0.15)?, step.number("max", 0.95)?);
    if !(0.0..1.0).contains(&min) || max <= min {
        return Err("`min` of a dead zone is from 0 to below 1, and `max` larger".into());
    }
    let axial = step.choice("mode", &["radial", "axial"])? == "axial";
    Ok(Arc::new(DeadZone { min, max, axial }))
}

fn invert(step: &Step) -> Result<Arc<dyn Processor>, String> {
    // Everything, unless it says what.
    let all = step.settings.is_empty();
    let sign = |name| Ok::<_, String>(if step.flag(name, all)? { -1.0 } else { 1.0 });
    let by = Vec3::new(sign("x")?, sign("y")?, sign("z")?);
    Ok(Arc::new(Multiply(by)))
}

fn scale(step: &Step) -> Result<Arc<dyn Processor>, String> {
    let all = step.number("by", 1.0)?;
    let by = Vec3::new(
        step.number("x", 1.0)?,
        step.number("y", 1.0)?,
        step.number("z", 1.0)?,
    );
    Ok(Arc::new(Multiply(by * all)))
}

fn clamp(step: &Step) -> Result<Arc<dyn Processor>, String> {
    let (min, max) = (step.number("min", -1.0)?, step.number("max", 1.0)?);
    if min > max {
        return Err("`min` of a clamp is larger than its `max`".into());
    }
    Ok(Arc::new(Clamp { min, max }))
}

fn sensitivity(step: &Step) -> Result<Arc<dyn Processor>, String> {
    let (by, curve) = (step.number("by", 1.0)?, step.number("curve", 1.0)?);
    if curve <= 0.0 {
        return Err("`curve` of a sensitivity is above 0".into());
    }
    Ok(Arc::new(Sensitivity { by, curve }))
}

pub(crate) fn builtin() -> Register<dyn Processor> {
    let mut all: Register<dyn Processor> = Register(Default::default());
    all.add(
        "dead zone",
        "Ignores small movements of a stick that is at rest, and reaches 1 a little before the rim",
        const {
            &[
                setting("min", "0.15", "Below this it counts as 0"),
                setting("max", "0.95", "Above this it counts as 1"),
                choice(
                    "mode",
                    &["radial", "axial"],
                    "`radial` looks at the length, `axial` at each direction",
                ),
            ]
        },
        dead_zone,
    );
    all.add(
        "normalize",
        "Makes a direction at most 1 long, so that walking diagonally is not faster",
        const {
            &[setting(
                "full",
                "false",
                "Makes it always 1 long unless it is 0",
            )]
        },
        |step| {
            Ok(Arc::new(Normalize {
                full: step.flag("full", false)?,
            }))
        },
    );
    all.add(
        "invert",
        "Turns directions around. Without settings all of them",
        const {
            &[
                setting("x", "false", "Left and right"),
                setting("y", "false", "Up and down"),
                setting("z", "false", "Forward and back"),
            ]
        },
        invert,
    );
    all.add(
        "scale",
        "Multiplies the value",
        const {
            &[
                setting("by", "1", "For all directions"),
                setting("x", "1", "Left and right"),
                setting("y", "1", "Up and down"),
                setting("z", "1", "Forward and back"),
            ]
        },
        scale,
    );
    all.add(
        "per second",
        "Turns how far a stick is moved into a step for this frame, so that a stick and a mouse can turn the same camera",
        const { &[setting("by", "1", "How much in a second at full tilt, such as degrees")] },
        |step| Ok(Arc::new(PerSecond(step.number("by", 1.0)?))),
    );
    all.add(
        "clamp",
        "Keeps the value between two numbers",
        const {
            &[
                setting("min", "-1", "The smallest"),
                setting("max", "1", "The largest"),
            ]
        },
        clamp,
    );
    all.add(
        "sensitivity",
        "How strongly a movement counts",
        const {
            &[
                setting("by", "1", "Larger is faster"),
                setting("curve", "1", "Above 1, small movements become finer"),
            ]
        },
        sensitivity,
    );
    all
}
