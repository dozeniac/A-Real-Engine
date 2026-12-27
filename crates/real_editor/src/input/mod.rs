//! The tab Input: what players can do, and which keys, buttons and fingers do it.
//!
//! Every change is written to the file at once, and a running game uses it from then on.

mod list;
mod pick;
mod side;
mod steps;
mod watch;

use egui::{vec2, Align, Key, KeyboardShortcut, Layout, Modifiers, Rect, Ui, UiBuilder};
use real_engine::prelude::World;
use real_input::{Actions, DeviceKind, InputConfig, ValueKind};
use real_runtime::{AssetKind, INPUT_END};
use real_scene::RawValue;

use crate::icons;
use crate::theme::*;
use crate::widgets::{self, Tool};
use crate::workspace::{file_label, Stamp, Workspace};

pub use pick::{schemes_of, Listening};
pub use watch::{described, written};

/// The file that the first change makes.
const NEW_FILE: &str = "game.input.ron";
const UNDO_STEPS: usize = 200;
const BAR: f32 = 40.0;
const MAPS: f32 = 190.0;
const DETAILS: f32 = 310.0;
/// Below this width, details take the place of the list.
const NARROW: f32 = 700.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum View {
    #[default]
    Change,
    Watch,
}

/// What the details are about. Actions and bindings are those of the shown map.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Chosen {
    #[default]
    Map,
    Scheme(usize),
    Action(usize),
    Binding(usize, usize),
}

pub struct InputPage {
    /// Nothing as long as the project uses the usual actions.
    file: Option<String>,
    stamp: Option<Stamp>,
    config: InputConfig,
    /// What is in the file.
    saved: InputConfig,
    undo: Vec<InputConfig>,
    redo: Vec<InputConfig>,
    /// Why the file cannot be read.
    broken: Option<String>,
    /// Knows all kinds of steps and controls, and finds mistakes.
    rules: Actions,

    view: View,
    map: usize,
    chosen: Chosen,
    /// In a narrow tab: the details are shown, not the list.
    in_details: bool,
    listening: Option<Listening>,
    pick_search: String,
    watch: watch::Watch,
    /// The game starts, and this tab stays.
    play_here: bool,
    /// It was clicked last, so that Ctrl+Z means this tab.
    has_keys: bool,
    was_shown: bool,
}

impl Default for InputPage {
    fn default() -> Self {
        let config = InputConfig::usual();
        Self {
            file: None,
            stamp: None,
            saved: config.clone(),
            rules: Actions::new(config.clone()),
            config,
            undo: Vec::new(),
            redo: Vec::new(),
            broken: None,
            view: View::Change,
            map: 0,
            chosen: Chosen::Map,
            in_details: false,
            listening: None,
            pick_search: String::new(),
            watch: watch::Watch::default(),
            play_here: false,
            has_keys: false,
            was_shown: false,
        }
    }
}

impl InputPage {
    pub fn takes_keys(&self) -> bool {
        self.has_keys && self.was_shown
    }

    pub fn config(&self) -> &InputConfig {
        &self.config
    }

    pub fn file(&self) -> Option<&str> {
        self.file.as_deref()
    }

    /// Knows the kinds of steps and controls, and what is wrong in the file.
    pub fn rules(&self) -> &Actions {
        &self.rules
    }

    /// Takes over what a file says.
    fn take(&mut self, config: InputConfig) {
        self.rules = Actions::new(config.clone());
        self.saved = config.clone();
        self.config = config;
        self.broken = None;
    }

    fn choose(&mut self, chosen: Chosen) {
        self.chosen = chosen;
        self.in_details = true;
    }

    /// What was chosen may be gone after a change.
    fn tidy(&mut self) {
        self.map = self.map.min(self.config.maps.len().saturating_sub(1));
        let actions = self.config.maps.get(self.map).map(|map| &map.actions);
        let is_there = match self.chosen {
            Chosen::Map => true,
            Chosen::Scheme(index) => index < self.config.schemes.len(),
            Chosen::Action(index) => actions.is_some_and(|all| index < all.len()),
            Chosen::Binding(index, binding) => {
                let action = actions.and_then(|all| all.get(index));
                action.is_some_and(|action| binding < action.bindings.len())
            }
        };
        if !is_there {
            self.chosen = match self.chosen {
                Chosen::Binding(index, _) => Chosen::Action(index),
                _ => Chosen::Map,
            };
        }
    }

    /// The names of controls that are in use for a kind of device, for those that a game
    /// names itself.
    fn used_controls(&self, kind: &DeviceKind) -> Vec<String> {
        let mut found = Vec::new();
        for map in &self.config.maps {
            let bindings = map.actions.iter().flat_map(|action| &action.bindings);
            for (_, control) in bindings.flat_map(|binding| binding.controls()) {
                let Some((device, name)) = control.split_once('/') else {
                    continue;
                };
                if DeviceKind::named(device) == *kind && !found.iter().any(|known| known == name) {
                    found.push(name.to_string());
                }
            }
        }
        found
    }
}

/// Buttons and sticks on the screen that the open scene has.
fn touch_controls(workspace: &Workspace) -> Vec<String> {
    let document = &workspace.document;
    let nodes = document.ids().iter().filter_map(|id| document.get(*id));
    let components = nodes.filter_map(|node| node.components.get("TouchControl"));
    let read = |text: &RawValue| text.into_rust::<real_runtime::TouchControl>().ok();
    let names = components.filter_map(|text| read(text));
    let names = names.map(|control| control.control.to_lowercase());
    names.filter(|name| !name.is_empty()).collect()
}

impl Workspace {
    /// Shows a file with actions, and lets the game use it.
    pub fn open_input(&mut self, name: &str) {
        if self.project.settings.input != name {
            self.project.settings.input = name.into();
            if let Err(error) = self.project.save() {
                log::error!("{error}");
            }
            self.say(format!("The game uses {} now", file_label(name)));
        }
        self.input.has_keys = true;
        self.show = Some(crate::workspace::Tab::Input);
    }

    /// Reads the file again if somebody else changed it.
    pub fn sync_input(&mut self) {
        let wanted = &self.project.settings.input;
        let wanted = (!wanted.is_empty()).then(|| wanted.clone());
        let stamp = wanted.as_ref().and_then(|name| {
            let known = self.stamps.get(name).copied();
            known.or_else(|| crate::workspace::stamp(&self.project.path(name)))
        });
        let page = &mut self.input;
        if page.file == wanted && page.stamp == stamp {
            return;
        }
        let is_other = page.file != wanted;
        page.stamp = stamp;
        page.file = wanted.clone();
        let read = match &wanted {
            None => Ok(InputConfig::usual()),
            Some(name) => std::fs::read_to_string(self.project.path(name))
                .map_err(|error| error.to_string())
                .and_then(|text| InputConfig::read(&text)),
        };
        match read {
            Ok(config) if is_other => {
                page.undo.clear();
                page.redo.clear();
                page.take(config);
            }
            // Written by an assistant or in a code editor, so it can be undone too.
            Ok(config) if config != page.saved => {
                let before = page.saved.clone();
                page.undo.push(before);
                page.redo.clear();
                page.take(config);
            }
            Ok(_) => page.broken = None,
            Err(problem) => page.broken = Some(problem),
        }
        self.apply_input();
    }

    /// Lets a world use the actions as they are now.
    pub(crate) fn use_input(&mut self, world: &mut World) {
        self.sync_input();
        real_runtime::use_actions(world, &self.input.saved, self.input.file.is_some());
    }

    fn apply_input(&mut self) {
        let (config, own) = (&self.input.saved, self.input.file.is_some());
        real_runtime::use_actions(&mut self.live.app.world, config, own);
        if let Some(play) = &mut self.play {
            real_runtime::use_actions(&mut play.live.app.world, config, own);
        }
    }

    /// Writes changes to the file once a finger or a word is finished.
    pub fn save_input(&mut self) {
        if self.input.config == self.input.saved || self.input.listening.is_some() {
            return;
        }
        let before = self.input.saved.clone();
        self.input.undo.push(before);
        if self.input.undo.len() > UNDO_STEPS {
            self.input.undo.remove(0);
        }
        self.input.redo.clear();
        self.write_input();
    }

    fn write_input(&mut self) {
        self.input.config.fill_ids();
        let config = self.input.config.clone();
        let is_new = self.input.file.is_none();
        let name = self.input.file.clone();
        let name = name.unwrap_or_else(|| match self.project.path(NEW_FILE).exists() {
            false => NEW_FILE.into(),
            true => self.free_name("input", "game", INPUT_END),
        });
        let written = config
            .write()
            .and_then(|text| self.project.write(&name, &text));
        if let Err(error) = written {
            log::error!("could not save {name}: {error}");
            self.say("Could not save the input, see the console");
            return;
        }
        if is_new {
            self.project.settings.input = name.clone();
            if let Err(error) = self.project.save() {
                log::error!("{error}");
            }
            self.assets = self.project.assets();
        }
        let stamp = crate::workspace::stamp(&self.project.path(&name));
        if let Some(stamp) = stamp {
            self.stamps.insert(name.clone(), stamp);
        }
        self.input.file = Some(name);
        self.input.stamp = stamp;
        self.input.take(config);
        self.apply_input();
    }

    /// Goes one step back or forward again. Tells whether there was one.
    pub fn step_input(&mut self, forward: bool) -> bool {
        let page = &mut self.input;
        let (from, to) = match forward {
            true => (&mut page.redo, &mut page.undo),
            false => (&mut page.undo, &mut page.redo),
        };
        let Some(config) = from.pop() else {
            return false;
        };
        to.push(std::mem::replace(&mut page.config, config));
        self.write_input();
        true
    }

    /// Changes the actions as one step, for assistants.
    pub fn change_input<R>(
        &mut self,
        change: impl FnOnce(&mut InputConfig) -> Result<R, String>,
    ) -> Result<R, String> {
        self.sync_input();
        if let Some(problem) = &self.input.broken {
            return Err(format!("the file cannot be read: {problem}"));
        }
        self.save_input();
        let mut config = self.input.config.clone();
        let done = change(&mut config)?;
        self.input.config = config;
        self.save_input();
        Ok(done)
    }

    /// Without the tab, nobody has to keep a list of what happens.
    pub fn finish_input(&mut self) {
        let shown = std::mem::take(&mut self.input.was_shown);
        if shown {
            return;
        }
        self.input.listening = None;
        self.input.has_keys &= self.show == Some(crate::workspace::Tab::Input);
        self.input.watch.stop(self.play.as_mut());
        // A game that is started has the newest file, also when nobody looks here.
        self.sync_input();
    }

    pub fn input_tab(&mut self, ui: &mut Ui) {
        self.sync_input();
        let mut page = std::mem::take(&mut self.input);
        page.was_shown = true;
        page.tidy();
        page.ui(self, ui);
        let plays = std::mem::take(&mut page.play_here);
        self.input = page;
        if plays {
            self.start();
            self.show = Some(crate::workspace::Tab::Input);
        }
    }
}

impl InputPage {
    fn ui(&mut self, workspace: &mut Workspace, ui: &mut Ui) {
        let room = ui.available_rect_before_wrap();
        self.watch_clicks(ui, room);
        let bar = Rect::from_min_size(room.min, vec2(room.width(), BAR));
        ui.painter().rect_filled(bar, 0.0, BACKGROUND);
        let inside = bar.shrink2(vec2(8.0, 0.0));
        let row = Layout::left_to_right(Align::Center);
        ui.scope_builder(UiBuilder::new().max_rect(inside).layout(row), |ui| {
            self.bar(workspace, ui);
        });
        let body = Rect::from_min_max(egui::pos2(room.left(), bar.bottom() + 1.0), room.max);
        if let Some(problem) = &self.broken {
            let mut inside = ui.new_child(UiBuilder::new().max_rect(body));
            let words = format!("The file with the actions cannot be read. The game uses those it had before.\n{problem}");
            widgets::nothing(&mut inside, icons::WARNING, &words);
            return;
        }
        match self.view {
            View::Watch => {
                let mut inside = ui.new_child(UiBuilder::new().max_rect(body));
                self.watch_ui(workspace, &mut inside);
            }
            View::Change => self.change_ui(workspace, ui, body),
        }
        self.listen_ui(ui.ctx());
    }

    fn change_ui(&mut self, workspace: &mut Workspace, ui: &mut Ui, body: Rect) {
        let touch = touch_controls(workspace);
        let part = |ui: &mut Ui, rect: Rect, color| {
            ui.painter().rect_filled(rect, 0.0, color);
            let mut inside = ui.new_child(UiBuilder::new().max_rect(rect));
            inside.set_clip_rect(rect.intersect(ui.clip_rect()));
            inside
        };
        if body.width() < NARROW {
            let mut inside = part(ui, body, BACKGROUND);
            match self.in_details {
                true => self.details(&mut inside, &touch, true),
                false => self.list(workspace, &mut inside, true),
            }
            return;
        }
        let [left, rest] = body.split_left_right_at_x(body.left() + MAPS).into();
        let [middle, right] = rest.split_left_right_at_x(rest.right() - DETAILS).into();
        let mut inside = part(ui, left, SIDEBAR);
        workspace.spots.extend(self.maps(&mut inside));
        let mut inside = part(ui, middle, BACKGROUND);
        self.list(workspace, &mut inside, false);
        let mut inside = part(ui, right, SIDEBAR);
        self.details(&mut inside, &touch, false);
    }

    /// Whoever was clicked last gets the keys.
    fn watch_clicks(&mut self, ui: &Ui, room: Rect) {
        let context = ui.ctx();
        let clicked = context.input(|input| {
            let pressed = input.pointer.any_pressed();
            pressed.then(|| input.pointer.interact_pos()).flatten()
        });
        if let Some(at) = clicked {
            let layer = context.layer_id_at(at);
            if layer.is_none_or(|layer| layer == ui.layer_id()) {
                self.has_keys = room.contains(at);
            }
        }
    }

    fn bar(&mut self, workspace: &mut Workspace, ui: &mut Ui) {
        ui.spacing_mut().item_spacing.x = 4.0;
        let wide = ui.available_width() >= 560.0;
        widgets::group(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                for (view, icon, text, hint) in [
                    (View::Change, icons::KEYBOARD, "Controls", "What players can do, and the keys and buttons for it"),
                    (View::Watch, icons::PULSE, "Watch", "What the running game receives: devices, actions and everything that happens"),
                ] {
                    let button = Tool::new(icon, hint).text(text).on(self.view == view).show(ui);
                    workspace.spots.push((format!("input {text}"), button.rect));
                    if button.clicked() {
                        self.view = view;
                    }
                }
            });
        });
        if self.broken.is_some() {
            return;
        }
        if wide {
            ui.add_space(6.0);
            self.files(workspace, ui);
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            let keys = [
                (
                    true,
                    icons::ARROW_CLOCKWISE,
                    "Forward again (Ctrl+Y)",
                    !self.redo.is_empty(),
                ),
                (
                    false,
                    icons::ARROW_COUNTER_CLOCKWISE,
                    "Undo (Ctrl+Z)",
                    !self.undo.is_empty(),
                ),
            ];
            let mut step = None;
            for (forward, icon, hint, there) in keys {
                if Tool::new(icon, hint).enabled(there).show(ui).clicked() {
                    step = Some(forward);
                }
            }
            step = step.or_else(|| self.keys(workspace, ui));
            if let Some(forward) = step {
                self.go(workspace, forward);
            }
            self.state(ui, wide);
        });
    }

    fn keys(&self, workspace: &Workspace, ui: &Ui) -> Option<bool> {
        let context = ui.ctx();
        let free = self.has_keys && !workspace.game_focus && !context.text_edit_focused();
        if !free || self.listening.is_some() {
            return None;
        }
        let pressed = |modifiers, key| {
            let keys = KeyboardShortcut::new(modifiers, key);
            context.input_mut(|input| input.consume_shortcut(&keys))
        };
        let again = Modifiers::COMMAND | Modifiers::SHIFT;
        if pressed(again, Key::Z) || pressed(Modifiers::COMMAND, Key::Y) {
            return Some(true);
        }
        pressed(Modifiers::COMMAND, Key::Z).then_some(false)
    }

    /// The page is not part of the workspace while it is drawn.
    fn go(&mut self, workspace: &mut Workspace, forward: bool) {
        std::mem::swap(self, &mut workspace.input);
        workspace.step_input(forward);
        std::mem::swap(self, &mut workspace.input);
        self.tidy();
    }

    /// Which file it is, or that the project has none yet.
    fn files(&mut self, workspace: &mut Workspace, ui: &mut Ui) {
        let all = workspace.assets.iter();
        let all = all.filter(|(kind, _)| *kind == AssetKind::Input);
        let all: Vec<String> = all.map(|(_, name)| name.clone()).collect();
        let Some(file) = &self.file else {
            let words = "The usual actions. Your first change makes a file of them.";
            ui.label(egui::RichText::new(words).color(WEAK));
            return;
        };
        if all.len() < 2 {
            ui.label(egui::RichText::new(file).color(WEAK));
            return;
        }
        let mut wanted = file.clone();
        let combo = widgets::combo("input file").selected_text(file_label(file));
        combo.show_ui(ui, |ui| {
            for name in &all {
                ui.selectable_value(&mut wanted, name.clone(), file_label(name));
            }
        });
        if wanted != *file {
            workspace.open_input(&wanted);
        }
    }

    /// Whether everything is fine, and what is not.
    fn state(&mut self, ui: &mut Ui, wide: bool) {
        let problems = self.rules.problems();
        let conflicts = self.config.conflicts();
        let (icon, color, text) = match (problems.len(), conflicts.len()) {
            (0, 0) => (icons::CHECK_CIRCLE, GOOD, "Fine"),
            (0, _) => (icons::WARNING, WARN, "Keys used twice"),
            _ => (icons::WARNING_CIRCLE, ERROR, "Mistakes"),
        };
        let button = Tool::new(icon, "")
            .color(color)
            .text(if wide { text } else { "" });
        let mut go = None;
        button.menu(ui, |ui| {
            ui.set_max_width(380.0);
            if problems.is_empty() && conflicts.is_empty() {
                ui.label(
                    "Every action has controls that exist, and no key does two things at once.",
                );
            }
            for problem in problems {
                let words = egui::RichText::new(problem.to_string()).color(ERROR);
                if ui.add(egui::Button::new(words).wrap()).clicked() {
                    go = Some(problem.place.clone());
                    ui.close();
                }
            }
            for (control, one, other) in &conflicts {
                let control = real_input::shown(control);
                let words = format!("{control} is used by {one} and {other}. Both happen.");
                if ui.add(egui::Button::new(words).wrap()).clicked() {
                    go = Some(one.clone());
                    ui.close();
                }
            }
        });
        if let Some(place) = go {
            self.go_to(&place);
        }
    }

    /// Shows an action by its path, such as "Player/Jump", or a map or scheme.
    pub fn go_to(&mut self, place: &str) {
        let (map, action) = place.split_once('/').unwrap_or((place, ""));
        let same = |one: &str, other: &str| one.eq_ignore_ascii_case(other);
        if let Some(index) = self.config.maps.iter().position(|one| same(&one.name, map)) {
            self.map = index;
            let mut actions = self.config.maps[index].actions.iter();
            let found = actions.position(|one| same(&one.name, action));
            self.choose(found.map_or(Chosen::Map, Chosen::Action));
        } else if let Some(index) = self
            .config
            .schemes
            .iter()
            .position(|one| same(&one.name, map))
        {
            self.choose(Chosen::Scheme(index));
        }
        self.view = View::Change;
    }
}

/// A free name such as "Jump 2".
fn free_name(wanted: &str, taken: impl Fn(&str) -> bool) -> String {
    let numbered = (2..).map(|number| format!("{wanted} {number}"));
    let mut names = std::iter::once(wanted.to_string()).chain(numbered);
    names
        .find(|name| !taken(name))
        .expect("numbers never run out")
}

/// What an action or a control gives, in a word.
fn value_name(kind: ValueKind) -> &'static str {
    match kind {
        ValueKind::Bool => "On or off",
        ValueKind::Number => "Number",
        ValueKind::Vec2 => "Direction (2D)",
        ValueKind::Vec3 => "Direction (3D)",
    }
}

fn device_icon(kind: &DeviceKind) -> &'static str {
    match kind {
        DeviceKind::Keyboard => icons::KEYBOARD,
        DeviceKind::Mouse => icons::MOUSE,
        DeviceKind::Gamepad => icons::GAME_CONTROLLER,
        DeviceKind::Joystick => icons::JOYSTICK,
        DeviceKind::Touch => icons::HAND_POINTING,
        DeviceKind::Other(_) => icons::PLUGS_CONNECTED,
    }
}

fn device_title(kind: &DeviceKind) -> String {
    match kind {
        DeviceKind::Keyboard => "Keyboard".into(),
        DeviceKind::Mouse => "Mouse".into(),
        DeviceKind::Gamepad => "Gamepad".into(),
        DeviceKind::Joystick => "Joystick or wheel".into(),
        DeviceKind::Touch => "Touch screen".into(),
        DeviceKind::Other(name) => name.clone(),
    }
}
