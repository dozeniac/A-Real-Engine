//! What players can do in a new project: the actions that its scripts ask for.

use std::collections::BTreeMap;

use real_input::InputConfig;

use crate::input::schemes_of;

/// Every action of every preset.
const ALL: &str = include_str!("../../templates/game.input.ron");
/// The map that moves through menus comes from the usual actions.
const MENUS: &str = "Interface";
const NOTE: &str = "\
// Actions of this game and the controls that belong to them. Change them in the editor
// under Input, or here. Scripts only know the names: actions.pressed(\"Jump\").
";

pub const FILE: &str = "game.input.ron";

/// The file for these scripts. Nothing if none of them asks for an action.
pub fn file(files: &BTreeMap<String, String>) -> Option<String> {
    let scripts = files
        .iter()
        .filter(|(name, _)| name.starts_with("scripts/"));
    let scripts: Vec<&String> = scripts.map(|(_, text)| text).collect();
    let is_used = |name: &str| {
        let quoted = format!("{name:?}");
        scripts.iter().any(|text| text.contains(&quoted))
    };
    let mut config = InputConfig::read(ALL).expect("the actions of the presets");
    for map in &mut config.maps {
        // Vehicles have the same names as planes, so their scripts say the map too.
        let name = map.name.clone();
        map.actions.retain(|action| {
            let path = format!("{name}/{}", action.name);
            is_used(&path) || (!matches!(&*name, "Vehicle" | "Plane") && is_used(&action.name))
        });
    }
    config.maps.retain(|map| !map.actions.is_empty());
    if config.maps.is_empty() {
        return None;
    }
    let schemes = config.clone();
    let actions = config.maps.iter_mut().flat_map(|map| &mut map.actions);
    for binding in actions.flat_map(|action| &mut action.bindings) {
        let control = binding.controls().first().map(|(_, path)| path.to_string());
        binding.groups = schemes_of(&schemes, &control.unwrap_or_default());
    }
    let usual = InputConfig::usual().maps.into_iter();
    config.maps.extend(usual.filter(|map| map.name == MENUS));
    config.fill_ids();
    let text = config.write().expect("actions can be written");
    Some(format!("{NOTE}{text}\n"))
}
