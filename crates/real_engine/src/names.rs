//! What keys and buttons are called in scripts and in files.

use crate::input::{GamepadAxis, GamepadButton, KeyCode, MouseButton};

macro_rules! names {
    ($function:ident, $back:ident, $list:ident, $type:ident, $what:literal, [$($name:literal $value:ident),* $(,)?]) => {
        pub const $list: &[&str] = &[$($name),*];

        #[doc = concat!("The ", $what, " with this name.")]
        pub fn $function(name: &str) -> Result<$type, String> {
            Ok(match name.to_ascii_lowercase().as_str() {
                $($name => $type::$value,)*
                _ => return Err(format!(concat!("there is no ", $what, " named `{}`"), name)),
            })
        }

        #[doc = concat!("The name of a ", $what, ", if it has one.")]
        pub fn $back(value: $type) -> Option<&'static str> {
            match value {
                $($type::$value => Some($name),)*
                _ => None,
            }
        }
    };
}

names!(key, key_name, KEYS, KeyCode, "key", [
    "a" KeyA, "b" KeyB, "c" KeyC, "d" KeyD, "e" KeyE, "f" KeyF, "g" KeyG, "h" KeyH,
    "i" KeyI, "j" KeyJ, "k" KeyK, "l" KeyL, "m" KeyM, "n" KeyN, "o" KeyO, "p" KeyP,
    "q" KeyQ, "r" KeyR, "s" KeyS, "t" KeyT, "u" KeyU, "v" KeyV, "w" KeyW, "x" KeyX,
    "y" KeyY, "z" KeyZ, "0" Digit0, "1" Digit1, "2" Digit2, "3" Digit3, "4" Digit4,
    "5" Digit5, "6" Digit6, "7" Digit7, "8" Digit8, "9" Digit9, "left" ArrowLeft,
    "right" ArrowRight, "up" ArrowUp, "down" ArrowDown, "space" Space, "enter" Enter,
    "escape" Escape, "tab" Tab, "backspace" Backspace, "delete" Delete, "insert" Insert,
    "home" Home, "end" End, "page up" PageUp, "page down" PageDown, "shift" ShiftLeft,
    "right shift" ShiftRight, "ctrl" ControlLeft, "right ctrl" ControlRight,
    "alt" AltLeft, "right alt" AltRight, "minus" Minus, "equal" Equal, "comma" Comma,
    "period" Period, "slash" Slash, "f1" F1, "f2" F2, "f3" F3, "f4" F4, "f5" F5, "f6" F6,
    "f7" F7, "f8" F8, "f9" F9, "f10" F10, "f11" F11, "f12" F12,
]);

names!(mouse, mouse_name, MOUSE_BUTTONS, MouseButton, "mouse button", [
    "left" Left, "right" Right, "middle" Middle, "back" Back, "forward" Forward,
]);

names!(pad, pad_name, PAD_BUTTONS, GamepadButton, "gamepad button", [
    "a" South, "b" East, "x" West, "y" North, "left bumper" LeftTrigger,
    "right bumper" RightTrigger, "left trigger" LeftTrigger2,
    "right trigger" RightTrigger2, "left stick" LeftThumb, "right stick" RightThumb,
    "start" Start, "select" Select, "up" DPadUp, "down" DPadDown, "left" DPadLeft,
    "right" DPadRight,
]);

names!(pad_axis, pad_axis_name, PAD_AXES, GamepadAxis, "gamepad axis", [
    "left x" LeftStickX, "left y" LeftStickY, "right x" RightStickX, "right y" RightStickY,
]);
