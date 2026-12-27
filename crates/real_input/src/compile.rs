//! Turns the names in a configuration into numbers of controls, so that nothing has to
//! be looked up while the game runs.

use std::collections::HashMap;
use std::sync::Arc;

use real_engine::prelude::*;

use crate::composite::{self, Composite};
use crate::config::{
    ActionConfig, ActionKind, BindingConfig, Context, InputConfig, MapConfig, Problem,
};
use crate::device::Devices;
use crate::interaction::{self, Interaction};
use crate::path::Source;
use crate::processor::{self, Processor};
use crate::saved::Overrides;
use crate::step::{Register, Step};
use crate::value::ValueKind;

/// How many controls a composite can join.
pub(crate) const MOST_PARTS: usize = 8;

/// The kinds of processors, interactions and composites there are.
pub struct Kinds {
    pub processors: Register<dyn Processor>,
    pub interactions: Register<dyn Interaction>,
    pub composites: Register<dyn Composite>,
}

impl Default for Kinds {
    fn default() -> Self {
        Self {
            processors: processor::builtin(),
            interactions: interaction::builtin(),
            composites: composite::builtin(),
        }
    }
}

pub(crate) struct Binding {
    pub id: String,
    /// One for each part, or a single one. A part that may be missing has none.
    pub sources: Vec<Option<Source>>,
    pub composite: Option<Arc<dyn Composite>>,
    /// Lower case.
    pub groups: Vec<String>,
    pub interactions: Vec<Arc<dyn Interaction>>,
    pub processors: Vec<Arc<dyn Processor>>,
    /// It tells movements, which count anew each time.
    pub moves: bool,
}

impl Binding {
    /// How many others have to be held for its last control.
    pub fn modifiers(&self) -> usize {
        let hides = self
            .composite
            .as_ref()
            .is_some_and(|composite| composite.hides_alone());
        if hides {
            self.sources.iter().flatten().count() - 1
        } else {
            0
        }
    }
}

pub(crate) struct Action {
    pub id: String,
    pub name: Arc<str>,
    /// With its map: "Player/Jump".
    pub path: Arc<str>,
    pub kind: ActionKind,
    pub value: ValueKind,
    pub enabled: bool,
    pub processors: Vec<Arc<dyn Processor>>,
    /// What the player set: faster, slower or turned around.
    pub tuning: Vec3,
    pub bindings: Vec<Binding>,
}

pub(crate) struct Map {
    pub name: Arc<str>,
    pub context: Context,
    pub priority: i32,
    pub takes: bool,
    pub enabled: bool,
    pub actions: Vec<Action>,
}

/// Where an action is: its map, and its place there.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ActionId(pub(crate) usize, pub(crate) usize);

/// Finds actions by "Player/Jump" or just "Jump", and maps, without looking at capitals.
#[derive(Default)]
pub(crate) struct Lookup {
    actions: HashMap<String, ActionId>,
    maps: HashMap<String, usize>,
}

impl Lookup {
    pub fn new(config: &InputConfig) -> Self {
        let mut found = Self::default();
        for (map_index, map) in config.maps.iter().enumerate() {
            for name in [map.name.clone(), map.name.to_lowercase()] {
                found.maps.entry(name).or_insert(map_index);
            }
            for (index, action) in map.actions.iter().enumerate() {
                let path = format!("{}/{}", map.name, action.name);
                for name in [
                    &path,
                    &path.to_lowercase(),
                    &action.name,
                    &action.name.to_lowercase(),
                ] {
                    let id = ActionId(map_index, index);
                    found.actions.entry(name.clone()).or_insert(id);
                }
            }
        }
        found
    }

    pub fn action(&self, name: &str) -> Option<ActionId> {
        let exact = self.actions.get(name);
        exact
            .or_else(|| self.actions.get(&name.to_lowercase()))
            .copied()
    }

    pub fn map(&self, name: &str) -> Option<usize> {
        let exact = self.maps.get(name);
        exact
            .or_else(|| self.maps.get(&name.to_lowercase()))
            .copied()
    }
}

/// Makes everything that is right, and collects what is wrong.
pub(crate) struct Compiler<'a> {
    pub kinds: &'a Kinds,
    pub devices: &'a mut Devices,
    pub overrides: &'a Overrides,
    pub problems: &'a mut Vec<Problem>,
}

impl Compiler<'_> {
    pub fn maps(&mut self, config: &InputConfig) -> Vec<Map> {
        config.maps.iter().map(|map| self.map(map)).collect()
    }

    fn map(&mut self, map: &MapConfig) -> Map {
        Map {
            name: map.name.as_str().into(),
            context: map.context,
            priority: map.priority,
            takes: map.takes,
            enabled: map.enabled,
            actions: map
                .actions
                .iter()
                .map(|action| self.action(map, action))
                .collect(),
        }
    }

    fn say(&mut self, place: &str, message: String) {
        let place = place.to_string();
        self.problems.push(Problem { place, message });
    }

    fn steps<T: ?Sized>(
        &mut self,
        register: &Register<T>,
        steps: &[Step],
        place: &str,
    ) -> Vec<Arc<T>> {
        let mut made = Vec::with_capacity(steps.len());
        for step in steps {
            match register.make(step) {
                Ok(step) => made.push(step),
                Err(message) => self.say(place, message),
            }
        }
        made
    }

    fn action(&mut self, map: &MapConfig, action: &ActionConfig) -> Action {
        let path = format!("{}/{}", map.name, action.name);
        let kinds = self.kinds;
        // Those of the action are for all bindings that have none of their own.
        let interactions = self.steps(&kinds.interactions, &action.interactions, &path);
        let mut bindings = Vec::new();
        for binding in &action.bindings {
            match self.binding(binding, &path) {
                Ok(Some(mut made)) => {
                    if binding.interactions.is_empty() {
                        made.interactions.clone_from(&interactions);
                    }
                    bindings.push(made);
                }
                Ok(None) => {}
                Err(message) => self.say(&path, message),
            }
        }
        let tuning = self.overrides.actions.get(&action.id);
        Action {
            id: action.id.clone(),
            name: action.name.as_str().into(),
            processors: self.steps(&kinds.processors, &action.processors, &path),
            tuning: tuning.map_or(Vec3::ONE, |tuning| tuning.factor()),
            path: path.into(),
            kind: action.kind,
            value: action.value,
            enabled: action.enabled,
            bindings,
        }
    }

    fn source(
        &mut self,
        id: &str,
        part: Option<&str>,
        control: &str,
    ) -> Result<Option<Source>, String> {
        let control = self.overrides.binding(id, part).unwrap_or(control);
        if control.is_empty() {
            return Ok(None);
        }
        Source::parse(control, self.devices).map(Some)
    }

    /// Nothing if the player took all controls away.
    fn binding(&mut self, binding: &BindingConfig, place: &str) -> Result<Option<Binding>, String> {
        let kinds = self.kinds;
        let mut composite = None;
        let mut sources = Vec::new();
        if binding.is_composite() {
            let made = kinds.composites.make(&binding.composite)?;
            let known = made.parts();
            if known.len() > MOST_PARTS {
                return Err(format!("`{}` has too many parts", binding.composite.name));
            }
            if let Some(wrong) = binding
                .parts
                .keys()
                .find(|name| !known.iter().any(|(part, _)| part == name))
            {
                return Err(format!(
                    "`{}` has no part `{wrong}`",
                    binding.composite.name
                ));
            }
            for (part, needed) in known {
                let control = binding.parts.get(*part);
                if control.is_none() && *needed {
                    return Err(format!(
                        "`{}` needs a control for `{part}`",
                        binding.composite.name
                    ));
                }
                sources.push(self.source(
                    &binding.id,
                    Some(part),
                    control.map_or("", |control| control),
                )?);
            }
            // A key of its own is no use without what has to be held with it.
            if made.hides_alone()
                && known
                    .iter()
                    .zip(&sources)
                    .any(|((_, needed), source)| *needed && source.is_none())
            {
                return Ok(None);
            }
            composite = Some(made);
        } else {
            sources.push(self.source(&binding.id, None, &binding.control)?);
        }
        if sources.iter().all(Option::is_none) {
            return Ok(None);
        }
        let is_move = |source: &Source| self.devices.control(source.control).moves;
        Ok(Some(Binding {
            id: binding.id.clone(),
            moves: sources.iter().flatten().any(is_move),
            sources,
            composite,
            groups: binding
                .groups
                .iter()
                .map(|group| group.to_lowercase())
                .collect(),
            interactions: self.steps(&kinds.interactions, &binding.interactions, place),
            processors: self.steps(&kinds.processors, &binding.processors, place),
        }))
    }
}
