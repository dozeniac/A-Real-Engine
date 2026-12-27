//! Keyboard, mouse, gamepads and touch, as the window reports them.

use std::collections::HashMap;

use real_engine::input::Change;
use real_engine::names;
use real_engine::prelude::*;

use crate::device::{Control, ControlId, DeviceId, DeviceKind, Devices, Driver, Reading, Report};
use crate::value::{Value, ValueKind};

/// How far a finger moves is told for a picture whose shorter side has so many units,
/// as for the interface.
const UNITS: f32 = 720.0;

struct MouseControls {
    moved: ControlId,
    scroll: ControlId,
    position: ControlId,
}

struct TouchControls {
    press: ControlId,
    drag: ControlId,
    position: ControlId,
}

struct Sticks {
    left: ControlId,
    right: ControlId,
    pad: ControlId,
}

/// What a gamepad did last. Its sticks report one axis at a time.
#[derive(Default)]
struct Pad {
    id: Option<DeviceId>,
    left: Vec2,
    right: Vec2,
    held: Vec<GamepadButton>,
}

pub(crate) struct Window {
    keyboard: DeviceId,
    mouse: DeviceId,
    touch: DeviceId,
    keys: HashMap<KeyCode, ControlId>,
    buttons: HashMap<MouseButton, ControlId>,
    mouse_moves: MouseControls,
    touches: TouchControls,
    pad_buttons: [HashMap<GamepadButton, ControlId>; 2],
    sticks: [Sticks; 2],
    pads: HashMap<u32, Pad>,
    started: bool,
    cursor: Vec2,
    pressed: bool,
}

fn moves(name: &str) -> Control {
    Control {
        moves: true,
        ..Control::new(name, ValueKind::Vec2)
    }
}

fn place(name: &str) -> Control {
    Control {
        place: true,
        ..Control::new(name, ValueKind::Vec2)
    }
}

/// The name of a gamepad's button in a path. Scripts call pressing a stick like the stick.
fn button_name(name: &str) -> String {
    match name {
        "left stick" | "right stick" => format!("{name} press"),
        _ => name.into(),
    }
}

impl Window {
    pub fn new(devices: &mut Devices) -> Self {
        let [keyboard, mouse, touch] = [DeviceKind::Keyboard, DeviceKind::Mouse, DeviceKind::Touch];
        let mut add = |kind: &DeviceKind, control: Control| devices.add_control(kind, control);
        let bool = |name: &str| Control::new(name, ValueKind::Bool);
        let keys = names::KEYS.iter().filter_map(|name| {
            let key = names::key(name).ok()?;
            Some((key, add(&keyboard, bool(name))))
        });
        let keys = keys.collect();
        let buttons = names::MOUSE_BUTTONS.iter().filter_map(|name| {
            let button = names::mouse(name).ok()?;
            Some((button, add(&mouse, bool(name))))
        });
        let buttons = buttons.collect();
        let mouse_moves = MouseControls {
            moved: add(&mouse, moves("moved")),
            scroll: add(&mouse, moves("scroll")),
            position: add(&mouse, place("position")),
        };
        let touches = TouchControls {
            press: add(&touch, bool("press")),
            drag: add(&touch, moves("drag")),
            position: add(&touch, place("position")),
        };
        let mut pad = |kind: DeviceKind| {
            let vec2 = |name| Control::new(name, ValueKind::Vec2);
            let sticks = Sticks {
                left: add(&kind, vec2("left stick")),
                right: add(&kind, vec2("right stick")),
                pad: add(&kind, vec2("d-pad")),
            };
            let buttons = names::PAD_BUTTONS.iter().filter_map(|name| {
                let button = names::pad(name).ok()?;
                let analog = name.ends_with("trigger");
                let kind_of = if analog {
                    ValueKind::Number
                } else {
                    ValueKind::Bool
                };
                Some((
                    button,
                    add(&kind, Control::new(&button_name(name), kind_of)),
                ))
            });
            (buttons.collect::<HashMap<_, _>>(), sticks)
        };
        let (gamepad, joystick) = (pad(DeviceKind::Gamepad), pad(DeviceKind::Joystick));
        Self {
            keys,
            buttons,
            mouse_moves,
            touches,
            pad_buttons: [gamepad.0, joystick.0],
            sticks: [gamepad.1, joystick.1],
            keyboard: devices.only(&keyboard),
            mouse: devices.only(&mouse),
            touch: devices.only(&touch),
            pads: HashMap::new(),
            started: false,
            cursor: Vec2::ZERO,
            pressed: false,
        }
    }

    fn pad(&mut self, number: u32, name: &str, from: &mut Reading) -> (DeviceId, usize) {
        let pad = self.pads.entry(number).or_default();
        let id = *pad.id.get_or_insert_with(|| {
            // Sticks and wheels have nothing better than a number for their buttons.
            let words = name.to_lowercase();
            let is_stick = ["joystick", "wheel", "flight", "throttle"]
                .iter()
                .any(|word| words.contains(word));
            let kind = if is_stick {
                DeviceKind::Joystick
            } else {
                DeviceKind::Gamepad
            };
            let name = if name.is_empty() { "gamepad" } else { name };
            from.devices.add(kind, name)
        });
        let device = from.devices.get(id);
        if device.is_some_and(|device| !device.connected) {
            from.reports.push(Report::Connected(id));
        }
        let is_stick = device.is_some_and(|device| device.kind == DeviceKind::Joystick);
        (id, is_stick as usize)
    }

    fn change(&mut self, change: Change, from: &mut Reading) {
        match change {
            Change::Key(key, down) => {
                if let Some(control) = self.keys.get(&key) {
                    from.reports
                        .push(Report::Set(self.keyboard, *control, down.into()));
                }
            }
            Change::Mouse(button, down) => {
                if let Some(control) = self.buttons.get(&button) {
                    from.reports
                        .push(Report::Set(self.mouse, *control, down.into()));
                }
            }
            Change::PadJoined(number, name) => {
                let (id, _) = self.pad(number, &name, from);
                from.devices.rename(id, &name);
            }
            Change::PadLeft(number) => {
                if let Some(pad) = self.pads.get_mut(&number) {
                    (pad.left, pad.right) = (Vec2::ZERO, Vec2::ZERO);
                    pad.held.clear();
                    from.reports.extend(pad.id.map(Report::Disconnected));
                }
            }
            Change::Pad(number, button, down) => {
                let (id, kind) = self.pad(number, "", from);
                if let Some(control) = self.pad_buttons[kind].get(&button) {
                    let value = f32::from(down);
                    let kind = from.devices.control(*control).kind;
                    from.reports
                        .push(Report::Set(id, *control, Value::from(value).to(kind)));
                }
                let Some(pad) = self.pads.get_mut(&number) else {
                    return;
                };
                pad.held.retain(|held| *held != button);
                if down {
                    pad.held.push(button);
                }
                let on = |button| pad.held.contains(&button) as i32 as f32;
                use GamepadButton::{DPadDown, DPadLeft, DPadRight, DPadUp};
                if [DPadDown, DPadLeft, DPadRight, DPadUp].contains(&button) {
                    let way = Vec2::new(on(DPadRight) - on(DPadLeft), on(DPadUp) - on(DPadDown));
                    let way = way.clamp_length_max(1.0);
                    from.reports
                        .push(Report::Set(id, self.sticks[kind].pad, way.into()));
                }
            }
            Change::PadPressure(number, button, amount) => {
                let (id, kind) = self.pad(number, "", from);
                let control = self.pad_buttons[kind].get(&button);
                let control = control
                    .filter(|control| from.devices.control(**control).kind == ValueKind::Number);
                if let Some(control) = control {
                    from.reports.push(Report::Set(id, *control, amount.into()));
                }
            }
            Change::PadAxis(number, axis, value) => {
                let (id, kind) = self.pad(number, "", from);
                let Some(pad) = self.pads.get_mut(&number) else {
                    return;
                };
                let sticks = &self.sticks[kind];
                let (way, control) = match axis {
                    GamepadAxis::LeftStickX | GamepadAxis::LeftStickY => {
                        (&mut pad.left, sticks.left)
                    }
                    GamepadAxis::RightStickX | GamepadAxis::RightStickY => {
                        (&mut pad.right, sticks.right)
                    }
                    _ => return,
                };
                match axis {
                    GamepadAxis::LeftStickX | GamepadAxis::RightStickX => way.x = value,
                    _ => way.y = value,
                }
                from.reports.push(Report::Set(id, control, (*way).into()));
            }
            Change::AllReleased => {
                for pad in self.pads.values_mut() {
                    (pad.left, pad.right) = (Vec2::ZERO, Vec2::ZERO);
                    pad.held.clear();
                }
                from.reports.push(Report::Released);
            }
        }
    }

    fn touch(&mut self, from: &mut Reading) {
        let input = &*from.input;
        let connected = from
            .devices
            .get(self.touch)
            .is_some_and(|device| device.connected);
        if !connected && (input.touch || input.touch_device) {
            from.reports.push(Report::Connected(self.touch));
        }
        // The interface first gets the chance to take a new finger.
        let free = input
            .fingers()
            .iter()
            .find(|finger| !finger.taken && !finger.began);
        let pressed = free.is_some_and(|finger| !finger.lifted);
        if pressed != self.pressed {
            self.pressed = pressed;
            from.reports
                .push(Report::Set(self.touch, self.touches.press, pressed.into()));
        }
        if let Some(finger) = free {
            let units = UNITS / from.window.width.min(from.window.height).max(1) as f32;
            let moved = Vec2::new(finger.moved.x, -finger.moved.y) * units;
            from.reports.push(Report::Set(
                self.touch,
                self.touches.position,
                finger.at.into(),
            ));
            if moved != Vec2::ZERO {
                from.reports
                    .push(Report::Set(self.touch, self.touches.drag, moved.into()));
            }
        }
    }
}

impl Driver for Window {
    fn read(&mut self, from: &mut Reading) {
        if !std::mem::replace(&mut self.started, true) && !from.input.touch_device {
            from.reports.push(Report::Connected(self.keyboard));
            from.reports.push(Report::Connected(self.mouse));
        }
        for change in from.input.take_changes() {
            // A phone may get a keyboard later.
            let used = match change {
                Change::Key(..) => Some(self.keyboard),
                Change::Mouse(..) => Some(self.mouse),
                _ => None,
            };
            let device = used.and_then(|id| from.devices.get(id));
            if let Some(device) = device.filter(|device| !device.connected) {
                if !from.reports.contains(&Report::Connected(device.id)) {
                    from.reports.push(Report::Connected(device.id));
                }
            }
            self.change(change, from);
        }
        self.touch(from);
        let input = &*from.input;
        // Up is up, as for sticks.
        let up = Vec2::new(1.0, -1.0);
        let is_finger = !input.fingers().is_empty();
        if input.mouse_delta != Vec2::ZERO && !is_finger {
            let moved = (input.mouse_delta * up).into();
            from.reports
                .push(Report::Set(self.mouse, self.mouse_moves.moved, moved));
        }
        if input.scroll != Vec2::ZERO {
            from.reports.push(Report::Set(
                self.mouse,
                self.mouse_moves.scroll,
                input.scroll.into(),
            ));
        }
        if input.cursor != self.cursor && !input.touch {
            self.cursor = input.cursor;
            from.reports.push(Report::Set(
                self.mouse,
                self.mouse_moves.position,
                input.cursor.into(),
            ));
        }
    }
}
