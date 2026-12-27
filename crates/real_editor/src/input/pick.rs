//! Choosing a control: from a list, or by using it.

use egui::{
    vec2, Align2, Color32, PointerButton, RichText, ScrollArea, Sense, Stroke, StrokeKind, Ui,
};
use real_engine::input::{Change, Input};
use real_engine::names;
use real_engine::prelude::Vec2;
use real_input::{BindingConfig, DeviceKind, InputConfig, ValueKind};
use winit::event::WindowEvent;

use super::{device_icon, device_title, Chosen, InputPage};
use crate::icons;
use crate::theme::*;
use crate::widgets::{self, Tool};

/// How far a stick has to be moved to be meant.
const MEANT: f32 = 0.6;

/// Where a control goes.
#[derive(Debug, Clone, PartialEq)]
pub struct Slot {
    pub map: usize,
    pub action: usize,
    /// Nothing for a new one.
    pub binding: Option<usize>,
    /// Of a composite, such as "up".
    pub part: Option<String>,
}

/// The editor waits for a key.
pub struct Listening {
    slot: Slot,
    input: Input,
    stick: [Vec2; 2],
}

impl Listening {
    pub fn new(slot: Slot) -> Self {
        let mut input = Input::default();
        // From now on it writes down what is pressed.
        input.take_changes();
        Self {
            slot,
            input,
            stick: [Vec2::ZERO; 2],
        }
    }

    /// The control that was used since the last frame.
    fn heard(&mut self) -> Option<String> {
        for change in self.input.take_changes() {
            let found = match change {
                Change::Key(key, true) => {
                    names::key_name(key).map(|name| format!("keyboard/{name}"))
                }
                Change::Pad(_, button, true) => names::pad_name(button).map(|name| match name {
                    "left stick" | "right stick" => format!("gamepad/{name} press"),
                    name => format!("gamepad/{name}"),
                }),
                Change::PadAxis(_, axis, value) => {
                    let name = names::pad_axis_name(axis).unwrap_or_default();
                    let index = name.starts_with("right") as usize;
                    match name.ends_with('x') {
                        true => self.stick[index].x = value,
                        false => self.stick[index].y = value,
                    }
                    let side = ["left", "right"][index];
                    (self.stick[index].length() > MEANT).then(|| format!("gamepad/{side} stick"))
                }
                _ => None,
            };
            if found.is_some() {
                return found;
            }
        }
        None
    }
}

impl InputPage {
    /// Where keys go while somebody chooses one.
    pub fn listening(&mut self) -> Option<&mut Input> {
        self.listening
            .as_mut()
            .map(|listening| &mut listening.input)
    }

    pub fn listen_to(&mut self, event: &WindowEvent) {
        if let (Some(input), WindowEvent::KeyboardInput { .. }) = (self.listening(), event) {
            input.window_event(event);
        }
    }

    /// Whether what goes there has a direction.
    fn wants_way(&self, slot: &Slot) -> bool {
        let action = self
            .config
            .maps
            .get(slot.map)
            .and_then(|map| map.actions.get(slot.action));
        let is_way = |kind| matches!(kind, ValueKind::Vec2 | ValueKind::Vec3);
        slot.part.is_none() && action.is_some_and(|action| is_way(action.value))
    }

    pub(super) fn listen_ui(&mut self, context: &egui::Context) {
        let Some(listening) = &mut self.listening else {
            return;
        };
        let mut heard = listening.heard();
        let slot = listening.slot.clone();
        let action = self
            .config
            .maps
            .get(slot.map)
            .and_then(|map| map.actions.get(slot.action));
        let Some(name) = action.map(|action| action.name.clone()) else {
            self.listening = None;
            return;
        };
        let mut cancel = false;
        egui::Modal::new(egui::Id::unique("listen for a control")).show(context, |ui| {
            ui.set_width(340.0);
            ui.vertical_centered(|ui| {
                let what = match &slot.part {
                    Some(part) => format!("{name}: {part}"),
                    None => name,
                };
                ui.label(RichText::new(what).font(medium(HEADING)));
                ui.add_space(4.0);
                let words = "Press a key, use a gamepad, or click in here with a mouse button.";
                ui.label(RichText::new(words).color(WEAK));
                ui.add_space(8.0);
                let (rect, _) = ui.allocate_exact_size(vec2(316.0, 110.0), Sense::hover());
                let area = ui.interact(rect, ui.scope_id().with("mouse"), Sense::click());
                let line = if area.hovered() { ACCENT } else { LINE };
                ui.painter().rect(
                    rect,
                    RADIUS,
                    INPUT,
                    Stroke::new(1.0, line),
                    StrokeKind::Inside,
                );
                let icon = |x: f32, icon: &str, color: Color32| {
                    let at = rect.center() + vec2(x, 0.0);
                    ui.painter()
                        .text(at, Align2::CENTER_CENTER, icon, solid(38.0), color);
                };
                icon(-80.0, icons::KEYBOARD, PURPLE);
                icon(0.0, icons::GAME_CONTROLLER, GREEN);
                icon(80.0, icons::MOUSE, CYAN);
                if area.hovered() {
                    let buttons = [
                        (PointerButton::Primary, "left"),
                        (PointerButton::Secondary, "right"),
                        (PointerButton::Middle, "middle"),
                        (PointerButton::Extra1, "back"),
                        (PointerButton::Extra2, "forward"),
                    ];
                    let pressed = |button| ui.input(|input| input.pointer.button_pressed(button));
                    let found = buttons.iter().find(|(button, _)| pressed(*button));
                    heard = heard
                        .take()
                        .or(found.map(|(_, name)| format!("mouse/{name}")));
                }
                ui.add_space(8.0);
                cancel = widgets::secondary(ui, icons::X, "Cancel").clicked();
            });
        });
        if let Some(mut control) = heard {
            // A stick that should press something does it in the direction it was moved.
            if control.ends_with("stick") && !self.wants_way(&slot) {
                let stick = self
                    .listening
                    .as_ref()
                    .map(|one| one.stick[control.contains("right") as usize]);
                let way = stick.unwrap_or_default();
                control += match way.x.abs() > way.y.abs() {
                    true if way.x > 0.0 => "/right",
                    true => "/left",
                    false if way.y > 0.0 => "/up",
                    false => "/down",
                };
            }
            self.listening = None;
            self.put(&slot, control);
        } else if cancel {
            self.listening = None;
        }
    }

    /// Puts a control where it belongs.
    pub(super) fn put(&mut self, slot: &Slot, control: String) {
        let groups = schemes_of(&self.config, &control);
        let Some(action) = self
            .config
            .maps
            .get_mut(slot.map)
            .and_then(|map| map.actions.get_mut(slot.action))
        else {
            return;
        };
        let Some(index) = slot.binding else {
            self.add_binding(
                slot.action,
                BindingConfig {
                    control,
                    groups,
                    ..Default::default()
                },
            );
            return;
        };
        let Some(binding) = action.bindings.get_mut(index) else {
            return;
        };
        let device = |control: &str| control.split_once('/').map(|(kind, _)| kind.to_string());
        let before = binding
            .controls()
            .first()
            .and_then(|(_, control)| device(control));
        if before != device(&control) && (slot.part.is_none() || binding.groups.is_empty()) {
            binding.groups = groups;
        }
        match &slot.part {
            Some(part) => _ = binding.parts.insert(part.clone(), control),
            None => binding.control = control,
        }
        self.chosen = Chosen::Binding(slot.action, index);
    }

    /// A button with the control, which opens the list, and one that waits for a key.
    pub(super) fn control_field(
        &mut self,
        ui: &mut Ui,
        slot: &Slot,
        control: &str,
        touch: &[String],
    ) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            let words = match control {
                "" => "Choose…".to_string(),
                control => real_input::shown(control),
            };
            let kind = control
                .split_once('/')
                .map(|(kind, _)| DeviceKind::named(kind));
            let icon = kind.map_or(icons::QUESTION, |kind| device_icon(&kind));
            let width = ui.available_width() - 34.0;
            let words = widgets::line(ui, &words, font(BODY), width - 62.0)
                .text()
                .to_string();
            let hint = if control.is_empty() {
                "Keys and buttons in a list"
            } else {
                control
            };
            let button = Tool::new(icon, hint)
                .text(&words)
                .raised()
                .wide(width)
                .arrow()
                .show(ui);
            egui::Popup::menu(&button)
                .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
                .show(|ui| {
                    if let Some(chosen) = self.controls(ui, touch) {
                        self.pick_search.clear();
                        self.put(slot, chosen);
                        ui.close();
                    }
                });
            if Tool::new(icons::HAND_TAP, "Press the key or button that you want")
                .color(GOOD)
                .show(ui)
                .clicked()
            {
                self.listening = Some(Listening::new(slot.clone()));
            }
        });
    }

    /// All controls that there are.
    fn controls(&mut self, ui: &mut Ui, touch: &[String]) -> Option<String> {
        ui.set_width(270.0);
        widgets::search(ui, &mut self.pick_search, "Search keys and buttons", 262.0);
        let search = self.pick_search.trim().to_lowercase();
        let mut chosen = None;
        let mut any = false;
        ScrollArea::vertical().max_height(320.0).min_scrolled_height(320.0).show(ui, |ui| {
            for kind in DeviceKind::BUILTIN {
                let mut names: Vec<(String, bool)> = Vec::new();
                for control in self.rules.devices().controls(&kind) {
                    names.push((control.name.clone(), !matches!(control.kind, ValueKind::Bool | ValueKind::Number)));
                }
                if kind == DeviceKind::Touch {
                    let own = self.used_controls(&kind).into_iter().chain(touch.iter().cloned());
                    for name in own {
                        if !names.iter().any(|(known, _)| *known == name) {
                            names.push((name, false));
                        }
                    }
                }
                let mut paths = Vec::new();
                for (name, is_way) in names {
                    let path = format!("{}/{name}", kind.name());
                    let sides = ["up", "down", "left", "right"].iter().filter(|_| is_way && !name.contains('/'));
                    let sides: Vec<String> = sides.map(|side| format!("{path}/{side}")).collect();
                    paths.push(path);
                    paths.extend(sides);
                }
                let title = device_title(&kind);
                paths.retain(|path| {
                    let words = format!("{path} {} {title}", real_input::shown(path)).to_lowercase();
                    search.split_whitespace().all(|word| words.contains(word))
                });
                if paths.is_empty() {
                    continue;
                }
                any = true;
                ui.add_space(4.0);
                ui.label(RichText::new(title).font(medium(SMALL)).color(WEAK));
                for path in paths {
                    if widgets::entry_with(ui, device_icon(&kind), GRAY, &real_input::shown(&path), "", true).clicked() {
                        chosen = Some(path);
                    }
                }
            }
            // A button that the game will get, or a device of its own.
            let own = match search.split_once('/') {
                Some((kind, name)) if !kind.is_empty() && !name.is_empty() => search.clone(),
                None if !search.is_empty() => format!("touch/{search}"),
                _ => return,
            };
            ui.add_space(4.0);
            let words = format!("Use \"{own}\"");
            let about = "For a button on the screen with the component TouchControl, or a device that the game reports itself";
            if widgets::entry_with(ui, icons::PLUS_CIRCLE, GOOD, &words, "", true).on_hover_text(about).clicked() {
                chosen = Some(own);
            }
        });
        if !any && search.is_empty() {
            ui.label("No controls");
        }
        chosen
    }
}

/// The schemes that have the device of a control.
pub fn schemes_of(config: &InputConfig, control: &str) -> Vec<String> {
    let kind = DeviceKind::named(control.split('/').next().unwrap_or_default());
    let schemes = config.schemes.iter().filter(|scheme| scheme.has(&kind));
    schemes.map(|scheme| scheme.name.clone()).collect()
}
