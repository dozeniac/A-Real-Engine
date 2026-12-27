//! The details of what is chosen: a map, an action, one of its keys or a control scheme.

use egui::{DragValue, RichText, ScrollArea, TextEdit, Ui};
use real_input::{ActionKind, Context, DeviceKind, UpdateMode, ValueKind};

use super::list::{cap_words, composite, kind_icon};
use super::pick::Slot;
use super::{device_icon, device_title, steps, value_name, Chosen, InputPage};
use crate::icons;
use crate::inspector::{grid, name};
use crate::theme::*;
use crate::widgets::{self, Tool};

/// A name that counts once it is finished, as others refer to it.
fn name_field(
    ui: &mut Ui,
    id: egui::Id,
    now: &str,
    is_free: impl Fn(&str) -> bool,
) -> Option<String> {
    let draft = ui.data(|data| data.get_temp::<String>(id));
    let mut text = draft.clone().unwrap_or_else(|| now.into());
    let response = ui.add(
        TextEdit::singleline(&mut text)
            .id(id.with("field"))
            .desired_width(f32::INFINITY),
    );
    let wanted = text.trim().to_string();
    let problem = match () {
        () if wanted.is_empty() => Some("It needs a name"),
        () if wanted.contains('/') => Some("A name cannot contain /"),
        () if !wanted.eq_ignore_ascii_case(now) && !is_free(&wanted) => {
            Some("Another one has this name")
        }
        () => None,
    };
    if response.has_focus() {
        ui.data_mut(|data| data.insert_temp(id, text));
        if let Some(problem) = problem {
            let line = egui::Stroke::new(1.5, ERROR);
            ui.painter()
                .rect_stroke(response.rect, CORNER, line, egui::StrokeKind::Outside);
            response.show_tooltip_text(problem);
        }
        return None;
    }
    draft?;
    ui.data_mut(|data| data.remove::<String>(id));
    (problem.is_none() && wanted != now).then_some(wanted)
}

/// A few words of which one is chosen.
fn words<T: PartialEq + Copy>(ui: &mut Ui, id: &str, now: &mut T, all: &[(T, &str, &str)]) {
    let shown = all
        .iter()
        .find(|(one, ..)| one == now)
        .map_or("", |(_, name, _)| name);
    let combo = widgets::combo(id)
        .selected_text(shown)
        .truncate()
        .width(ui.available_width());
    combo.show_ui(ui, |ui| {
        for (one, name, about) in all {
            ui.selectable_value(now, *one, *name).on_hover_text(*about);
        }
    });
}

/// What to do with the thing whose title this is.
#[derive(Clone, Copy, PartialEq)]
enum Order {
    Up,
    Down,
    Copy,
    Remove,
}

fn title(
    ui: &mut Ui,
    icon: &str,
    color: egui::Color32,
    text: &str,
    orders: &[Order],
) -> Option<Order> {
    let mut wanted = None;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        widgets::badge(ui, icon, color, 28.0);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            for order in orders.iter().rev() {
                let (icon, hint) = match order {
                    Order::Up => (icons::ARROW_UP, "Move up"),
                    Order::Down => (icons::ARROW_DOWN, "Move down"),
                    Order::Copy => (icons::COPY, "Duplicate"),
                    Order::Remove => (icons::TRASH, "Remove"),
                };
                if Tool::new(icon, hint).color(WEAK).slim().show(ui).clicked() {
                    wanted = Some(*order);
                }
            }
            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                ui.add(egui::Label::new(RichText::new(text).font(medium(HEADING))).truncate());
            });
        });
    });
    ui.add_space(6.0);
    wanted
}

/// Moves, copies or removes one of a list. Returns where to look then.
fn arrange<T: Clone>(
    all: &mut Vec<T>,
    index: usize,
    order: Order,
    rename: impl Fn(&mut T, &[T]),
) -> Option<usize> {
    match order {
        Order::Up if index > 0 => {
            all.swap(index, index - 1);
            Some(index - 1)
        }
        Order::Down if index + 1 < all.len() => {
            all.swap(index, index + 1);
            Some(index + 1)
        }
        Order::Copy => {
            let mut copy = all[index].clone();
            rename(&mut copy, all);
            all.insert(index + 1, copy);
            Some(index + 1)
        }
        Order::Remove => {
            all.remove(index);
            None
        }
        _ => Some(index),
    }
}

const ALL_ORDERS: [Order; 4] = [Order::Up, Order::Down, Order::Copy, Order::Remove];

impl InputPage {
    pub(super) fn details(&mut self, ui: &mut Ui, touch: &[String], narrow: bool) {
        ScrollArea::vertical()
            .id_salt(("input details", self.chosen_key()))
            .auto_shrink(false)
            .show(ui, |ui| {
                egui::Frame::new().inner_margin(12).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    wells(ui);
                    if narrow
                        && Tool::new(icons::ARROW_LEFT, "Back to the actions")
                            .text("Actions")
                            .show(ui)
                            .clicked()
                    {
                        self.in_details = false;
                    }
                    match self.chosen {
                        Chosen::Map => self.map_details(ui),
                        Chosen::Scheme(index) => self.scheme_details(ui, index),
                        Chosen::Action(index) => self.action_details(ui, index),
                        Chosen::Binding(action, index) => {
                            self.binding_details(ui, action, index, touch)
                        }
                    }
                });
            });
    }

    fn chosen_key(&self) -> (usize, usize, usize) {
        match self.chosen {
            Chosen::Map => (0, self.map, 0),
            Chosen::Scheme(index) => (1, index, 0),
            Chosen::Action(index) => (2, self.map, index),
            Chosen::Binding(action, index) => (3, action, index),
        }
    }

    fn map_details(&mut self, ui: &mut Ui) {
        let index = self.map;
        if let Some(map) = self.config.maps.get(index) {
            let order = title(ui, icons::STACK, PURPLE, &map.name.clone(), &ALL_ORDERS);
            let taken: Vec<String> = self
                .config
                .maps
                .iter()
                .map(|map| map.name.to_lowercase())
                .collect();
            let map = &mut self.config.maps[index];
            grid(ui, "input map", |ui| {
                name(ui, "Name");
                let id = egui::Id::unique(("map name", &map.id));
                if let Some(new) = name_field(ui, id, &map.name, |name| {
                    !taken.contains(&name.to_lowercase())
                }) {
                    map.name = new;
                }
                ui.end_row();
                name(ui, "Context").on_hover_text("When its actions can be used");
                words(ui, "map context", &mut map.context, &[
                    (Context::Game, "In the game", "Rests while a window of the interface is open"),
                    (Context::Interface, "In menus", "Moves through windows and buttons with its actions Navigate, Submit, Cancel, Scroll, Next tab and Previous tab"),
                    (Context::Always, "Always", "In the game and in menus, such as a key for pictures"),
                ]);
                ui.end_row();
                name(ui, "On at the start")
                    .on_hover_text("Otherwise a script turns it on: actions.enable");
                widgets::check(ui, &mut map.enabled);
                ui.end_row();
                name(ui, "Priority")
                    .on_hover_text("Maps with a larger number get their keys first");
                ui.add(
                    DragValue::new(&mut map.priority)
                        .speed(0.1)
                        .range(-100..=100),
                );
                ui.end_row();
                name(ui, "Consumes input")
                    .on_hover_text("Keys in use here do nothing in maps with a smaller priority");
                widgets::check(ui, &mut map.takes);
                ui.end_row();
            });
            if let Some(order) = order {
                let next = arrange(&mut self.config.maps, index, order, |copy, all| {
                    copy.name = super::free_name(&copy.name, |name| {
                        all.iter().any(|map| map.name.eq_ignore_ascii_case(name))
                    });
                    copy.id.clear();
                    for action in &mut copy.actions {
                        action.id.clear();
                        action
                            .bindings
                            .iter_mut()
                            .for_each(|binding| binding.id.clear());
                    }
                });
                self.config.fill_ids();
                self.map = next.unwrap_or(index.saturating_sub(1));
            }
            ui.add_space(14.0);
        }
        ui.label(RichText::new("All maps").font(medium(BODY)));
        ui.add_space(2.0);
        grid(ui, "input file", |ui| {
            name(ui, "Updates").on_hover_text("When keys become actions");
            words(
                ui,
                "update mode",
                &mut self.config.update,
                &[
                    (
                        UpdateMode::Frame,
                        "Each frame",
                        "Once for each frame. Best for most games",
                    ),
                    (
                        UpdateMode::Fixed,
                        "Each fixed step",
                        "For games whose rules all run in fixed_update",
                    ),
                    (
                        UpdateMode::Events,
                        "Each change",
                        "After every change of a key, so that two quick presses never become one",
                    ),
                ],
            );
            ui.end_row();
            name(ui, "Share devices").on_hover_text(
                "Two players may use one keyboard, each with a control scheme of their own",
            );
            widgets::check(ui, &mut self.config.share_devices);
            ui.end_row();
        });
    }

    fn scheme_details(&mut self, ui: &mut Ui, index: usize) {
        let scheme = &self.config.schemes[index];
        let icon = scheme.needs.first().map_or(icons::QUESTION, device_icon);
        let order = title(ui, icon, CYAN, &scheme.name.clone(), &ALL_ORDERS);
        let taken: Vec<String> = self
            .config
            .schemes
            .iter()
            .map(|one| one.name.to_lowercase())
            .collect();
        let before = scheme.name.clone();
        let mut renamed = None;
        grid(ui, "input scheme", |ui| {
            name(ui, "Name");
            let id = egui::Id::unique(("scheme name", &scheme.id));
            renamed = name_field(ui, id, &before, |name| {
                !taken.contains(&name.to_lowercase())
            });
            ui.end_row();
        });
        if let Some(new) = renamed {
            let bindings = self
                .config
                .maps
                .iter_mut()
                .flat_map(|map| &mut map.actions)
                .flat_map(|action| &mut action.bindings);
            for group in bindings.flat_map(|binding| &mut binding.groups) {
                if group.eq_ignore_ascii_case(&before) {
                    *group = new.clone();
                }
            }
            self.config.schemes[index].name = new;
        }
        ui.add_space(6.0);
        ui.label(RichText::new("Devices").font(medium(BODY)));
        ui.label(
            RichText::new(
                "The game changes to this scheme by itself when the player uses one of them.",
            )
            .color(WEAK),
        );
        ui.add_space(4.0);
        let scheme = &mut self.config.schemes[index];
        grid(ui, "scheme devices", |ui| {
            for kind in DeviceKind::BUILTIN {
                name(ui, device_title(&kind));
                let mut now = match () {
                    () if scheme.needs.contains(&kind) => 2,
                    () if scheme.may.contains(&kind) => 1,
                    () => 0,
                };
                let was = now;
                words(
                    ui,
                    &format!("device {}", kind.name()),
                    &mut now,
                    &[
                        (2, "Needed", "Without it, the scheme cannot be used"),
                        (
                            1,
                            "Used if there",
                            "Belongs to it, but it also works without",
                        ),
                        (0, "No", "Does not belong to it"),
                    ],
                );
                if now != was {
                    scheme.needs.retain(|one| *one != kind);
                    scheme.may.retain(|one| *one != kind);
                    match now {
                        2 => scheme.needs.push(kind.clone()),
                        1 => scheme.may.push(kind.clone()),
                        _ => {}
                    }
                }
                ui.end_row();
            }
        });
        if let Some(order) = order {
            let next = arrange(&mut self.config.schemes, index, order, |copy, all| {
                copy.name = super::free_name(&copy.name, |name| {
                    all.iter().any(|one| one.name.eq_ignore_ascii_case(name))
                });
                copy.id.clear();
            });
            self.config.fill_ids();
            self.chosen = next.map_or(Chosen::Map, Chosen::Scheme);
            if order == Order::Remove {
                let bindings = self
                    .config
                    .maps
                    .iter_mut()
                    .flat_map(|map| &mut map.actions)
                    .flat_map(|action| &mut action.bindings);
                bindings.for_each(|binding| {
                    binding
                        .groups
                        .retain(|group| !group.eq_ignore_ascii_case(&before))
                });
            }
        }
    }

    fn action_details(&mut self, ui: &mut Ui, index: usize) {
        let map = &mut self.config.maps[self.map];
        let taken: Vec<String> = map
            .actions
            .iter()
            .map(|one| one.name.to_lowercase())
            .collect();
        let action = &mut map.actions[index];
        let (icon, color) = kind_icon(action);
        let order = title(ui, icon, color, &action.name.clone(), &ALL_ORDERS);
        let key = egui::Id::unique(("action", &action.id));
        grid(ui, "input action", |ui| {
            name(ui, "Name").on_hover_text("Scripts ask for it by this name");
            if let Some(new) = name_field(ui, key.with("name"), &action.name, |name| {
                !taken.contains(&name.to_lowercase())
            }) {
                action.name = new;
            }
            ui.end_row();
            name(ui, "About");
            let field = TextEdit::singleline(&mut action.description)
                .hint_text("What the player does with it");
            ui.add(field.desired_width(f32::INFINITY));
            ui.end_row();
            name(ui, "Kind");
            let before = action.kind;
            words(ui, "action kind", &mut action.kind, &[
                (ActionKind::Button, "Button", "Pressed or not, such as jumping"),
                (ActionKind::Value, "Value", "Follows the control, such as walking. The one that is moved furthest counts"),
                (ActionKind::PassThrough, "Every change", "Tells each change of every control, without choosing one"),
            ]);
            if before == ActionKind::Button
                && action.kind == ActionKind::Value
                && action.value == ValueKind::Bool
            {
                action.value = ValueKind::Vec2;
            } else if action.kind == ActionKind::Button {
                action.value = ValueKind::Bool;
            }
            ui.end_row();
            if action.kind != ActionKind::Button {
                name(ui, "Gives");
                let kinds = [
                    ValueKind::Bool,
                    ValueKind::Number,
                    ValueKind::Vec2,
                    ValueKind::Vec3,
                ];
                let kinds = kinds.map(|kind| (kind, value_name(kind), ""));
                words(ui, "action value", &mut action.value, &kinds);
                ui.end_row();
            }
            name(ui, "On at the start")
                .on_hover_text("Otherwise a script turns it on: actions.enable_action");
            widgets::check(ui, &mut action.enabled);
            ui.end_row();
        });
        let kinds = self.rules.known_kinds();
        steps::list(
            ui,
            key.with("interactions"),
            "Interactions",
            "When a press counts: at once, after holding, or after tapping. Without any, at once",
            &mut action.interactions,
            &kinds.interactions,
        );
        steps::list(
            ui,
            key.with("processors"),
            "Processors",
            "Changes the value for all keys of this action, such as turning it around",
            &mut action.processors,
            &kinds.processors,
        );
        ui.add_space(12.0);
        let (code, vector) = (action.name.clone(), action.kind != ActionKind::Button);
        let code = match (vector, action.value) {
            (true, ValueKind::Vec2 | ValueKind::Vec3) => format!("actions.vector(\"{code}\")"),
            (true, ValueKind::Number) => format!("actions.value(\"{code}\")"),
            _ => format!("actions.pressed(\"{code}\")"),
        };
        ui.label(RichText::new("In a script").font(medium(BODY)));
        ui.horizontal(|ui| {
            let words = RichText::new(&code)
                .font(egui::FontId::monospace(SMALL))
                .color(CYAN);
            ui.allocate_ui(egui::vec2(ui.available_width() - 40.0, 24.0), |ui| {
                ui.set_min_width(ui.available_width());
                ui.add(egui::Label::new(words).truncate());
            });
            if Tool::new(icons::COPY, "Copy").show(ui).clicked() {
                ui.ctx().copy_text(code);
            }
        });
        if let Some(order) = order {
            let next = arrange(
                &mut self.config.maps[self.map].actions,
                index,
                order,
                |copy, all| {
                    copy.name = super::free_name(&copy.name, |name| {
                        all.iter().any(|one| one.name.eq_ignore_ascii_case(name))
                    });
                    copy.id.clear();
                    copy.bindings
                        .iter_mut()
                        .for_each(|binding| binding.id.clear());
                },
            );
            self.config.fill_ids();
            self.chosen = next.map_or(Chosen::Map, Chosen::Action);
        }
    }

    fn binding_details(&mut self, ui: &mut Ui, action: usize, index: usize, touch: &[String]) {
        let binding = self.config.maps[self.map].actions[action].bindings[index].clone();
        let of = self.config.maps[self.map].actions[action].name.clone();
        let button = Tool::new(icons::CARET_LEFT, "Back to the action").text(&of);
        if button.show(ui).clicked() {
            self.chosen = Chosen::Action(action);
            return;
        }
        let icon =
            super::list::device_of(&binding).map_or(icons::QUESTION, |kind| device_icon(&kind));
        let order = title(ui, icon, GREEN, &cap_words(&binding), &ALL_ORDERS);
        let slot = |part: Option<&str>| Slot {
            map: self.map,
            action,
            binding: Some(index),
            part: part.map(String::from),
        };
        let slots: Vec<(String, Slot, String)> = match binding.is_composite() {
            false => vec![("Control".into(), slot(None), binding.control.clone())],
            true => {
                let parts = self.parts_of(&binding.composite.name);
                let parts = parts.into_iter().map(|part| {
                    let control = binding.parts.get(part).cloned().unwrap_or_default();
                    (steps::capital(part), slot(Some(part)), control)
                });
                parts.collect()
            }
        };
        let key = egui::Id::unique(("binding", &binding.id));
        grid(ui, "input binding", |ui| {
            name(ui, "Made of");
            let mut now = binding.composite.name.clone();
            let kinds = self.rules.known_kinds();
            let label = |name: &str| match name {
                "" => "One control".to_string(),
                "directions" => "Four keys as a direction".into(),
                "axis" => "Two keys, back and forth".into(),
                "together" => "With a key held".into(),
                name => steps::capital(name),
            };
            let combo = widgets::combo("binding kind")
                .selected_text(label(&now))
                .truncate()
                .width(ui.available_width());
            combo.show_ui(ui, |ui| {
                ui.selectable_value(&mut now, String::new(), label(""));
                for (name, known) in kinds.composites.iter() {
                    ui.selectable_value(&mut now, name.into(), label(name))
                        .on_hover_text(known.help);
                }
            });
            if now != binding.composite.name {
                let known = &mut self.config.maps[self.map].actions[action].bindings[index];
                let first = binding
                    .controls()
                    .first()
                    .map(|(_, control)| control.to_string())
                    .unwrap_or_default();
                let new = if now.is_empty() {
                    Default::default()
                } else {
                    composite(&now)
                };
                known.composite = new.composite;
                known.parts = new.parts;
                known.control = if now.is_empty() { first } else { String::new() };
            }
            ui.end_row();
            for (part, slot, control) in &slots {
                name(ui, part);
                self.control_field(ui, slot, control, touch);
                ui.end_row();
            }
        });
        let schemes: Vec<String> = self
            .config
            .schemes
            .iter()
            .map(|scheme| scheme.name.clone())
            .collect();
        let kinds = self.rules.known_kinds();
        let actions = &mut self.config.maps[self.map].actions[action];
        let Some(binding) = actions.bindings.get_mut(index) else {
            return;
        };
        if binding.is_composite() {
            let known = kinds
                .composites
                .iter()
                .find(|(name, _)| *name == binding.composite.name);
            let settings = known.map_or(&[][..], |(_, known)| known.settings);
            steps::settings(ui, key.with("composite"), &mut binding.composite, settings);
        }
        ui.add_space(6.0);
        let about = "The control schemes it belongs to. Without any, it works in all of them";
        ui.label(RichText::new("For").font(medium(BODY)))
            .on_hover_text(about);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = egui::vec2(4.0, 4.0);
            for name in &schemes {
                let on = binding
                    .groups
                    .iter()
                    .any(|group| group.eq_ignore_ascii_case(name));
                if Tool::new("", about)
                    .text(name)
                    .on(on)
                    .raised()
                    .show(ui)
                    .clicked()
                {
                    match on {
                        true => binding
                            .groups
                            .retain(|group| !group.eq_ignore_ascii_case(name)),
                        false => binding.groups.push(name.clone()),
                    }
                }
            }
        });
        steps::list(
            ui,
            key.with("interactions"),
            "Interactions",
            "When a press of this key counts. It takes the place of what the action says",
            &mut binding.interactions,
            &kinds.interactions,
        );
        steps::list(ui, key.with("processors"), "Processors", "Changes the value of this key before the action gets it, such as the dead zone of a stick", &mut binding.processors, &kinds.processors);
        if let Some(order) = order {
            let next = arrange(&mut actions.bindings, index, order, |copy, _| {
                copy.id.clear()
            });
            self.config.fill_ids();
            self.chosen = next.map_or(Chosen::Action(action), |next| Chosen::Binding(action, next));
        }
    }

    /// The parts of a composite in the order in which they are shown.
    fn parts_of(&self, name: &str) -> Vec<&'static str> {
        let kinds = self.rules.known_kinds();
        let made = kinds.composites.made(name);
        made.map_or(Vec::new(), |made| {
            made.parts().iter().map(|(part, _)| *part).collect()
        })
    }
}
