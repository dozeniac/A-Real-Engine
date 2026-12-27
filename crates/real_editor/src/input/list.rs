//! The maps on the left, and the actions of one with their keys in the middle.

use egui::{
    pos2, vec2, Align2, Color32, CursorIcon, Rect, Response, ScrollArea, Sense, Stroke, StrokeKind,
    Ui,
};
use real_input::{
    shown, ActionConfig, ActionKind, BindingConfig, Context, DeviceKind, MapConfig, SchemeConfig,
    Step, ValueKind,
};

use super::pick::{Listening, Slot};
use super::{device_icon, free_name, Chosen, InputPage};
use crate::icons;
use crate::theme::*;
use crate::widgets::{self, Tool};
use crate::workspace::Workspace;

const ROW: f32 = 30.0;
const HEAD: f32 = 168.0;
const CAP: f32 = 26.0;

pub(super) fn kind_icon(action: &ActionConfig) -> (&'static str, Color32) {
    match (action.kind, action.value) {
        (ActionKind::Button, _) => (icons::RADIO_BUTTON, GREEN),
        (ActionKind::PassThrough, _) => (icons::ARROWS_MERGE, APRICOT),
        (_, ValueKind::Vec2 | ValueKind::Vec3) => (icons::ARROWS_OUT_CARDINAL, BLUE),
        _ => (icons::ARROWS_HORIZONTAL, CYAN),
    }
}

pub(super) fn context_icon(context: Context) -> &'static str {
    match context {
        Context::Game => icons::GAME_CONTROLLER,
        Context::Interface => icons::APP_WINDOW,
        Context::Always => icons::INFINITY,
    }
}

/// What a binding is called on its key: "Space", "Ctrl + S" or "W A S D".
pub(super) fn cap_words(binding: &BindingConfig) -> String {
    if !binding.is_composite() {
        return match &*binding.control {
            "" => "Choose…".into(),
            control => shown(control),
        };
    }
    let part = |name: &str| binding.parts.get(name).map(|control| shown(control));
    let parts = |names: &[&str]| {
        names
            .iter()
            .filter_map(|name| part(name))
            .collect::<Vec<_>>()
    };
    match &*binding.composite.name {
        "directions" => {
            let all = parts(&["up", "left", "down", "right"]);
            match all.iter().all(|name| name.starts_with("Arrow ")) && all.len() == 4 {
                true => "Arrow keys".into(),
                false => all.join(" "),
            }
        }
        "axis" => parts(&["negative", "positive"]).join(" / "),
        "together" => parts(&["modifier", "second modifier", "control"]).join(" + "),
        _ => binding
            .parts
            .values()
            .map(|control| shown(control))
            .collect::<Vec<_>>()
            .join(" "),
    }
}

pub(super) fn device_of(binding: &BindingConfig) -> Option<DeviceKind> {
    let controls = binding.controls();
    let control = controls
        .iter()
        .map(|(_, control)| *control)
        .find(|control| !control.is_empty())?;
    control
        .split_once('/')
        .map(|(kind, _)| DeviceKind::named(kind))
}

/// A key as a small button.
fn cap(ui: &mut Ui, binding: &BindingConfig, chosen: bool, lit: bool) -> Response {
    let words = cap_words(binding);
    let font = font(SMALL);
    let words = widgets::line(ui, &words, font, 190.0);
    let icon = device_of(binding).map_or(icons::QUESTION, |kind| device_icon(&kind));
    let size = vec2(words.size().x + 36.0, CAP);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    let empty = binding
        .controls()
        .iter()
        .all(|(_, control)| control.is_empty());
    let over = response.hovered() || response.has_focus();
    let (fill, line, ink) = match (chosen, lit) {
        (_, true) => (mix(CARD, GOOD, 0.35), GOOD, TEXT),
        (true, _) => (CHOSEN, ACCENT, TEXT),
        _ if over => (CARD_HOVER, LINE, TEXT),
        _ => (CARD, LINE, if empty { WARN } else { TEXT }),
    };
    let painter = ui.painter();
    painter.rect(
        rect,
        CORNER,
        fill,
        Stroke::new(1.0, line),
        StrokeKind::Inside,
    );
    painter.text(
        rect.left_center() + vec2(15.0, 0.0),
        Align2::CENTER_CENTER,
        icon,
        solid(15.0),
        if lit { GOOD } else { WEAK },
    );
    painter.galley(
        pos2(rect.left() + 27.0, rect.center().y - words.size().y * 0.5),
        words,
        ink,
    );
    let name = cap_words(binding);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &name));
    let groups = match binding.groups.is_empty() {
        true => "every control scheme".to_string(),
        false => binding.groups.join(", "),
    };
    response
        .on_hover_cursor(CursorIcon::PointingHand)
        .on_hover_text(format!("For {groups}. Click to change it"))
}

/// A row with an icon that can be chosen.
fn row(ui: &mut Ui, icon: &str, color: Color32, text: &str, chosen: bool, faded: bool) -> Response {
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), ROW), Sense::click());
    let over = response.hovered();
    let fill = match (chosen, over) {
        (true, _) => CHOSEN,
        (_, true) => CARD,
        _ => Color32::TRANSPARENT,
    };
    let painter = ui.painter();
    painter.rect_filled(rect, CORNER, fill);
    if response.has_focus() {
        painter.rect_stroke(rect, CORNER, Stroke::new(1.5, ACCENT), StrokeKind::Inside);
    }
    let shade = |color: Color32| {
        if faded {
            color.gamma_multiply(0.5)
        } else {
            color
        }
    };
    painter.text(
        rect.left_center() + vec2(16.0, 0.0),
        Align2::CENTER_CENTER,
        icon,
        solid(17.0),
        shade(color),
    );
    let words = widgets::line(ui, text, font(BODY), rect.width() - 38.0);
    let at = pos2(rect.left() + 32.0, rect.center().y - words.size().y * 0.5);
    ui.painter().galley(at, words, shade(TEXT));
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, text));
    response.on_hover_cursor(CursorIcon::PointingHand)
}

/// A title over a list, with a button that adds something to it.
fn heading(ui: &mut Ui, text: &str, hint: &str) -> bool {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 30.0), Sense::hover());
    let at = rect.left_center() + vec2(8.0, 0.0);
    ui.painter()
        .text(at, Align2::LEFT_CENTER, text, medium(BODY), WEAK);
    let place = Rect::from_center_size(rect.right_center() - vec2(16.0, 0.0), vec2(28.0, 28.0));
    let mut inside = ui.new_child(egui::UiBuilder::new().max_rect(place));
    Tool::new(icons::PLUS, hint).show(&mut inside).clicked()
}

impl InputPage {
    pub(super) fn maps(&mut self, ui: &mut Ui) -> Vec<(String, Rect)> {
        let mut spots = Vec::new();
        ScrollArea::vertical().id_salt("input maps").show(ui, |ui| {
            egui::Frame::new().inner_margin(6).show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                if heading(
                    ui,
                    "Maps",
                    "New map: actions that are used together, such as those for driving",
                ) {
                    self.new_map();
                }
                for index in 0..self.config.maps.len() {
                    let map = &self.config.maps[index];
                    let chosen = self.map == index;
                    let response = row(
                        ui,
                        context_icon(map.context),
                        PURPLE,
                        &map.name,
                        chosen,
                        !map.enabled,
                    );
                    spots.push((format!("map {}", map.name), response.rect));
                    let response = match map.enabled {
                        true => response,
                        false => response.on_hover_text("Off until a script turns it on"),
                    };
                    if response.clicked() {
                        self.map = index;
                        self.choose(Chosen::Map);
                    }
                }
                ui.add_space(8.0);
                if heading(
                    ui,
                    "Control schemes",
                    "New control scheme: devices that belong together",
                ) {
                    self.new_scheme();
                }
                for index in 0..self.config.schemes.len() {
                    let scheme = &self.config.schemes[index];
                    let icon = scheme.needs.first().map_or(icons::QUESTION, device_icon);
                    let chosen = self.chosen == Chosen::Scheme(index);
                    let response = row(ui, icon, CYAN, &scheme.name, chosen, false);
                    spots.push((format!("scheme {}", scheme.name), response.rect));
                    if response.clicked() {
                        self.choose(Chosen::Scheme(index));
                    }
                }
            });
        });
        spots
    }

    pub(super) fn new_map(&mut self) {
        let maps = &mut self.config.maps;
        let name = free_name("New map", |name| {
            maps.iter().any(|map| map.name.eq_ignore_ascii_case(name))
        });
        maps.push(MapConfig {
            name,
            // The game starts with the ones it had.
            enabled: false,
            ..Default::default()
        });
        self.config.fill_ids();
        self.map = self.config.maps.len() - 1;
        self.choose(Chosen::Map);
    }

    fn new_scheme(&mut self) {
        let schemes = &mut self.config.schemes;
        let name = free_name("New scheme", |name| {
            schemes
                .iter()
                .any(|one| one.name.eq_ignore_ascii_case(name))
        });
        schemes.push(SchemeConfig {
            name,
            needs: vec![DeviceKind::Gamepad],
            ..Default::default()
        });
        self.config.fill_ids();
        self.choose(Chosen::Scheme(self.config.schemes.len() - 1));
    }

    fn new_action(&mut self) {
        let Some(map) = self.config.maps.get_mut(self.map) else {
            return;
        };
        let actions = &mut map.actions;
        let name = free_name("New action", |name| {
            actions
                .iter()
                .any(|one| one.name.eq_ignore_ascii_case(name))
        });
        actions.push(ActionConfig {
            name,
            ..Default::default()
        });
        self.config.fill_ids();
        let last = self.config.maps[self.map].actions.len() - 1;
        self.choose(Chosen::Action(last));
    }

    /// In a narrow tab: the map above its actions.
    fn map_choice(&mut self, ui: &mut Ui) {
        let name = self
            .config
            .maps
            .get(self.map)
            .map_or("", |map| &map.name)
            .to_string();
        let mut wanted = None;
        let button = Tool::new(icons::STACK, "Which map")
            .color(PURPLE)
            .text(&name)
            .raised();
        button.menu(ui, |ui| {
            for (index, map) in self.config.maps.iter().enumerate() {
                if widgets::entry(ui, context_icon(map.context), PURPLE, &map.name) {
                    wanted = Some(Chosen::Map).map(|chosen| (index, chosen));
                }
            }
            ui.separator();
            if widgets::entry(ui, icons::PLUS_CIRCLE, GOOD, "New map") {
                wanted = Some((usize::MAX, Chosen::Map));
            }
            ui.separator();
            for (index, scheme) in self.config.schemes.iter().enumerate() {
                let icon = scheme.needs.first().map_or(icons::QUESTION, device_icon);
                if widgets::entry(ui, icon, CYAN, &scheme.name) {
                    wanted = Some((self.map, Chosen::Scheme(index)));
                }
            }
        });
        match wanted {
            Some((usize::MAX, _)) => self.new_map(),
            Some((map, Chosen::Map)) => {
                self.map = map;
                self.chosen = Chosen::Map;
            }
            Some((_, chosen)) => self.choose(chosen),
            None => {}
        }
        if Tool::new(icons::SLIDERS_HORIZONTAL, "Settings of the map")
            .show(ui)
            .clicked()
        {
            self.choose(Chosen::Map);
        }
    }

    /// The actions of the shown map.
    pub(super) fn list(&mut self, workspace: &mut Workspace, ui: &mut Ui, narrow: bool) {
        egui::Frame::new()
            .inner_margin(egui::Margin::symmetric(10, 6))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    if narrow {
                        self.map_choice(ui);
                    } else if let Some(map) = self.config.maps.get(self.map) {
                        let label =
                            egui::Label::new(egui::RichText::new(&map.name).font(medium(HEADING)));
                        ui.add(label.selectable(false).truncate());
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let button =
                            Tool::new(icons::PLUS, "Something a player can do, such as jumping")
                                .text("New action");
                        let button = button
                            .color(GOOD)
                            .raised()
                            .enabled(!self.config.maps.is_empty())
                            .show(ui);
                        workspace.spots.push(("new action".into(), button.rect));
                        if button.clicked() {
                            self.new_action();
                        }
                    });
                });
            });
        let Some(map) = self.config.maps.get(self.map).cloned() else {
            widgets::nothing(ui, icons::KEYBOARD, "A map holds actions that are used together, such as walking, jumping and looking. Make one with the plus.");
            return;
        };
        if map.actions.is_empty() {
            widgets::nothing(ui, icons::KEYBOARD, "This map has no actions yet. An action is something a player can do, such as jumping. Scripts ask for it by its name.");
            return;
        }
        // While the game runs, keys that are held light up.
        let held = held(workspace, &map);
        ScrollArea::vertical()
            .id_salt("input actions")
            .auto_shrink(false)
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                for (index, action) in map.actions.iter().enumerate() {
                    self.action_row(workspace, ui, index, action, &held);
                }
                ui.add_space(10.0);
            });
    }

    fn action_row(
        &mut self,
        workspace: &mut Workspace,
        ui: &mut Ui,
        index: usize,
        action: &ActionConfig,
        held: &[String],
    ) {
        let is_chosen =
            matches!(self.chosen, Chosen::Action(one) | Chosen::Binding(one, _) if one == index);
        let ground = if is_chosen {
            CARD.gamma_multiply(0.6)
        } else {
            Color32::TRANSPARENT
        };
        let mut frame = egui::Frame::new()
            .inner_margin(egui::Margin::symmetric(8, 4))
            .begin(ui);
        {
            let ui = &mut frame.content_ui;
            ui.set_width(ui.available_width());
            let stacked = ui.available_width() < 420.0;
            let mut spots = Vec::new();
            let head = |ui: &mut Ui, width: f32| {
                ui.allocate_ui(vec2(width, ROW), |ui| {
                    let (icon, color) = kind_icon(action);
                    let response = row(
                        ui,
                        icon,
                        color,
                        &action.name,
                        self.chosen == Chosen::Action(index),
                        !action.enabled,
                    );

                    match action.description.is_empty() {
                        true => response,
                        false => response.on_hover_text(&action.description),
                    }
                })
                .inner
            };
            let mut clicked = false;
            let mut spot = None;
            let mut wanted = None;
            let mut caps = |ui: &mut Ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = vec2(5.0, 5.0);
                    if action.bindings.is_empty() {
                        ui.add_space(4.0);
                        ui.label(egui::RichText::new("No keys yet").color(FAINT));
                    }
                    for (place, binding) in action.bindings.iter().enumerate() {
                        let chosen = self.chosen == Chosen::Binding(index, place);
                        let response = cap(ui, binding, chosen, held.contains(&binding.id));
                        let name = format!("binding {} {}", action.name, cap_words(binding));
                        spots.push((name, response.rect));
                        if response.clicked() {
                            wanted = Some(place);
                        }
                    }
                });
            };
            if stacked {
                let head = head(ui, ui.available_width());
                clicked |= head.clicked();
                spot = Some(head.rect);
                ui.indent("caps", |ui| caps(ui));
            } else {
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    let width = (ui.available_width() * 0.36).clamp(120.0, HEAD);
                    let head = head(ui, width);
                    clicked |= head.clicked();
                    spot = Some(head.rect);
                    ui.vertical(|ui| {
                        ui.set_width(ui.available_width() - 40.0);
                        ui.add_space(2.0);
                        caps(ui);
                    });
                });
            }
            spots.extend(spot.map(|rect| (format!("action {}", action.name), rect)));
            workspace.spots.extend(spots);
            let corner = ui.min_rect().right_top();
            let place = Rect::from_min_size(corner - vec2(32.0, 0.0), vec2(30.0, 30.0));
            let mut inside = ui.new_child(egui::UiBuilder::new().max_rect(place));
            let button = Tool::new(icons::PLUS, "Another key, button or finger for this action")
                .show(&mut inside);
            workspace
                .spots
                .push((format!("add {}", action.name), button.rect));
            egui::Popup::menu(&button).show(|ui| self.add_menu(ui, index, action));
            if clicked {
                self.choose(Chosen::Action(index));
            }
            if let Some(place) = wanted {
                self.choose(Chosen::Binding(index, place));
            }
        }
        frame.frame.fill = ground;
        let response = frame.end(ui);
        let line = Stroke::new(1.0, HEADER);
        ui.painter().hline(
            response.rect.x_range().shrink(8.0),
            response.rect.bottom(),
            line,
        );
    }

    /// The ways to bind an action.
    pub(super) fn add_menu(&mut self, ui: &mut Ui, index: usize, action: &ActionConfig) {
        ui.set_min_width(230.0);
        if widgets::entry(ui, icons::HAND_TAP, GOOD, "Press a key or button…") {
            let slot = Slot {
                map: self.map,
                action: index,
                binding: None,
                part: None,
            };
            self.listening = Some(Listening::new(slot));
        }
        if widgets::entry(
            ui,
            icons::LIST_MAGNIFYING_GLASS,
            BLUE,
            "Choose from the list",
        ) {
            self.add_binding(index, BindingConfig::default());
        }
        ui.separator();
        let is_way = matches!(action.value, ValueKind::Vec2 | ValueKind::Vec3)
            && action.kind != ActionKind::Button;
        let composites = [
            (
                "directions",
                icons::ARROWS_OUT_CARDINAL,
                "Four keys as a direction",
                is_way,
            ),
            (
                "axis",
                icons::ARROWS_HORIZONTAL,
                "Two keys, back and forth",
                action.kind != ActionKind::Button,
            ),
            (
                "together",
                icons::COMMAND,
                "A key with Ctrl, Shift or Alt",
                true,
            ),
        ];
        for (name, icon, words, fits) in composites {
            if widgets::entry_with(ui, icon, APRICOT, words, "", fits).clicked() {
                self.add_binding(index, composite(name));
            }
        }
    }

    pub(super) fn add_binding(&mut self, action: usize, binding: BindingConfig) {
        let map = &mut self.config.maps[self.map];
        let bindings = &mut map.actions[action].bindings;
        bindings.push(binding);
        let last = bindings.len() - 1;
        self.config.fill_ids();
        self.choose(Chosen::Binding(action, last));
    }
}

/// A new composite with keys that are usual for it.
pub(super) fn composite(name: &str) -> BindingConfig {
    let parts: &[(&str, &str)] = match name {
        "directions" => &[
            ("up", "keyboard/w"),
            ("down", "keyboard/s"),
            ("left", "keyboard/a"),
            ("right", "keyboard/d"),
        ],
        "axis" => &[("negative", "keyboard/q"), ("positive", "keyboard/e")],
        _ => &[("modifier", "keyboard/ctrl"), ("control", "keyboard/e")],
    };
    BindingConfig {
        composite: Step {
            name: name.into(),
            ..Default::default()
        },
        parts: parts
            .iter()
            .map(|(part, control)| (part.to_string(), control.to_string()))
            .collect(),
        ..Default::default()
    }
}

/// The ids of bindings that are in use now, in the running game.
fn held(workspace: &Workspace, map: &MapConfig) -> Vec<String> {
    let Some(play) = &workspace.play else {
        return Vec::new();
    };
    let actions = play.live.app.world.resource::<real_input::Actions>();
    let mut found = Vec::new();
    for player in actions.players() {
        for action in &map.actions {
            if let Ok(id) = actions.find(&format!("{}/{}", map.name, action.name)) {
                let on = player.bindings(id).into_iter().filter(|binding| binding.on);
                found.extend(on.map(|binding| binding.id.to_string()));
            }
        }
    }
    found
}
