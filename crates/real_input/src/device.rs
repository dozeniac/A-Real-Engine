//! Keyboards, mice, gamepads and everything else that a player can use, all alike: a
//! device has controls, and each control has a value.

use std::collections::{HashMap, HashSet};
use std::sync::mpsc::Sender;

use real_engine::prelude::*;
use serde::{Deserialize, Serialize};

use crate::value::{Value, ValueKind};

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(from = "String", into = "String")]
pub enum DeviceKind {
    Keyboard,
    Mouse,
    Gamepad,
    /// A stick or wheel whose buttons nobody knows by name.
    Joystick,
    Touch,
    /// One that a game brings itself.
    Other(String),
}

impl DeviceKind {
    pub const BUILTIN: [Self; 5] = [
        Self::Keyboard,
        Self::Mouse,
        Self::Gamepad,
        Self::Joystick,
        Self::Touch,
    ];

    /// As in the path of a control.
    pub fn name(&self) -> &str {
        match self {
            Self::Keyboard => "keyboard",
            Self::Mouse => "mouse",
            Self::Gamepad => "gamepad",
            Self::Joystick => "joystick",
            Self::Touch => "touch",
            Self::Other(name) => name,
        }
    }

    pub fn named(name: &str) -> Self {
        let name = name.trim().to_lowercase();
        let known = Self::BUILTIN.into_iter().find(|kind| kind.name() == name);
        known.unwrap_or(Self::Other(name))
    }

    /// Whether controls may get names that nobody listed: those that a game puts on the
    /// screen, and those of its own devices.
    fn is_open(&self) -> bool {
        matches!(self, Self::Touch | Self::Other(_))
    }
}

impl From<String> for DeviceKind {
    fn from(name: String) -> Self {
        Self::named(&name)
    }
}

impl From<DeviceKind> for String {
    fn from(kind: DeviceKind) -> Self {
        kind.name().into()
    }
}

/// Stays the same as long as the game runs, also when the device comes back.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct DeviceId(pub u32);

/// A control of a kind of device. All devices of one kind have the same.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ControlId {
    pub(crate) kind: u16,
    pub(crate) index: u16,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Control {
    pub name: String,
    pub kind: ValueKind,
    /// It says how far something moved since the last time, not where it is.
    pub moves: bool,
    /// A place, such as that of the mouse. It never counts as used.
    pub place: bool,
}

impl Control {
    pub fn new(name: &str, kind: ValueKind) -> Self {
        Self {
            name: name.into(),
            kind,
            moves: false,
            place: false,
        }
    }
}

#[derive(Debug)]
struct Layout {
    kind: DeviceKind,
    controls: Vec<Control>,
    by_name: HashMap<String, u16>,
}

#[derive(Debug, Clone)]
pub struct Device {
    pub id: DeviceId,
    pub kind: DeviceKind,
    pub name: String,
    pub connected: bool,
    pub(crate) layout: u16,
    values: Vec<Value>,
    /// Pressed while the mouse was on the interface, so the game never hears of it.
    covered: HashSet<u16>,
    /// When it was used last, counted in uses of all devices. 0 is never.
    pub(crate) used: u64,
}

impl Device {
    pub(crate) fn value(&self, index: u16) -> Value {
        self.values.get(index as usize).copied().unwrap_or_default()
    }

    pub(crate) fn is_covered(&self, index: u16) -> bool {
        self.covered.contains(&index)
    }
}

/// What a device tells. Those from other threads come through a [`Reporter`].
#[derive(Debug, Clone, PartialEq)]
pub enum Report {
    /// A control has this value now.
    Set(DeviceId, ControlId, Value),
    /// The same for a control that is known by its path, such as "wheel/angle". Makes
    /// the device and the control if they are new.
    Named(String, Value),
    Connected(DeviceId),
    Disconnected(DeviceId),
    /// Nothing is held any more.
    Released,
}

/// Lets another thread report what a device does.
#[derive(Debug, Clone)]
pub struct Reporter(pub(crate) Sender<Report>);

impl Reporter {
    pub fn set(&self, path: &str, value: impl Into<Value>) {
        self.send(Report::Named(path.into(), value.into()));
    }

    pub fn send(&self, report: Report) {
        // The game has ended when nobody listens any more.
        let _ = self.0.send(report);
    }
}

/// What a [`Driver`] can use.
pub struct Reading<'a> {
    pub input: &'a mut Input,
    pub window: &'a WindowState,
    pub devices: &'a mut Devices,
    /// Gets what happened since the last time, in order.
    pub reports: &'a mut Vec<Report>,
}

/// Reads one or several devices. Register your own with [`crate::Actions::add_driver`].
pub trait Driver: Send + Sync {
    fn read(&mut self, from: &mut Reading);
}

/// All devices, also those that are not connected any more.
#[derive(Debug, Default)]
pub struct Devices {
    layouts: Vec<Layout>,
    all: Vec<Device>,
    uses: u64,
}

impl Devices {
    pub fn iter(&self) -> impl Iterator<Item = &Device> {
        self.all.iter()
    }

    pub fn get(&self, id: DeviceId) -> Option<&Device> {
        self.all.iter().find(|device| device.id == id)
    }

    fn get_mut(&mut self, id: DeviceId) -> Option<&mut Device> {
        self.all.iter_mut().find(|device| device.id == id)
    }

    fn layout(&mut self, kind: &DeviceKind) -> u16 {
        let known = self.layouts.iter().position(|layout| layout.kind == *kind);
        let index = known.unwrap_or_else(|| {
            self.layouts.push(Layout {
                kind: kind.clone(),
                controls: Vec::new(),
                by_name: HashMap::new(),
            });
            self.layouts.len() - 1
        });
        index as u16
    }

    /// Says which controls a kind of device has. One that is known stays as it is.
    pub fn add_control(&mut self, kind: &DeviceKind, control: Control) -> ControlId {
        let kind = self.layout(kind);
        let layout = &mut self.layouts[kind as usize];
        if let Some(index) = layout.by_name.get(&control.name) {
            return ControlId {
                kind,
                index: *index,
            };
        }
        let index = layout.controls.len() as u16;
        layout.by_name.insert(control.name.clone(), index);
        layout.controls.push(control);
        ControlId { kind, index }
    }

    /// The control with this name. Devices of the game itself get it if it is new.
    pub fn find(&mut self, kind: &DeviceKind, name: &str) -> Result<ControlId, String> {
        let layout = self.layout(kind);
        let known = self.layouts[layout as usize].by_name.get(name);
        if let Some(index) = known {
            return Ok(ControlId {
                kind: layout,
                index: *index,
            });
        }
        if kind.is_open() && !name.is_empty() {
            return Ok(self.add_control(kind, Control::new(name, ValueKind::Number)));
        }
        Err(format!("the {} has no control `{name}`", kind.name()))
    }

    pub fn control(&self, id: ControlId) -> &Control {
        &self.layouts[id.kind as usize].controls[id.index as usize]
    }

    pub fn kind(&self, id: ControlId) -> &DeviceKind {
        &self.layouts[id.kind as usize].kind
    }

    /// Everything that a kind of device has.
    pub fn controls(&self, kind: &DeviceKind) -> &[Control] {
        let layout = self.layouts.iter().find(|layout| layout.kind == *kind);
        layout.map_or(&[], |layout| &layout.controls)
    }

    /// Controls of one device with their values, for tools.
    pub fn values(&self, device: DeviceId) -> Vec<(&Control, Value)> {
        let Some(device) = self.get(device) else {
            return Vec::new();
        };
        let controls = &self.layouts[device.layout as usize].controls;
        let controls = controls.iter().enumerate();
        controls
            .map(|(index, control)| (control, device.value(index as u16).to(control.kind)))
            .collect()
    }

    /// A new device, which is connected once a [`Report::Connected`] says so.
    pub fn add(&mut self, kind: DeviceKind, name: &str) -> DeviceId {
        let id = DeviceId(self.all.len() as u32 + 1);
        let layout = self.layout(&kind);
        self.all.push(Device {
            id,
            kind,
            name: name.into(),
            connected: false,
            layout,
            values: Vec::new(),
            covered: HashSet::new(),
            used: 0,
        });
        id
    }

    /// Finds or makes the one device of this kind.
    pub fn only(&mut self, kind: &DeviceKind) -> DeviceId {
        let known = self.all.iter().find(|device| device.kind == *kind);
        match known {
            Some(device) => device.id,
            None => self.add(kind.clone(), kind.name()),
        }
    }

    pub(crate) fn rename(&mut self, id: DeviceId, name: &str) {
        if let Some(device) = self.get_mut(id).filter(|_| !name.is_empty()) {
            device.name = name.into();
        }
    }

    /// Says whether that is something new.
    pub(crate) fn connect(&mut self, id: DeviceId, connected: bool) -> bool {
        let Some(device) = self.get_mut(id) else {
            return false;
        };
        device.values.clear();
        device.covered.clear();
        std::mem::replace(&mut device.connected, connected) != connected
    }

    pub(crate) fn release(&mut self) {
        for device in &mut self.all {
            device.values.clear();
            device.covered.clear();
        }
    }

    pub(crate) fn set(&mut self, id: DeviceId, control: ControlId, value: Value, covered: bool) {
        let open = self.kind(control).is_open();
        let known = &mut self.layouts[control.kind as usize].controls[control.index as usize];
        if open && known.kind != value.kind() {
            known.kind = value.kind();
        }
        let (moves, place) = (known.moves, known.place);
        // A small move of the mouse can come from the table.
        let enough = if moves { 3.0 } else { 0.3 };
        let used = !place && value.amount() > enough;
        self.uses += used as u64;
        let uses = self.uses;
        let Some(device) = self.get_mut(id) else {
            return;
        };
        let index = control.index as usize;
        if device.values.len() <= index {
            device.values.resize(index + 1, Value::default());
        }
        let before = device.values[index];
        device.values[index] = match moves {
            true => value.map(|now| now + before.vec3()),
            false => value,
        };
        if used {
            device.used = uses;
        }
        if value.amount() == 0.0 {
            device.covered.remove(&control.index);
        } else if covered && before.amount() == 0.0 {
            device.covered.insert(control.index);
        }
    }

    /// Movements count once.
    pub(crate) fn forget_moves(&mut self) {
        for device in &mut self.all {
            let controls = &self.layouts[device.layout as usize].controls;
            for (index, value) in device.values.iter_mut().enumerate() {
                if controls[index].moves && value.amount() != 0.0 {
                    *value = Value::none(value.kind());
                    device.covered.remove(&(index as u16));
                }
            }
        }
    }
}
