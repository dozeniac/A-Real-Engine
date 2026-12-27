//! What a player changed: other controls, and how strongly movements count. Only the
//! differences are kept, so that a new version of the game can bring new actions.

use std::collections::BTreeMap;

use real_engine::prelude::*;
use serde::{Deserialize, Serialize};

const VERSION: u32 = 1;
/// More would make a camera spin out of control.
pub const SENSITIVITY: std::ops::RangeInclusive<f32> = 0.05..=20.0;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Tuning {
    pub sensitivity: f32,
    pub invert_x: bool,
    pub invert_y: bool,
}

impl Default for Tuning {
    fn default() -> Self {
        Self {
            sensitivity: 1.0,
            invert_x: false,
            invert_y: false,
        }
    }
}

impl Tuning {
    pub(crate) fn factor(&self) -> Vec3 {
        let by = match self.sensitivity.is_finite() {
            true => self
                .sensitivity
                .clamp(*SENSITIVITY.start(), *SENSITIVITY.end()),
            false => 1.0,
        };
        let sign = |inverted| if inverted { -1.0 } else { 1.0 };
        Vec3::new(sign(self.invert_x), sign(self.invert_y), 1.0) * by
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Overrides {
    version: u32,
    /// Controls by the id of the binding, with "/part" behind it in a composite. An
    /// empty one takes the control away.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub(crate) bindings: BTreeMap<String, String>,
    /// By the id of the action.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub(crate) actions: BTreeMap<String, Tuning>,
}

impl Default for Overrides {
    fn default() -> Self {
        Self {
            version: VERSION,
            bindings: BTreeMap::new(),
            actions: BTreeMap::new(),
        }
    }
}

pub(crate) fn place(binding: &str, part: Option<&str>) -> String {
    match part {
        Some(part) => format!("{binding}/{part}"),
        None => binding.into(),
    }
}

impl Overrides {
    pub fn read(text: &str) -> Result<Self, String> {
        let read: Self = ron::from_str(text).map_err(|error| error.to_string())?;
        match read.version > VERSION {
            true => Err("these controls were saved by a newer version of the game".into()),
            false => Ok(read),
        }
    }

    pub fn write(&self) -> String {
        ron::to_string(self).unwrap_or_default()
    }

    pub fn is_empty(&self) -> bool {
        self.bindings.is_empty() && self.actions.is_empty()
    }

    pub(crate) fn binding(&self, binding: &str, part: Option<&str>) -> Option<&str> {
        self.bindings.get(&place(binding, part)).map(String::as_str)
    }
}
