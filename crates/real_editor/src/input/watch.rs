//! What the running game receives: devices, players, actions and everything that happens.

use egui::{pos2, vec2, Align2, Color32, Rect, RichText, ScrollArea, Sense, Ui, UiBuilder};
use real_input::{Actions, DeviceKind, InputEvent, Phase, Value, ValueKind};

use super::list::cap_words;
use super::{device_icon, InputPage};
use crate::icons;
use crate::theme::*;
use crate::widgets::{self, Tool};
use crate::workspace::{Play, Workspace};

const DEVICES: f32 = 220.0;
const EVENTS: f32 = 300.0;
const ROW: f32 = 24.0;
const KEPT: usize = 400;

#[derive(Default)]
pub(super) struct Watch {
    on: bool,
    paused: bool,
    player: u32,
    /// The path of an action whose keys are shown.
    action: Option<String>,
    search: String,
    /// Shown while it is paused.
    frozen: Vec<(f64, String, Color32)>,
    /// Everything before this was cleared away.
    since: f64,
}

impl Watch {
    pub fn stop(&mut self, play: Option<&mut Play>) {
        if std::mem::take(&mut self.on) {
            if let Some(play) = play {
                play.live
                    .app
                    .world
                    .resource_mut::<Actions>()
                    .set_logging(false);
            }
        }
    }
}

/// A value in a few letters.
pub fn written(value: Value) -> String {
    let way = value.vec3();
    match value.kind() {
        ValueKind::Bool => if value.is_on() { "on" } else { "off" }.into(),
        ValueKind::Number => format!("{:.2}", value.number()),
        ValueKind::Vec2 => format!("{:.2}  {:.2}", way.x, way.y),
        ValueKind::Vec3 => format!("{:.2}  {:.2}  {:.2}", way.x, way.y, way.z),
    }
}

pub fn described(event: &InputEvent, actions: &Actions) -> (String, Color32) {
    let device = |id| {
        actions
            .devices()
            .get(id)
            .map_or(String::new(), |device| super::steps::capital(&device.name))
    };
    match event {
        InputEvent::Action(event) => {
            let color = match event.phase {
                Phase::Started => BLUE,
                Phase::Performed => GOOD,
                Phase::Canceled => WEAK,
            };
            (
                format!(
                    "{} {}  {}",
                    event.path,
                    event.phase.name(),
                    written(event.value)
                ),
                color,
            )
        }
        InputEvent::Connected(id) => (format!("{} is connected", device(*id)), CYAN),
        InputEvent::Disconnected(id) => (format!("{} is gone", device(*id)), WARN),
        InputEvent::PlayerJoined(player) => (format!("Player {player} joined"), CYAN),
        InputEvent::PlayerLeft(player) => (format!("Player {player} left"), WARN),
        InputEvent::DeviceLost(player, id) => {
            (format!("Player {player} lost {}", device(*id)), WARN)
        }
        InputEvent::DeviceFound(player, id) => {
            (format!("Player {player} has {} again", device(*id)), CYAN)
        }
        InputEvent::SchemeChanged(player, scheme) => {
            (format!("Player {player} uses {scheme}"), PURPLE)
        }
        InputEvent::MapChanged(player, map, on) => {
            let state = if *on { "on" } else { "off" };
            (format!("Map {map} is {state} for player {player}"), PURPLE)
        }
        InputEvent::Rebound(rebound) => {
            let control = real_input::shown(&rebound.control);
            (
                format!("{}: {} {control}", rebound.action, rebound.outcome.name()),
                PURPLE,
            )
        }
    }
}

/// How far something is moved, as a bar or as a dot in a square.
fn meter(ui: &Ui, rect: Rect, value: Value, on: bool) {
    let color = if on { GOOD } else { ACCENT };
    let painter = ui.painter();
    if matches!(value.kind(), ValueKind::Vec2 | ValueKind::Vec3) {
        let square = Rect::from_center_size(rect.center(), vec2(18.0, 18.0));
        painter.rect_filled(square, 4.0, INPUT);
        let way = value.vec2().clamp_length_max(1.0) * 5.0;
        let dot = square.center() + vec2(way.x, -way.y);
        painter.circle_filled(dot, 3.0, if value.amount() > 0.0 { GOOD } else { FAINT });
        return;
    }
    let bar = Rect::from_center_size(rect.center(), vec2(rect.width(), 6.0));
    painter.rect_filled(bar, 3.0, INPUT);
    let full = value.amount().min(1.0) * bar.width();
    painter.rect_filled(
        Rect::from_min_size(bar.min, vec2(full, bar.height())),
        3.0,
        color,
    );
}

/// A line with a name, a meter and the value.
fn line(
    ui: &mut Ui,
    name: &str,
    value: Value,
    on: bool,
    faded: bool,
    chosen: bool,
) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), ROW), Sense::click());
    let fill = match (chosen, response.hovered()) {
        (true, _) => CHOSEN,
        (_, true) => CARD,
        _ => Color32::TRANSPARENT,
    };
    ui.painter().rect_filled(rect, CORNER, fill);
    let ink = if faded { FAINT } else { TEXT };
    let numbers = 108.0_f32.min(rect.width() * 0.4);
    let words = widgets::line(ui, name, font(SMALL), rect.width() - numbers - 60.0);
    let middle = rect.center().y;
    ui.painter().circle_filled(
        pos2(rect.left() + 9.0, middle),
        4.0,
        if on { GOOD } else { LINE },
    );
    ui.painter().galley(
        pos2(rect.left() + 20.0, middle - words.size().y * 0.5),
        words,
        ink,
    );
    let place =
        Rect::from_center_size(pos2(rect.right() - numbers - 16.0, middle), vec2(32.0, ROW));
    meter(ui, place, value, on);
    let at = pos2(rect.right() - 6.0, middle);
    ui.painter().text(
        at,
        Align2::RIGHT_CENTER,
        written(value),
        egui::FontId::monospace(11.5),
        if on { TEXT } else { WEAK },
    );
    response
}

fn heading(ui: &mut Ui, text: &str) {
    ui.add_space(4.0);
    ui.label(RichText::new(text).font(medium(BODY)).color(WEAK));
}

impl InputPage {
    pub(super) fn watch_ui(&mut self, workspace: &mut Workspace, ui: &mut Ui) {
        let Some(play) = &mut workspace.play else {
            self.watch.on = false;
            let room = ui.available_rect_before_wrap();
            widgets::nothing(
                ui,
                icons::PULSE,
                "Start the game to see its devices, its actions and everything that happens.",
            );
            let place = Rect::from_center_size(room.center() + vec2(0.0, 58.0), vec2(150.0, 34.0));
            let mut inside = ui.new_child(
                UiBuilder::new()
                    .max_rect(place)
                    .layout(egui::Layout::top_down(egui::Align::Center)),
            );
            if room.height() > 170.0
                && widgets::primary(&mut inside, icons::PLAY, "Play here", true).clicked()
            {
                self.play_here = true;
            }
            return;
        };
        let mut actions = play.live.app.world.resource_mut::<Actions>();
        if !std::mem::replace(&mut self.watch.on, true) {
            actions.set_logging(true);
            self.watch.since = 0.0;
        }
        ui.ctx().request_repaint();
        let actions = &*actions;
        if !actions
            .players()
            .iter()
            .any(|player| player.id == self.watch.player)
        {
            self.watch.player = actions.players().first().map_or(0, |player| player.id);
        }
        let room = ui.available_rect_before_wrap();
        let columns: Vec<Rect> = match room.width() {
            900.0.. => {
                let [left, rest] = room.split_left_right_at_x(room.left() + DEVICES).into();
                let [middle, right] = rest.split_left_right_at_x(rest.right() - EVENTS).into();
                vec![left, middle, right]
            }
            // Devices move above the events.
            520.0.. => {
                let [left, right] = room.split_left_right_at_fraction(0.54).into();
                let [upper, lower] = right.split_top_bottom_at_fraction(0.42).into();
                vec![upper, left, lower]
            }
            _ => {
                let [upper, lower] = room.split_top_bottom_at_fraction(0.6).into();
                vec![Rect::NOTHING, upper, lower]
            }
        };
        let grounds = [SIDEBAR, BACKGROUND, SIDEBAR];
        let mut focus = workspace.game_focus;
        for (index, (rect, ground)) in columns.into_iter().zip(grounds).enumerate() {
            if !rect.is_positive() {
                continue;
            }
            ui.painter().rect_filled(rect, 0.0, ground);
            let mut inside = ui.new_child(UiBuilder::new().max_rect(rect.shrink(8.0)));
            inside.set_clip_rect(rect.intersect(ui.clip_rect()));
            match index {
                0 => self.devices_ui(&mut inside, actions, &mut focus),
                1 => self.actions_ui(&mut inside, actions),
                _ => self.events_ui(&mut inside, actions),
            }
        }
        workspace.game_focus = focus;
    }

    fn devices_ui(&mut self, ui: &mut Ui, actions: &Actions, focus: &mut bool) {
        let hint =
            "The game gets your keys while this tab is open. Escape gives them back to the editor";
        let text = if *focus {
            "Keys go to the game"
        } else {
            "Send keys to the game"
        };
        if Tool::new(icons::KEYBOARD, hint)
            .text(text)
            .on(*focus)
            .raised()
            .show(ui)
            .clicked()
        {
            *focus = !*focus;
        }
        ScrollArea::vertical()
            .id_salt("watched devices")
            .auto_shrink(false)
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                heading(ui, "Players");
                for player in actions.players() {
                    let scheme = actions
                        .scheme(player.id)
                        .ok()
                        .flatten()
                        .unwrap_or("nothing used yet");
                    let words = format!("Player {}: {scheme}", player.id);
                    if ui
                        .selectable_label(self.watch.player == player.id, words)
                        .clicked()
                    {
                        self.watch.player = player.id;
                    }
                }
                heading(ui, "Devices");
                let shown = |device: &&real_input::Device| {
                    device.connected
                        || matches!(device.kind, DeviceKind::Gamepad | DeviceKind::Joystick)
                };
                for device in actions.devices().iter().filter(shown) {
                    let color = if device.connected { TEXT } else { FAINT };
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(device_icon(&device.kind))
                                .font(solid(16.0))
                                .color(color),
                        );
                        let words = if device.connected {
                            super::steps::capital(&device.name)
                        } else {
                            format!("{} (gone)", super::steps::capital(&device.name))
                        };
                        ui.add(egui::Label::new(RichText::new(words).color(color)).truncate());
                    });
                    for (control, value) in actions.devices().values(device.id) {
                        if value.amount() > 0.0 && !control.place {
                            let name = real_input::shown(&format!(
                                "{}/{}",
                                device.kind.name(),
                                control.name
                            ));
                            line(ui, &name, value, true, false, false);
                        }
                    }
                }
            });
    }

    fn actions_ui(&mut self, ui: &mut Ui, actions: &Actions) {
        let Ok(player) = actions.player(self.watch.player) else {
            return;
        };
        ScrollArea::vertical().id_salt("watched actions").auto_shrink(false).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 1.0;
            for (map, on) in player.maps() {
                let sleeps = !on;
                heading(ui, &if sleeps { format!("{map} (off)") } else { map.to_string() });
                let own = player.actions().filter(|(path, _)| path.split('/').next() == Some(map));
                for (path, state) in own {
                    let name = path.split_once('/').map_or(path, |(_, name)| name);
                    let chosen = self.watch.action.as_deref() == Some(path);
                    let shown = line(ui, name, state.value(), state.is_busy() || state.is_held(), !state.is_awake(), chosen);
                    let shown = match state.is_awake() {
                        true => shown.on_hover_text("Click to see what each of its keys says"),
                        false => shown.on_hover_text("It rests: its map is off, a menu is open, or it is turned off itself"),
                    };
                    if shown.clicked() {
                        self.watch.action = (!chosen).then(|| path.to_string());
                    }
                    if chosen {
                        ui.indent(path, |ui| self.bindings_ui(ui, actions, player, path));
                    }
                }
            }
        });
    }

    /// What each key of an action says, after everything that changes its value.
    fn bindings_ui(&self, ui: &mut Ui, actions: &Actions, player: &real_input::Player, path: &str) {
        let Ok(id) = actions.find(path) else {
            return;
        };
        let bindings = self
            .config
            .maps
            .iter()
            .flat_map(|map| &map.actions)
            .flat_map(|action| &action.bindings);
        let bindings: Vec<_> = bindings.collect();
        for watched in player.bindings(id) {
            let known = bindings.iter().find(|binding| binding.id == watched.id);
            let mut name = known.map_or(watched.id.to_string(), |binding| cap_words(binding));
            if watched.counts {
                name += "  (counts)";
            }
            line(ui, &name, watched.value, watched.on, false, false);
        }
    }

    fn events_ui(&mut self, ui: &mut Ui, actions: &Actions) {
        let now = actions.log().last().map_or(0.0, |logged| logged.at);
        if !self.watch.paused {
            let all = actions.log().filter(|logged| logged.at > self.watch.since);
            let all = all.map(|logged| {
                let (words, color) = described(&logged.event, actions);
                (logged.at, words, color)
            });
            self.watch.frozen = all.collect();
        }
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 3.0;
            let (icon, hint) = match self.watch.paused {
                true => (icons::PLAY, "Go on"),
                false => (icons::PAUSE, "Keep the list as it is"),
            };
            if Tool::new(icon, hint)
                .on(self.watch.paused)
                .show(ui)
                .clicked()
            {
                self.watch.paused = !self.watch.paused;
            }
            if Tool::new(icons::TRASH, "Clear the list").show(ui).clicked() {
                self.watch.since = now;
                self.watch.frozen.clear();
            }
            let width = ui.available_width();
            widgets::search(ui, &mut self.watch.search, "Search", width);
        });
        ui.add_space(4.0);
        let search = self.watch.search.to_lowercase();
        let found = self
            .watch
            .frozen
            .iter()
            .filter(|(_, words, _)| words.to_lowercase().contains(&search));
        let found: Vec<_> = found.collect();
        if found.is_empty() {
            widgets::nothing(
                ui,
                icons::LIST_BULLETS,
                "Nothing happened yet. Use a key of the game.",
            );
            return;
        }
        let found = &found[found.len().saturating_sub(KEPT)..];
        let area = ScrollArea::vertical()
            .id_salt("watched events")
            .auto_shrink(false)
            .stick_to_bottom(true);
        area.show_rows(ui, 18.0, found.len(), |ui, rows| {
            for (at, words, color) in &found[rows] {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(format!("{at:7.2}"))
                            .font(egui::FontId::monospace(11.0))
                            .color(FAINT),
                    );
                    ui.add(
                        egui::Label::new(RichText::new(words).size(SMALL).color(*color)).truncate(),
                    );
                });
            }
        });
    }
}
