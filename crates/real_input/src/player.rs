//! Somebody who plays: their devices, and what each action is doing right now.

use std::sync::Arc;

use crate::compile::{Action, ActionId, Binding, Map, MOST_PARTS};
use crate::config::{ActionKind, Context};
use crate::device::{ControlId, Device, DeviceId, DeviceKind, Devices};
use crate::event::{ActionEvent, InputEvent, Phase};
use crate::interaction::{Memory, Moment};
use crate::saved::Overrides;
use crate::value::{Value, ValueKind, LET_GO, PRESSED};

/// A control counts as in use for maps below from here on.
const IN_USE: f32 = 0.2;

/// What stands between the player and the game.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Focus {
    /// A window of the interface is open: the game rests, and the interface listens.
    pub interface: bool,
    /// There are buttons that keys and gamepads can choose, also without a window.
    pub choices: bool,
    /// Somebody writes, so letters are not actions.
    pub typing: bool,
    /// The mouse is over the interface, so its buttons are not for the game.
    pub covered: bool,
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
struct Edges {
    started: bool,
    performed: bool,
    pressed: bool,
    released: bool,
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
struct BindingState {
    on: bool,
    /// It was held when it could not be used, and counts only after it was let go.
    stale: bool,
    value: Value,
}

/// What a binding says, see [`Player::bindings`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Watched<'a> {
    pub id: &'a str,
    pub value: Value,
    pub on: bool,
    pub counts: bool,
}

/// What an action is doing.
#[derive(Debug, Clone)]
pub struct ActionState {
    pub(crate) enabled: bool,
    /// Whether it could be used the last time.
    awake: bool,
    busy: bool,
    held: bool,
    value: Value,
    previous: Value,
    /// For `update`, and for `fixed_update`, so that each sees every press once.
    edges: [Edges; 2],
    bindings: Vec<BindingState>,
    /// One for each interaction of each binding.
    memories: Vec<Memory>,
    /// The binding that counts.
    pub(crate) chosen: Option<usize>,
}

impl ActionState {
    fn new(action: &Action) -> Self {
        let interactions = action
            .bindings
            .iter()
            .map(|binding| binding.interactions.len());
        Self {
            enabled: action.enabled,
            awake: false,
            busy: false,
            held: false,
            value: Value::none(action.value),
            previous: Value::none(action.value),
            edges: Default::default(),
            memories: vec![Memory::default(); interactions.sum()],
            bindings: vec![BindingState::default(); action.bindings.len()],
            chosen: None,
        }
    }

    pub fn value(&self) -> Value {
        self.value
    }

    /// The value one step earlier.
    pub fn previous(&self) -> Value {
        self.previous
    }

    /// Whether it began and is not over, such as a key that is not held long enough yet.
    pub fn is_busy(&self) -> bool {
        self.busy
    }

    pub fn is_held(&self) -> bool {
        self.held
    }

    pub fn is_enabled(&self) -> bool {
        self.enabled
    }

    /// Whether it can be used: it and its map are on, and nothing keeps them quiet.
    pub fn is_awake(&self) -> bool {
        self.awake
    }

    pub fn was_started(&self, in_fixed: bool) -> bool {
        self.edges[in_fixed as usize].started
    }

    pub fn was_performed(&self, in_fixed: bool) -> bool {
        self.edges[in_fixed as usize].performed
    }

    pub fn was_pressed(&self, in_fixed: bool) -> bool {
        self.edges[in_fixed as usize].pressed
    }

    pub fn was_released(&self, in_fixed: bool) -> bool {
        self.edges[in_fixed as usize].released
    }

    fn mark(&mut self, change: impl Fn(&mut Edges)) {
        self.edges.iter_mut().for_each(change);
    }
}

pub(crate) struct MapState {
    pub map: Map,
    pub enabled: bool,
    pub actions: Vec<ActionState>,
}

impl MapState {
    fn is_open(&self, around: &Around) -> bool {
        let focus = around.focus;
        let suits = match self.map.context {
            Context::Game => !focus.interface,
            Context::Interface => focus.interface || focus.choices,
            Context::Always => true,
        };
        self.enabled && suits && !focus.typing && !around.deaf
    }
}

/// A control that is in use for something else.
#[derive(Clone, Copy)]
struct Hidden {
    device: DeviceId,
    control: ControlId,
    /// It is only for bindings with at least so many keys that are held with it.
    modifiers: usize,
}

/// What an evaluation looks at.
pub(crate) struct Around<'a> {
    pub devices: &'a Devices,
    pub usable: &'a [DeviceId],
    pub focus: Focus,
    /// Nobody hears anything, while a player chooses a new control.
    pub deaf: bool,
    pub delta: f32,
    /// The scheme that was chosen by hand, in lower case.
    pub scheme: Option<&'a str>,
}

pub struct Player {
    pub id: u32,
    pub(crate) enabled: bool,
    /// Devices that nobody else gets. Without any, the first player has all that are left.
    pub(crate) devices: Vec<DeviceId>,
    /// The scheme in use, by its place in the configuration.
    pub(crate) scheme: Option<usize>,
    pub(crate) by_hand: bool,
    pub(crate) maps: Vec<MapState>,
    /// Maps by their priority, highest first.
    order: Vec<usize>,
    pub(crate) overrides: Overrides,
    hidden: Vec<Hidden>,
}

impl Player {
    pub(crate) fn new(id: u32, maps: Vec<Map>, overrides: Overrides) -> Self {
        let mut player = Self {
            id,
            enabled: true,
            devices: Vec::new(),
            scheme: None,
            by_hand: false,
            maps: Vec::new(),
            order: Vec::new(),
            overrides,
            hidden: Vec::new(),
        };
        player.set_maps(maps);
        player
    }

    /// Other bindings for the same actions. What is on stays on.
    pub(crate) fn set_maps(&mut self, maps: Vec<Map>) {
        let mut order: Vec<usize> = (0..maps.len()).collect();
        order.sort_by_key(|index| std::cmp::Reverse(maps[*index].priority));
        self.order = order;
        let before = std::mem::take(&mut self.maps);
        self.maps = maps
            .into_iter()
            .map(|map| {
                let known = before.iter().find(|known| known.map.name == map.name);
                let mut actions: Vec<_> = map.actions.iter().map(ActionState::new).collect();
                for (state, action) in actions.iter_mut().zip(&map.actions) {
                    let known = known.and_then(|known| {
                        let index = known
                            .map
                            .actions
                            .iter()
                            .position(|other| other.id == action.id)?;
                        known.actions.get(index)
                    });
                    if let Some(known) = known {
                        state.enabled = known.enabled;
                    }
                }
                MapState {
                    enabled: known.map_or(map.enabled, |known| known.enabled),
                    actions,
                    map,
                }
            })
            .collect();
    }

    /// Devices that belong to this player alone.
    pub fn devices(&self) -> &[DeviceId] {
        &self.devices
    }

    pub fn action(&self, id: ActionId) -> &ActionState {
        &self.maps[id.0].actions[id.1]
    }

    /// Maps and whether each is on.
    pub fn maps(&self) -> impl Iterator<Item = (&str, bool)> {
        self.maps.iter().map(|map| (&*map.map.name, map.enabled))
    }

    /// All actions with their path, such as "Player/Jump".
    pub fn actions(&self) -> impl Iterator<Item = (&str, &ActionState)> {
        let all = self.maps.iter();
        all.flat_map(|map| {
            map.map
                .actions
                .iter()
                .map(|action| &*action.path)
                .zip(&map.actions)
        })
    }

    /// What each binding of an action says now, for tools: its id, its value after all
    /// processors, whether it counts as pressed, and whether it is the one that counts.
    pub fn bindings(&self, id: ActionId) -> Vec<Watched<'_>> {
        let map = &self.maps[id.0];
        let state = &map.actions[id.1];
        let bindings = map.map.actions[id.1].bindings.iter().zip(&state.bindings);
        let watched = bindings
            .enumerate()
            .map(|(index, (binding, known))| Watched {
                id: &binding.id,
                value: known.value,
                on: known.on,
                counts: state.chosen == Some(index),
            });
        watched.collect()
    }

    pub(crate) fn forget_edges(&mut self, in_fixed: bool) {
        let actions = self.maps.iter_mut().flat_map(|map| &mut map.actions);
        actions.for_each(|action| action.edges[in_fixed as usize] = Edges::default());
    }

    /// Ends everything that goes on.
    pub(crate) fn cancel_all(&mut self, events: &mut Vec<InputEvent>) {
        for map in &mut self.maps {
            for (action, state) in map.map.actions.iter().zip(&mut map.actions) {
                Teller {
                    player: self.id,
                    action,
                    events,
                }
                .cancel(state);
            }
        }
    }

    /// Something else was done with a control in this moment, such as closing a window
    /// with Escape. What it began is taken back, and it has to be let go first.
    pub(crate) fn take_back(&mut self, control: ControlId, events: &mut Vec<InputEvent>) {
        let maps = self
            .maps
            .iter_mut()
            .filter(|map| map.map.context != Context::Interface);
        for map in maps {
            for (action, state) in map.map.actions.iter().zip(&mut map.actions) {
                let sources = action
                    .bindings
                    .iter()
                    .flat_map(|binding| binding.sources.iter().flatten());
                let uses = sources.filter(|source| source.control == control).count() > 0;
                if !uses || !state.edges[0].started {
                    continue;
                }
                let id = self.id;
                events.retain(|event| !matches!(event, InputEvent::Action(event) if event.player == id && event.path == action.path));
                let enabled = state.enabled;
                *state = ActionState::new(action);
                state.enabled = enabled;
            }
        }
    }

    /// Whether an action can be used now that could not be the last time.
    pub(crate) fn wakes(&self, around: &Around) -> bool {
        let mut open = self
            .maps
            .iter()
            .filter(|map| self.enabled && map.is_open(around));
        open.any(|map| {
            map.actions
                .iter()
                .any(|action| action.enabled && !action.awake)
        })
    }

    pub(crate) fn evaluate(&mut self, around: &Around, events: &mut Vec<InputEvent>) {
        let mut hidden = std::mem::take(&mut self.hidden);
        hidden.clear();
        let player_on = self.enabled;
        let is_open = |map: &MapState| player_on && map.is_open(around);
        // "Ctrl and S" is not S.
        for map in self.maps.iter().filter(|map| is_open(map)) {
            let bindings = map.map.actions.iter().flat_map(|action| &action.bindings);
            for binding in
                bindings.filter(|binding| binding.modifiers() > 0 && is_in_scheme(binding, around))
            {
                let (last, others) = binding
                    .sources
                    .split_last()
                    .expect("modifiers are more than none");
                let held = |source: &crate::path::Source| {
                    devices_of(around, source.control).any(|device| source.read(device).is_on())
                };
                if others.iter().flatten().all(held) {
                    let control = last.expect("it cannot be missing").control;
                    hidden.extend(devices_of(around, control).map(|device| Hidden {
                        device: device.id,
                        control,
                        modifiers: binding.modifiers(),
                    }));
                }
            }
        }
        for index in &self.order {
            let map = &mut self.maps[*index];
            let open = is_open(map);
            let game = map.map.context == Context::Game;
            for (action, state) in map.map.actions.iter().zip(&mut map.actions) {
                let mut teller = Teller {
                    player: self.id,
                    action,
                    events,
                };
                if !open || !state.enabled {
                    teller.cancel(state);
                    continue;
                }
                teller.update(state, around, &hidden, game);
            }
            if open && map.map.takes {
                let bindings = map.map.actions.iter().flat_map(|action| &action.bindings);
                let sources = bindings.flat_map(|binding| binding.sources.iter().flatten());
                for source in sources {
                    let used = devices_of(around, source.control)
                        .filter(|device| source.read(device).amount() > IN_USE);
                    hidden.extend(used.map(|device| Hidden {
                        device: device.id,
                        control: source.control,
                        modifiers: usize::MAX,
                    }));
                }
            }
        }
        self.hidden = hidden;
    }
}

fn devices_of<'a>(around: &'a Around, control: ControlId) -> impl Iterator<Item = &'a Device> {
    let usable = around
        .usable
        .iter()
        .filter_map(|id| around.devices.get(*id));
    usable.filter(move |device| device.connected && device.layout == control.kind)
}

fn is_in_scheme(binding: &Binding, around: &Around) -> bool {
    let Some(scheme) = around.scheme else {
        return true;
    };
    binding.groups.is_empty() || binding.groups.iter().any(|group| group == scheme)
}

/// Works out one action and tells what happens to it.
struct Teller<'a> {
    player: u32,
    action: &'a Action,
    events: &'a mut Vec<InputEvent>,
}

impl Teller<'_> {
    fn tell(&mut self, phase: Phase, value: Value) {
        self.events.push(InputEvent::Action(ActionEvent {
            player: self.player,
            path: Arc::clone(&self.action.path),
            action: Arc::clone(&self.action.name),
            phase,
            value,
        }));
    }

    fn cancel(&mut self, state: &mut ActionState) {
        if !std::mem::take(&mut state.awake) {
            state.previous = state.value;
            return;
        }
        state.previous = state.value;
        state.value = Value::none(self.action.value);
        state.chosen = None;
        self.end(state);
        state.bindings.fill(BindingState::default());
        state.memories.fill(Memory::default());
    }

    fn end(&mut self, state: &mut ActionState) {
        if std::mem::take(&mut state.held) {
            state.mark(|edges| edges.released = true);
        }
        if std::mem::take(&mut state.busy) {
            self.tell(Phase::Canceled, state.value);
        }
    }

    fn perform(&mut self, state: &mut ActionState, value: Value) {
        state.mark(|edges| edges.performed = true);
        self.tell(Phase::Performed, value);
    }

    /// What the controls of a binding say, without those that something else uses, and
    /// whether there are such.
    fn read(binding: &Binding, around: &Around, hidden: &[Hidden], game: bool) -> (Value, bool) {
        let modifiers = binding.modifiers();
        let mut blocked = false;
        let mut one = |source: &Option<crate::path::Source>| {
            let Some(source) = source else {
                // One that is not there does not have to be held.
                return Value::from(modifiers > 0);
            };
            let mut strongest = Value::none(around.devices.control(source.control).kind);
            for device in devices_of(around, source.control) {
                let value = source.read(device);
                if value.amount() == 0.0 {
                    continue;
                }
                if game && device.is_covered(source.control.index) {
                    blocked = true;
                    continue;
                }
                let taken = |other: &Hidden| {
                    other.device == device.id
                        && other.control == source.control
                        && other.modifiers > modifiers
                };
                if hidden.iter().any(taken) {
                    blocked = true;
                    continue;
                }
                if value.amount() > strongest.amount() {
                    strongest = value;
                }
            }
            strongest
        };
        let value = match &binding.composite {
            None => one(&binding.sources[0]),
            Some(composite) => {
                let mut values = [Value::default(); MOST_PARTS];
                let count = binding.sources.len();
                for (value, source) in values.iter_mut().zip(&binding.sources) {
                    *value = one(source);
                }
                composite.join(&values[..count])
            }
        };
        (value, blocked)
    }

    fn update(&mut self, state: &mut ActionState, around: &Around, hidden: &[Hidden], game: bool) {
        let action = self.action;
        let woke = !std::mem::replace(&mut state.awake, true);
        // Something that was held before does not press a button now.
        let is_press = action.kind == ActionKind::Button;
        let (mut busy, mut performed, mut moves) = (false, false, false);
        let mut best = Value::none(action.value);
        let mut chosen = None;
        let mut memories = state.memories.iter_mut();
        for (index, binding) in action.bindings.iter().enumerate() {
            let known = &mut state.bindings[index];
            let (raw, blocked) = match is_in_scheme(binding, around) {
                true => Self::read(binding, around, hidden, game),
                false => (Value::none(ValueKind::Bool), false),
            };
            let needs_press = is_press || !binding.interactions.is_empty();
            if needs_press {
                known.stale = blocked || ((known.stale || woke) && raw.amount() > LET_GO);
            }
            let mut value = match known.stale {
                true => Value::none(raw.kind()),
                false => raw,
            };
            for processor in binding.processors.iter().chain(&action.processors) {
                value = processor.apply(value, around.delta);
            }
            let value = value.map(|way| way * action.tuning).to(match is_press {
                // The state of a trigger that is a button can still be read.
                true if action.value == ValueKind::Bool => ValueKind::Number,
                _ => action.value,
            });
            let was = known.on;
            let limit = if was { LET_GO } else { PRESSED };
            known.on = value.amount() > limit || (!was && value.amount() >= limit);
            let changed = value.vec3() != known.value.vec3();
            known.value = value;
            if action.kind == ActionKind::PassThrough {
                if changed || (binding.moves && value.amount() > 0.0) {
                    state.previous = state.value;
                    state.value = value;
                    if known.on && !was {
                        state
                            .edges
                            .iter_mut()
                            .for_each(|edges| edges.pressed = true);
                    }
                    if was && !known.on {
                        state
                            .edges
                            .iter_mut()
                            .for_each(|edges| edges.released = true);
                    }
                    state
                        .edges
                        .iter_mut()
                        .for_each(|edges| edges.performed = true);
                    self.tell(Phase::Performed, value);
                }
                busy |= known.on;
                continue;
            }
            if value.amount() > best.amount() {
                best = value;
                chosen = Some(index);
                moves = binding.moves;
            }
            let now = Moment {
                on: known.on,
                was,
                delta: around.delta,
            };
            if binding.interactions.is_empty() {
                busy |= if is_press {
                    known.on
                } else {
                    value.amount() > 0.0
                };
            }
            for interaction in &binding.interactions {
                let memory = memories.next().expect("there is one for each");
                performed |= interaction.step(now, memory);
                busy |= memory.busy;
            }
        }
        if action.kind == ActionKind::PassThrough {
            state.held = busy;
            return;
        }
        state.previous = state.value;
        state.value = if is_press {
            best.to(action.value)
        } else {
            best
        };
        // What was let go is still known as the last one, for "press E".
        state.chosen = chosen.or(state.chosen);
        let has_interactions = !state.memories.is_empty();
        if busy || performed {
            if !std::mem::replace(&mut state.busy, true) {
                state.mark(|edges| edges.started = true);
                self.tell(Phase::Started, state.value);
                performed |= !has_interactions;
            }
            let follows = !is_press && (state.value != state.previous || moves);
            performed |= follows && (state.held || !has_interactions);
            // Without interactions of its own, a second key does the same as the first.
            if performed {
                if is_press || !state.held {
                    state.mark(|edges| edges.pressed = true);
                }
                state.held = true;
                self.perform(state, state.value);
            }
        }
        if !busy {
            self.end(state);
        }
    }
}

/// Which scheme fits a kind of device best: the one in use, if it has it.
pub(crate) fn scheme_for(
    kind: &DeviceKind,
    schemes: &[crate::config::SchemeConfig],
    now: Option<usize>,
) -> Option<usize> {
    let fits = |index: &usize| schemes.get(*index).is_some_and(|scheme| scheme.has(kind));
    now.filter(fits).or_else(|| (0..schemes.len()).find(fits))
}
