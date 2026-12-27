//! The file that says which actions there are and which controls belong to them.

use std::collections::{BTreeMap, HashSet};

use serde::{Deserialize, Serialize};

use crate::device::DeviceKind;
use crate::step::Step;
use crate::value::ValueKind;

/// What this engine writes. Older files are brought up to date when they are read.
pub const VERSION: u32 = 1;

/// When actions are worked out.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum UpdateMode {
    /// Once for each picture.
    #[default]
    Frame,
    /// At each fixed step, for games whose rules all run in `fixed_update`.
    Fixed,
    /// After each change of a control, so that nothing is ever joined together.
    Events,
}

/// When a map can be used.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Context {
    /// Rests while a window of the interface is open.
    #[default]
    Game,
    /// Moves through the interface, by its actions Navigate, Submit, Cancel, Scroll,
    /// Next tab and Previous tab.
    Interface,
    /// Both, such as a key for pictures.
    Always,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ActionKind {
    /// Pressed or not.
    #[default]
    Button,
    /// Follows the control, such as walking.
    Value,
    /// Tells every change of every control, without choosing one.
    PassThrough,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct InputConfig {
    pub version: u32,
    pub update: UpdateMode,
    /// Two players may use the same device, such as two halves of a keyboard.
    pub share_devices: bool,
    pub maps: Vec<MapConfig>,
    pub schemes: Vec<SchemeConfig>,
}

impl Default for InputConfig {
    fn default() -> Self {
        Self {
            version: VERSION,
            update: UpdateMode::Frame,
            share_devices: false,
            maps: Vec::new(),
            schemes: Vec::new(),
        }
    }
}

/// Actions that are used together, such as those for walking or driving.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct MapConfig {
    /// Never changes, so that the name can.
    pub id: String,
    pub name: String,
    pub context: Context,
    /// The larger one comes first.
    pub priority: i32,
    /// Controls in use here do nothing in maps with less priority.
    pub takes: bool,
    /// On when the game starts.
    pub enabled: bool,
    pub actions: Vec<ActionConfig>,
}

impl Default for MapConfig {
    fn default() -> Self {
        Self {
            id: String::new(),
            name: String::new(),
            context: Context::Game,
            priority: 0,
            takes: false,
            enabled: true,
            actions: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ActionConfig {
    pub id: String,
    pub name: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub description: String,
    pub kind: ActionKind,
    pub value: ValueKind,
    pub enabled: bool,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub interactions: Vec<Step>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub processors: Vec<Step>,
    pub bindings: Vec<BindingConfig>,
}

impl Default for ActionConfig {
    fn default() -> Self {
        Self {
            id: String::new(),
            name: String::new(),
            description: String::new(),
            kind: ActionKind::Button,
            value: ValueKind::Bool,
            enabled: true,
            interactions: Vec::new(),
            processors: Vec::new(),
            bindings: Vec::new(),
        }
    }
}

/// One way to use an action: a control, or a composite with a control for each part.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct BindingConfig {
    pub id: String,
    /// Such as "keyboard/space". Empty for a composite.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub control: String,
    #[serde(skip_serializing_if = "is_no_step")]
    pub composite: Step,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub parts: BTreeMap<String, String>,
    /// Schemes that it belongs to. None is all of them.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub groups: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub interactions: Vec<Step>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub processors: Vec<Step>,
}

fn is_no_step(step: &Step) -> bool {
    step.name.is_empty()
}

impl BindingConfig {
    pub fn is_composite(&self) -> bool {
        !self.composite.name.is_empty()
    }

    /// Its controls, each with the name of its part.
    pub fn controls(&self) -> Vec<(Option<&str>, &str)> {
        match self.is_composite() {
            true => {
                let parts = self.parts.iter();
                parts
                    .map(|(part, control)| (Some(&**part), &**control))
                    .collect()
            }
            false => vec![(None, &*self.control)],
        }
    }
}

/// Devices that a player uses together, such as keyboard and mouse.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct SchemeConfig {
    pub id: String,
    /// Bindings name it in their groups.
    pub name: String,
    pub needs: Vec<DeviceKind>,
    /// Used too if they are there.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub may: Vec<DeviceKind>,
}

impl SchemeConfig {
    pub fn has(&self, kind: &DeviceKind) -> bool {
        self.needs.contains(kind) || self.may.contains(kind)
    }
}

/// Something wrong with a file. The rest of it works.
#[derive(Debug, Clone, PartialEq)]
pub struct Problem {
    /// Such as "Player/Jump".
    pub place: String,
    pub message: String,
}

impl std::fmt::Display for Problem {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self.place.is_empty() {
            true => f.write_str(&self.message),
            false => write!(f, "{}: {}", self.place, self.message),
        }
    }
}

/// Finds a free id that is made from a name.
fn new_id(name: &str, taken: &mut HashSet<String>) -> String {
    let word: String = name
        .to_lowercase()
        .chars()
        .map(|letter| {
            if letter.is_alphanumeric() {
                letter
            } else {
                '-'
            }
        })
        .collect();
    let numbered = (2..).map(|number| format!("{word}-{number}"));
    let mut ids = std::iter::once(word.clone()).chain(numbered);
    let id = ids.find(|id| !taken.contains(id)).unwrap_or(word);
    taken.insert(id.clone());
    id
}

impl InputConfig {
    pub fn read(text: &str) -> Result<Self, String> {
        let mut config: Self = ron::from_str(text).map_err(|error| error.to_string())?;
        if config.version > VERSION {
            let version = config.version;
            return Err(format!(
                "this file has version {version}, from a newer editor"
            ));
        }
        // Nothing changed its meaning yet. A later version does its work here, one step
        // for each version in between.
        config.version = VERSION;
        config.fill_ids();
        Ok(config)
    }

    pub fn write(&self) -> Result<String, String> {
        let look = ron::ser::PrettyConfig::default().struct_names(false);
        ron::ser::to_string_pretty(self, look).map_err(|error| error.to_string())
    }

    /// Gives an id to everything that has none. They stay the same for the same file.
    pub fn fill_ids(&mut self) {
        let mut maps = HashSet::new();
        let mut actions = HashSet::new();
        let mut bindings = HashSet::new();
        let mut schemes = HashSet::new();
        for map in &self.maps {
            maps.insert(map.id.clone());
            for action in &map.actions {
                actions.insert(action.id.clone());
                bindings.extend(action.bindings.iter().map(|binding| binding.id.clone()));
            }
        }
        schemes.extend(self.schemes.iter().map(|scheme| scheme.id.clone()));
        for map in &mut self.maps {
            if map.id.is_empty() {
                map.id = new_id(&map.name, &mut maps);
            }
            for action in &mut map.actions {
                if action.id.is_empty() {
                    action.id = new_id(&format!("{} {}", map.name, action.name), &mut actions);
                }
                for binding in &mut action.bindings {
                    if binding.id.is_empty() {
                        let control = match binding.is_composite() {
                            true => &binding.composite.name,
                            false => &binding.control,
                        };
                        let name = format!("{} {control}", action.id);
                        binding.id = new_id(&name, &mut bindings);
                    }
                }
            }
        }
        for scheme in &mut self.schemes {
            if scheme.id.is_empty() {
                scheme.id = new_id(&scheme.name, &mut schemes);
            }
        }
    }

    /// Mistakes that can be seen without devices.
    pub fn problems(&self) -> Vec<Problem> {
        let mut found = Vec::new();
        let mut say = |place: &str, message: String| {
            found.push(Problem {
                place: place.into(),
                message,
            });
        };
        let mut maps = HashSet::new();
        let mut ids = HashSet::new();
        let schemes: HashSet<_> = self
            .schemes
            .iter()
            .map(|scheme| scheme.name.to_lowercase())
            .collect();
        for map in &self.maps {
            if map.name.trim().is_empty() {
                say("", "a map has no name".into());
            }
            if map.name.contains('/') {
                say(&map.name, "a name cannot contain `/`".into());
            }
            if !maps.insert(map.name.to_lowercase()) {
                say(&map.name, "there are two maps with this name".into());
            }
            let mut names = HashSet::new();
            for action in &map.actions {
                let place = format!("{}/{}", map.name, action.name);
                if action.name.trim().is_empty() {
                    say(&map.name, "an action has no name".into());
                }
                if !names.insert(action.name.to_lowercase()) {
                    say(&place, "there are two actions with this name".into());
                }
                for binding in &action.bindings {
                    if !ids.insert(&binding.id) && !binding.id.is_empty() {
                        say(&place, format!("two bindings have the id `{}`", binding.id));
                    }
                    let unknown = |group: &&String| !schemes.contains(&group.to_lowercase());
                    for group in binding.groups.iter().filter(unknown) {
                        say(&place, format!("there is no scheme `{group}`"));
                    }
                }
            }
        }
        for scheme in &self.schemes {
            if scheme.needs.is_empty() {
                say(&scheme.name, "a scheme needs at least one device".into());
            }
        }
        found
    }

    /// Two controls that do something in maps that can be on together: the control and
    /// both actions. For the editor, which shows them.
    pub fn conflicts(&self) -> Vec<(String, String, String)> {
        let mut used: Vec<(&str, usize, String)> = Vec::new();
        let mut found = Vec::new();
        for (index, map) in self.maps.iter().enumerate() {
            for action in &map.actions {
                let place = format!("{}/{}", map.name, action.name);
                for binding in &action.bindings {
                    if binding.composite.name == "together" {
                        continue;
                    }
                    for (_, control) in binding.controls() {
                        let same = used.iter().filter(|(other, ..)| *other == control);
                        for (_, map, other) in same {
                            // Maps for different things are meant to share keys.
                            if *map == index && *other != place && !control.is_empty() {
                                found.push((control.into(), other.clone(), place.clone()));
                            }
                        }
                        used.push((control, index, place.clone()));
                    }
                }
            }
        }
        found
    }

    /// Walking, looking, jumping and the interface for keyboard and mouse, gamepad and
    /// touch: what a new project starts with.
    pub fn usual() -> Self {
        Self::read(include_str!("usual.input.ron")).expect("a test reads it")
    }
}
