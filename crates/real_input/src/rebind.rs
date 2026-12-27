//! A player chooses other controls while the game runs.

use crate::actions::Actions;
use crate::compile::ActionId;
use crate::config::{BindingConfig, Context};
use crate::device::{ControlId, DeviceId, DeviceKind, Report};
use crate::event::{InputEvent, Outcome, Rebound};
use crate::path::{shown, Source};
use crate::saved::{place, Overrides, Tuning};
use crate::value::{ValueKind, PRESSED};

/// How long the game waits for a new control, in seconds.
const PATIENCE: f32 = 8.0;

/// What happens when another action has the control already.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum OnConflict {
    /// Take it, and say who else has it.
    #[default]
    Warn,
    /// Keep the old one.
    Refuse,
    /// Take it without a word.
    Allow,
    /// The other action gets the control that this one had.
    Swap,
}

impl OnConflict {
    pub const ALL: [(&'static str, Self); 4] = [
        ("warn", Self::Warn),
        ("refuse", Self::Refuse),
        ("allow", Self::Allow),
        ("swap", Self::Swap),
    ];

    pub fn named(name: &str) -> Result<Self, String> {
        let found = Self::ALL.iter().find(|(known, _)| *known == name);
        found
            .map(|(_, rule)| *rule)
            .ok_or_else(|| format!("`{name}` is not one of warn, refuse, allow and swap"))
    }
}

/// Which control should change, and how.
#[derive(Debug, Clone, PartialEq)]
pub struct Rebind {
    pub player: u32,
    pub action: String,
    /// The part of a composite, such as "up".
    pub part: Option<String>,
    /// The scheme whose binding is meant. Without one it is the scheme in use.
    pub scheme: Option<String>,
    pub on_conflict: OnConflict,
    /// This control ends the waiting without a change.
    pub cancel: String,
    pub patience: f32,
}

impl Rebind {
    pub fn new(action: &str) -> Self {
        Self {
            player: 1,
            action: action.into(),
            part: None,
            scheme: None,
            on_conflict: OnConflict::Warn,
            cancel: "keyboard/escape".into(),
            patience: PATIENCE,
        }
    }
}

/// A control of an action, for settings menus and tools.
#[derive(Debug, Clone, PartialEq)]
pub struct Shown {
    pub binding: String,
    pub part: Option<String>,
    /// "keyboard/space", or nothing if the player took it away.
    pub control: String,
    /// "Space"
    pub text: String,
    pub groups: Vec<String>,
    /// Whether the player changed it.
    pub changed: bool,
}

/// Waiting for a control.
pub(crate) struct Waiting {
    ask: Rebind,
    id: ActionId,
    binding: String,
    /// Devices it may come from.
    kinds: Vec<DeviceKind>,
    /// It takes a whole stick, not only one direction.
    whole: bool,
    left: f32,
    cancel: Option<Source>,
    /// It is over, and this control still has to be let go.
    done: Option<(DeviceId, ControlId)>,
}

impl Actions {
    fn binding_configs(&self, id: ActionId) -> &[BindingConfig] {
        &self.config().maps[id.0].actions[id.1].bindings
    }

    /// The controls of an action as this player has them.
    pub fn controls(&self, player: u32, action: &str) -> Result<Vec<Shown>, String> {
        let id = self.find(action)?;
        let overrides = &self.player(player)?.overrides;
        let mut found = Vec::new();
        for binding in self.binding_configs(id) {
            for (part, usual) in binding.controls() {
                let changed = overrides.binding(&binding.id, part);
                let control = changed.unwrap_or(usual);
                found.push(Shown {
                    binding: binding.id.clone(),
                    part: part.map(String::from),
                    text: shown(control),
                    control: control.into(),
                    groups: binding.groups.clone(),
                    changed: changed.is_some(),
                });
            }
        }
        Ok(found)
    }

    /// What to write on the screen for an action, for the devices that the player uses
    /// now: "Space", "A" or "W A S D".
    pub fn prompt(&self, player: u32, action: &str) -> Result<String, String> {
        let scheme = self.scheme(player)?.map(str::to_lowercase);
        let controls = self.controls(player, action)?;
        let fits = |one: &&Shown| {
            let groups = &one.groups;
            let named =
                |scheme: &String| groups.iter().any(|group| group.to_lowercase() == *scheme);
            !one.control.is_empty() && (groups.is_empty() || scheme.as_ref().is_none_or(named))
        };
        let Some(first) = controls.iter().find(fits) else {
            return Ok(String::new());
        };
        let same = controls
            .iter()
            .filter(|one| one.binding == first.binding && !one.control.is_empty());
        // Parts are kept by their names, but people read W A S D.
        let order = [
            "modifier",
            "second modifier",
            "up",
            "left",
            "down",
            "right",
            "negative",
            "positive",
        ];
        let rank = |one: &Shown| {
            order
                .iter()
                .position(|part| Some(*part) == one.part.as_deref())
                .unwrap_or(order.len())
        };
        let mut same: Vec<_> = same.collect();
        same.sort_by_key(|one| rank(one));
        let is_chord = same
            .iter()
            .any(|one| one.part.as_deref() == Some("modifier"));
        let texts: Vec<_> = same.iter().map(|one| &*one.text).collect();
        Ok(texts.join(if is_chord { " + " } else { " " }))
    }

    fn wanted_binding(&self, ask: &Rebind) -> Result<(ActionId, BindingConfig), String> {
        let id = self.find(&ask.action)?;
        let scheme = match &ask.scheme {
            Some(scheme) => Some(scheme.to_lowercase()),
            None => self.scheme(ask.player)?.map(str::to_lowercase),
        };
        let fits = |binding: &&BindingConfig| {
            let part = ask.part.as_ref();
            let has_part = part.map_or(!binding.is_composite(), |part| {
                binding.parts.contains_key(part)
            });
            let mut groups = binding.groups.iter().map(|group| group.to_lowercase());
            has_part
                && scheme.as_ref().is_none_or(|scheme| {
                    binding.groups.is_empty() || groups.any(|group| group == *scheme)
                })
        };
        let found = self.binding_configs(id).iter().find(fits).cloned();
        let found = found.ok_or_else(|| match &ask.part {
            Some(part) => format!("`{}` has no control for `{part}` here", ask.action),
            None => format!(
                "`{}` has no control of its own here. Say which part if it is made of several",
                ask.action
            ),
        })?;
        Ok((id, found))
    }

    /// Waits for the next control that the player uses. Everything else is deaf until
    /// then. [`InputEvent::Rebound`] says how it ended.
    pub fn start_rebinding(&mut self, ask: Rebind) -> Result<(), String> {
        self.player(ask.player)?;
        let (id, binding) = self.wanted_binding(&ask)?;
        let schemes = &self.config().schemes;
        let named = |name: &String| {
            schemes
                .iter()
                .find(|scheme| scheme.name.eq_ignore_ascii_case(name))
        };
        let schemes = binding.groups.iter().filter_map(named);
        let kinds = schemes.flat_map(|scheme| scheme.needs.iter().chain(&scheme.may).cloned());
        let kinds = kinds.collect();
        let action = &self.config().maps[id.0].actions[id.1];
        let wants_way = matches!(action.value, ValueKind::Vec2 | ValueKind::Vec3);
        let whole = wants_way && ask.part.is_none();
        let cancel = Source::parse(&ask.cancel, &mut self.devices).ok();
        self.waiting = Some(Waiting {
            left: ask.patience,
            binding: binding.id,
            ask,
            id,
            kinds,
            whole,
            cancel,
            done: None,
        });
        Ok(())
    }

    /// Whether the game waits for a new control right now.
    pub fn is_rebinding(&self) -> bool {
        self.waiting.is_some()
    }

    pub fn cancel_rebinding(&mut self) {
        if let Some(waiting) = self.waiting.take().filter(|waiting| waiting.done.is_none()) {
            self.tell_rebound(&waiting, Outcome::Canceled, String::new(), Vec::new());
        }
    }

    fn tell_rebound(
        &mut self,
        waiting: &Waiting,
        outcome: Outcome,
        control: String,
        conflicts: Vec<String>,
    ) {
        let action = std::sync::Arc::clone(
            &self.players[0].maps[waiting.id.0].map.actions[waiting.id.1].path,
        );
        self.events.push(InputEvent::Rebound(Rebound {
            player: waiting.ask.player,
            action,
            outcome,
            control,
            conflicts,
        }));
    }

    /// Looks whether a report is the control that was waited for.
    pub(crate) fn listen(&mut self, report: &Report) {
        let Report::Set(device, control, value) = *report else {
            return;
        };
        let Some(mut waiting) = self.waiting.take_if(|waiting| waiting.done.is_none()) else {
            return;
        };
        let known = self.devices.control(control);
        // The mouse never quite rests, but its wheel does.
        let is_wheel = known.moves && known.name == "scroll";
        let usable = self.usable(waiting.ask.player).contains(&device);
        let kind = self.devices.kind(control);
        let fits = usable
            && !known.place
            && (is_wheel || !known.moves)
            && value.amount() >= PRESSED
            && (waiting.kinds.is_empty() || waiting.kinds.contains(kind));
        let cancels = waiting
            .cancel
            .is_some_and(|source| source.control == control)
            && value.amount() >= PRESSED;
        if cancels {
            self.tell_rebound(&waiting, Outcome::Canceled, String::new(), Vec::new());
        } else if fits
            && !(waiting.whole && matches!(value.kind(), ValueKind::Bool | ValueKind::Number))
        {
            let source = match waiting.whole {
                true => Source {
                    control,
                    part: crate::path::Part::Whole,
                },
                false => Source::strongest(control, value),
            };
            let path = source.path(&self.devices);
            let (outcome, conflicts) = self.take_control(&waiting, &path);
            self.tell_rebound(&waiting, outcome, path, conflicts);
        } else {
            self.waiting = Some(waiting);
            return;
        }
        waiting.done = Some((device, control));
        self.waiting = Some(waiting);
    }

    /// Counts the time, and ends the silence once the control was let go.
    pub(crate) fn wait(&mut self, delta: f32) {
        let Some(waiting) = &mut self.waiting else {
            return;
        };
        match waiting.done {
            None => {
                waiting.left -= delta;
                if waiting.left > 0.0 {
                    return;
                }
                let waiting = self.waiting.take().expect("it was there above");
                self.tell_rebound(&waiting, Outcome::TimedOut, String::new(), Vec::new());
            }
            Some((device, control)) => {
                let device = self.devices.get(device).filter(|device| device.connected);
                let held = device.is_some_and(|device| device.value(control.index).amount() > 0.0);
                if !held || self.devices.control(control).moves {
                    self.waiting = None;
                }
            }
        }
    }

    /// Other actions of this player that use a control when this one can be used too.
    fn conflicts_with(&self, waiting: &Waiting, path: &str) -> Vec<(String, String)> {
        let own = self.config().maps[waiting.id.0].context;
        let Ok(player) = self.player(waiting.ask.player) else {
            return Vec::new();
        };
        let mut found = Vec::new();
        for map in &self.config().maps {
            let together =
                map.context == own || map.context == Context::Always || own == Context::Always;
            for action in map.actions.iter().filter(|_| together) {
                for binding in action
                    .bindings
                    .iter()
                    .filter(|binding| binding.composite.name != "together")
                {
                    for (part, usual) in binding.controls() {
                        let same =
                            binding.id == waiting.binding && part == waiting.ask.part.as_deref();
                        let control = player.overrides.binding(&binding.id, part).unwrap_or(usual);
                        if control == path && !same {
                            found.push((
                                format!("{}/{}", map.name, action.name),
                                place(&binding.id, part),
                            ));
                        }
                    }
                }
            }
        }
        found
    }

    fn take_control(&mut self, waiting: &Waiting, path: &str) -> (Outcome, Vec<String>) {
        let conflicts = self.conflicts_with(waiting, path);
        let names = || conflicts.iter().map(|(name, _)| name.clone()).collect();
        let rule = waiting.ask.on_conflict;
        if rule == OnConflict::Refuse && !conflicts.is_empty() {
            return (Outcome::Refused, names());
        }
        let own = place(&waiting.binding, waiting.ask.part.as_deref());
        if rule == OnConflict::Swap {
            let controls = self
                .controls(waiting.ask.player, &waiting.ask.action)
                .unwrap_or_default();
            let before = controls
                .iter()
                .find(|one| place(&one.binding, one.part.as_deref()) == own);
            let before = before.map(|one| one.control.clone()).unwrap_or_default();
            for (_, place) in &conflicts {
                self.bind(waiting.ask.player, place, &before);
            }
        }
        self.bind(waiting.ask.player, &own, path);
        self.rebuild();
        let told = if rule == OnConflict::Allow {
            Vec::new()
        } else {
            names()
        };
        (Outcome::Bound, told)
    }

    fn bind(&mut self, player: u32, place: &str, path: &str) {
        let usual = self
            .config()
            .maps
            .iter()
            .flat_map(|map| &map.actions)
            .flat_map(|action| &action.bindings);
        let mut usual = usual.flat_map(|binding| {
            let controls = binding.controls().into_iter();
            controls.map(|(part, control)| (crate::saved::place(&binding.id, part), control))
        });
        let is_usual = usual.any(|(known, control)| known == place && control == path);
        let Some(player) = self.players.iter_mut().find(|known| known.id == player) else {
            return;
        };
        match is_usual {
            true => player.overrides.bindings.remove(place),
            false => player.overrides.bindings.insert(place.into(), path.into()),
        };
    }

    /// Gives an action another control at once, or takes it away with an empty one.
    pub fn set_control(&mut self, ask: &Rebind, control: &str) -> Result<(), String> {
        let (_, binding) = self.wanted_binding(ask)?;
        let mut path = String::new();
        if !control.is_empty() {
            path = Source::parse(control, &mut self.devices)?.path(&self.devices);
        }
        self.bind(ask.player, &place(&binding.id, ask.part.as_deref()), &path);
        self.rebuild();
        Ok(())
    }

    /// Back to the controls of the game, for one action or for all.
    pub fn reset_controls(&mut self, player: u32, action: Option<&str>) -> Result<(), String> {
        let ids = match action {
            None => None,
            Some(action) => {
                let id = self.find(action)?;
                let bindings = self
                    .binding_configs(id)
                    .iter()
                    .map(|binding| binding.id.clone());
                Some((
                    self.config().maps[id.0].actions[id.1].id.clone(),
                    bindings.collect::<Vec<_>>(),
                ))
            }
        };
        let overrides = &mut self.player_mut(player)?.overrides;
        match ids {
            None => *overrides = Overrides::default(),
            Some((action, bindings)) => {
                overrides.actions.remove(&action);
                let of_it = |place: &String| {
                    let rest = |id: &String| place.strip_prefix(id.as_str());
                    bindings
                        .iter()
                        .filter_map(rest)
                        .any(|rest| rest.is_empty() || rest.starts_with('/'))
                };
                overrides.bindings.retain(|place, _| !of_it(place));
            }
        }
        self.rebuild();
        Ok(())
    }

    /// How strongly an action counts for this player.
    pub fn tuning(&self, player: u32, action: &str) -> Result<Tuning, String> {
        let id = self.find(action)?;
        let action = &self.config().maps[id.0].actions[id.1].id;
        Ok(self
            .player(player)?
            .overrides
            .actions
            .get(action)
            .cloned()
            .unwrap_or_default())
    }

    pub fn set_tuning(&mut self, player: u32, action: &str, tuning: Tuning) -> Result<(), String> {
        let id = self.find(action)?;
        let factor = tuning.factor();
        let action = self.config().maps[id.0].actions[id.1].id.clone();
        let player = self.player_mut(player)?;
        match tuning == Tuning::default() {
            true => player.overrides.actions.remove(&action),
            false => player.overrides.actions.insert(action, tuning),
        };
        player.maps[id.0].map.actions[id.1].tuning = factor;
        Ok(())
    }

    /// Everything the player changed, as text to keep.
    pub fn save_controls(&self, player: u32) -> Result<String, String> {
        Ok(self.player(player)?.overrides.write())
    }

    /// Takes what [`Self::save_controls`] gave. What the game does not know any more is
    /// kept, but does nothing.
    pub fn load_controls(&mut self, player: u32, text: &str) -> Result<(), String> {
        let mut read = Overrides::read(text)?;
        let known = read.bindings.len();
        let devices = &mut self.devices;
        read.bindings
            .retain(|_, control| control.is_empty() || Source::parse(control, devices).is_ok());
        if read.bindings.len() < known {
            log::warn!("saved controls name some that do not exist, so these actions keep their usual ones");
        }
        self.player_mut(player)?.overrides = read;
        self.rebuild();
        Ok(())
    }
}
