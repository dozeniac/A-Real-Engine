//! What the rest of a game hears about.

use std::sync::Arc;

use crate::device::DeviceId;
use crate::value::Value;

/// Every `Started` is followed by exactly one `Canceled`. In between, an action may be
/// performed never, once or often.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Phase {
    /// The player began to use it.
    Started,
    /// It did what it is for: a button was pressed, held long enough, or a value changed.
    Performed,
    /// It is over.
    Canceled,
}

impl Phase {
    pub fn name(self) -> &'static str {
        match self {
            Self::Started => "started",
            Self::Performed => "performed",
            Self::Canceled => "canceled",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ActionEvent {
    /// 1 is the first player.
    pub player: u32,
    /// "Player/Jump"
    pub path: Arc<str>,
    /// "Jump"
    pub action: Arc<str>,
    pub phase: Phase,
    pub value: Value,
}

/// How waiting for a new control ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Bound,
    /// Another action has this control, and that is not allowed.
    Refused,
    Canceled,
    TimedOut,
}

impl Outcome {
    pub fn name(self) -> &'static str {
        match self {
            Self::Bound => "bound",
            Self::Refused => "refused",
            Self::Canceled => "canceled",
            Self::TimedOut => "timed out",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Rebound {
    pub player: u32,
    pub action: Arc<str>,
    pub outcome: Outcome,
    /// The control that was chosen, such as "keyboard/f".
    pub control: String,
    /// Other actions that use it, as "Player/Jump".
    pub conflicts: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum InputEvent {
    Action(ActionEvent),
    Connected(DeviceId),
    Disconnected(DeviceId),
    PlayerJoined(u32),
    PlayerLeft(u32),
    /// A device of this player is gone.
    DeviceLost(u32, DeviceId),
    /// The device is back, or another one of its kind took its place.
    DeviceFound(u32, DeviceId),
    /// The player uses other devices now, such as a gamepad instead of the keyboard.
    SchemeChanged(u32, String),
    MapChanged(u32, Arc<str>, bool),
    Rebound(Rebound),
}
