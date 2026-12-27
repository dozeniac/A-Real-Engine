//! Bindings that join several controls, such as four keys into a direction.

use std::sync::Arc;

use real_engine::prelude::*;

use crate::step::{choice, setting, Register, Setting, Step};
use crate::value::Value;

pub trait Composite: Send + Sync {
    /// The names of its parts, and whether each has to be there.
    fn parts(&self) -> &'static [(&'static str, bool)];

    /// Makes one value of those of its parts, in the order of [`Self::parts`].
    fn join(&self, values: &[Value]) -> Value;

    /// Its last part means something else alone. "Ctrl and S" keeps S from doing
    /// what S does.
    fn hides_alone(&self) -> bool {
        false
    }
}

/// Which of two opposite keys counts when both are held.
#[derive(Clone, Copy)]
struct Opposite(f32);

impl Opposite {
    fn read(step: &Step) -> Result<Self, String> {
        let wins = step.choice("opposite", &["none", "positive", "negative"])?;
        Ok(Self(match wins {
            "positive" => 1.0,
            "negative" => -1.0,
            _ => 0.0,
        }))
    }

    fn between(self, negative: Value, positive: Value) -> f32 {
        match negative.is_on() && positive.is_on() {
            true => self.0,
            false => positive.number() - negative.number(),
        }
    }
}

const OPPOSITE: Setting = choice(
    "opposite",
    &["none", "positive", "negative"],
    "What counts when both are held: `none`, `positive` (right, up) or `negative`",
);

struct Axis(Opposite);

impl Composite for Axis {
    fn parts(&self) -> &'static [(&'static str, bool)] {
        &[("negative", true), ("positive", true)]
    }

    fn join(&self, values: &[Value]) -> Value {
        self.0.between(values[0], values[1]).into()
    }
}

struct Directions {
    opposite: Opposite,
    normalize: bool,
}

impl Composite for Directions {
    fn parts(&self) -> &'static [(&'static str, bool)] {
        &[
            ("up", true),
            ("down", true),
            ("left", true),
            ("right", true),
        ]
    }

    fn join(&self, values: &[Value]) -> Value {
        let x = self.opposite.between(values[2], values[3]);
        let y = self.opposite.between(values[1], values[0]);
        let way = Vec2::new(x, y);
        match self.normalize {
            true => way.clamp_length_max(1.0).into(),
            false => way.into(),
        }
    }
}

struct Together;

impl Composite for Together {
    fn parts(&self) -> &'static [(&'static str, bool)] {
        &[
            ("modifier", true),
            ("second modifier", false),
            ("control", true),
        ]
    }

    fn join(&self, values: &[Value]) -> Value {
        // One that is not there does not have to be held.
        let held = values[0].is_on() && values[1].is_on();
        match held {
            true => values[2],
            false => Value::none(values[2].kind()),
        }
    }

    fn hides_alone(&self) -> bool {
        true
    }
}

pub(crate) fn builtin() -> Register<dyn Composite> {
    let mut all: Register<dyn Composite> = Register(Default::default());
    all.add(
        "directions",
        "Four keys that make a direction: up, down, left and right",
        const {
            &[
                setting(
                    "normalize",
                    "true",
                    "Two keys together are not longer than one",
                ),
                OPPOSITE,
            ]
        },
        |step| {
            Ok(Arc::new(Directions {
                opposite: Opposite::read(step)?,
                normalize: step.flag("normalize", true)?,
            }))
        },
    );
    all.add(
        "axis",
        "Two keys that make a number from -1 to 1: negative and positive",
        const { &[OPPOSITE] },
        |step| Ok(Arc::new(Axis(Opposite::read(step)?))),
    );
    all.add(
        "together",
        "A control that only counts while one or two others are held: modifier, second modifier, control",
        &[],
        |_| Ok(Arc::new(Together)),
    );
    all
}
