//! How a control is written: "keyboard/w", "gamepad/left stick" or "gamepad/left stick/up".

use real_engine::prelude::*;

use crate::device::{ControlId, Device, DeviceKind, Devices};
use crate::value::{Value, ValueKind};

/// One part of a control that has a direction.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Part {
    Whole,
    X,
    Y,
    Up,
    Down,
    Left,
    Right,
}

const PARTS: [(&str, Part); 6] = [
    ("x", Part::X),
    ("y", Part::Y),
    ("up", Part::Up),
    ("down", Part::Down),
    ("left", Part::Left),
    ("right", Part::Right),
];

impl Part {
    fn of(self, value: Value) -> Value {
        let Vec2 { x, y } = value.vec2();
        match self {
            Self::Whole => value,
            Self::X => x.into(),
            Self::Y => y.into(),
            Self::Up => y.max(0.0).into(),
            Self::Down => (-y).max(0.0).into(),
            Self::Left => (-x).max(0.0).into(),
            Self::Right => x.max(0.0).into(),
        }
    }
}

/// Where a binding reads its value.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Source {
    pub control: ControlId,
    pub part: Part,
}

impl Source {
    pub fn parse(path: &str, devices: &mut Devices) -> Result<Self, String> {
        let mut words = path.split('/').map(str::trim);
        let (Some(kind), Some(name)) = (words.next(), words.next()) else {
            let example = "a control looks like `keyboard/space` or `gamepad/left stick`";
            return Err(format!("{example}, not `{path}`"));
        };
        let control = devices.find(&DeviceKind::named(kind), &name.to_lowercase())?;
        let part = match words.next().map(str::to_lowercase) {
            None => Part::Whole,
            Some(wanted) => {
                let known = PARTS.iter().find(|(name, _)| *name == wanted);
                let (_, part) = known.ok_or_else(|| {
                    format!("`{wanted}` is not up, down, left, right, x or y in `{path}`")
                })?;
                if matches!(devices.control(control).kind, ValueKind::Bool) {
                    return Err(format!("`{path}` is a button and has no directions"));
                }
                *part
            }
        };
        Ok(Self { control, part })
    }

    pub fn path(&self, devices: &Devices) -> String {
        let control = devices.control(self.control);
        let mut path = format!("{}/{}", devices.kind(self.control).name(), control.name);
        if let Some((name, _)) = PARTS.iter().find(|(_, part)| *part == self.part) {
            path += "/";
            path += name;
        }
        path
    }

    pub(crate) fn read(&self, device: &Device) -> Value {
        self.part.of(device.value(self.control.index))
    }

    /// The direction in which a stick was moved, for bindings that need a button.
    pub(crate) fn strongest(control: ControlId, value: Value) -> Self {
        let way = value.vec2();
        let part = match (value.kind(), way.x.abs() > way.y.abs()) {
            (ValueKind::Bool | ValueKind::Number, _) => Part::Whole,
            (_, true) if way.x > 0.0 => Part::Right,
            (_, true) => Part::Left,
            _ if way.y > 0.0 => Part::Up,
            _ => Part::Down,
        };
        Self { control, part }
    }
}

/// How players read a control: "Space", "Left stick up", "Right mouse button".
pub fn shown(path: &str) -> String {
    let mut words = path.split('/');
    let kind = words.next().unwrap_or_default();
    let name = words.collect::<Vec<_>>().join(" ");
    let name = match (kind, &*name) {
        ("mouse", "left" | "right" | "middle" | "back" | "forward") => {
            format!("{name} mouse button")
        }
        ("mouse", "moved") => "mouse".into(),
        ("mouse", "scroll" | "scroll up" | "scroll down") => name.replace("scroll", "mouse wheel"),
        ("keyboard", "left" | "right" | "up" | "down") => format!("arrow {name}"),
        ("gamepad", "left" | "right" | "up" | "down") => format!("d-pad {name}"),
        ("gamepad", "start" | "select") => name,
        _ => name,
    };
    let mut letters = name.chars();
    let first = letters.next().map(char::to_uppercase);
    first.into_iter().flatten().chain(letters).collect()
}
