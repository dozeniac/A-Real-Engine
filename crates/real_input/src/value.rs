//! What a control or an action says: on or off, a number, or a direction.

use real_engine::prelude::*;
use serde::{Deserialize, Serialize};

/// From here on something counts as pressed, and below the second one as let go. The
/// gap keeps a trigger that is held halfway from flickering.
pub const PRESSED: f32 = 0.5;
pub const LET_GO: f32 = 0.4;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ValueKind {
    /// On or off.
    #[default]
    Bool,
    Number,
    /// To the right and up, such as a stick.
    Vec2,
    Vec3,
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Value {
    kind: ValueKind,
    parts: Vec3,
}

impl Value {
    pub fn none(kind: ValueKind) -> Self {
        let parts = Vec3::ZERO;
        Self { kind, parts }
    }

    pub fn new(kind: ValueKind, parts: Vec3) -> Self {
        let parts = if parts.is_finite() { parts } else { Vec3::ZERO };
        Self { kind, parts }.to(kind)
    }

    pub fn kind(self) -> ValueKind {
        self.kind
    }

    /// The same as another kind. A direction becomes a number by its length.
    pub fn to(self, kind: ValueKind) -> Self {
        let Vec3 { x, y, z } = self.parts;
        let flat = matches!(self.kind, ValueKind::Bool | ValueKind::Number);
        let parts = match kind {
            ValueKind::Bool => Vec3::X * (self.amount() >= PRESSED) as i32 as f32,
            ValueKind::Number if flat => Vec3::X * x,
            ValueKind::Number => Vec3::X * self.amount(),
            ValueKind::Vec2 => Vec3::new(x, y, 0.0),
            ValueKind::Vec3 => Vec3::new(x, y, z),
        };
        Self { kind, parts }
    }

    pub fn is_on(self) -> bool {
        self.amount() >= PRESSED
    }

    /// Below 0 only for numbers.
    pub fn number(self) -> f32 {
        self.to(ValueKind::Number).parts.x
    }

    pub fn vec2(self) -> Vec2 {
        self.parts.truncate()
    }

    pub fn vec3(self) -> Vec3 {
        self.parts
    }

    /// How far it is from rest.
    pub fn amount(self) -> f32 {
        self.parts.length()
    }

    /// Changes all parts alike.
    pub fn map(self, change: impl FnOnce(Vec3) -> Vec3) -> Self {
        Self::new(self.kind, change(self.parts))
    }
}

impl From<bool> for Value {
    fn from(on: bool) -> Self {
        Self::new(ValueKind::Bool, Vec3::X * on as i32 as f32)
    }
}

impl From<f32> for Value {
    fn from(number: f32) -> Self {
        Self::new(ValueKind::Number, Vec3::X * number)
    }
}

impl From<Vec2> for Value {
    fn from(way: Vec2) -> Self {
        Self::new(ValueKind::Vec2, way.extend(0.0))
    }
}

impl From<Vec3> for Value {
    fn from(way: Vec3) -> Self {
        Self::new(ValueKind::Vec3, way)
    }
}
