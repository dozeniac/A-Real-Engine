//! Actions of the game and their keys: reading, changing and watching them.

use real_input::{
    shown, ActionConfig, Actions, BindingConfig, DeviceKind, InputConfig, MapConfig, SchemeConfig,
};
use serde::de::DeserializeOwned;
use serde::Serialize;
use serde_json::{Map, Value};
use std::fmt::Write;

use super::tools::{done, text, Answer, Context};
use crate::input::{described, schemes_of, written};

const EVENTS: usize = 40;

/// A name or a path that is there already, without looking at capitals.
fn same(one: &str, other: &str) -> bool {
    one.eq_ignore_ascii_case(other)
}

fn json(value: &impl Serialize) -> String {
    serde_json::to_string(value).unwrap_or_default()
}

pub fn input_get(context: &mut Context, arguments: &Value) -> Answer {
    let workspace = context.workspace()?;
    workspace.sync_input();
    let page = &workspace.input;
    if let Some(kind) = text(arguments, "controls") {
        let kind = DeviceKind::named(kind);
        let controls = page.rules().devices().controls(&kind).iter();
        let controls: Vec<String> = controls
            .map(|one| format!("{}/{} ({:?})", kind.name(), one.name, one.kind))
            .collect();
        return match controls.is_empty() {
            true => Err("Known devices are keyboard, mouse, gamepad, joystick and touch. Other names belong to devices that the game reports itself.".into()),
            false => done(controls.join("\n")),
        };
    }
    let mut out = match page.file() {
        Some(file) => format!("The game uses {file}.\n"),
        None => "The project has no file of its own yet: these are the usual actions, and the first input_change writes them to game.input.ron.\n".into(),
    };
    let config = page.config();
    let _ = writeln!(
        out,
        "Settings: update {:?}, share_devices {}",
        config.update, config.share_devices
    );
    for scheme in &config.schemes {
        let _ = writeln!(out, "Scheme {}", json(scheme));
    }
    let wanted = text(arguments, "map");
    for map in config
        .maps
        .iter()
        .filter(|map| wanted.is_none_or(|name| same(name, &map.name)))
    {
        let state = if map.enabled {
            "on"
        } else {
            "off at the start"
        };
        let _ = writeln!(
            out,
            "\nMap {}: {:?}, {state}, priority {}{}",
            map.name,
            map.context,
            map.priority,
            if map.takes { ", keeps its keys" } else { "" }
        );
        for action in &map.actions {
            let _ = writeln!(out, "  {}", json(action));
        }
    }
    let kinds = page.rules().known_kinds();
    let mut list = |title: &str, all: Vec<(&str, &str, String)>| {
        let _ = writeln!(out, "\n{title}:");
        for (name, help, settings) in all {
            let _ = writeln!(out, "  {name}{settings}: {help}");
        }
    };
    fn settings(known: &[real_input::Setting]) -> String {
        let all: Vec<_> = known
            .iter()
            .map(|one| format!("{}={}", one.name, one.usual))
            .collect();
        if all.is_empty() {
            String::new()
        } else {
            format!("({})", all.join(", "))
        }
    }
    if arguments.get("kinds") == Some(&Value::Bool(true)) {
        list(
            "Interactions",
            kinds
                .interactions
                .iter()
                .map(|(name, known)| (name, known.help, settings(known.settings)))
                .collect(),
        );
        list(
            "Processors",
            kinds
                .processors
                .iter()
                .map(|(name, known)| (name, known.help, settings(known.settings)))
                .collect(),
        );
        list(
            "Composites",
            kinds
                .composites
                .iter()
                .map(|(name, known)| (name, known.help, settings(known.settings)))
                .collect(),
        );
    }
    done(out + &trouble(page.rules().problems(), config))
}

/// Mistakes, and keys that do two things.
fn trouble(problems: &[real_input::Problem], config: &InputConfig) -> String {
    let mut out = String::new();
    for problem in problems {
        let _ = write!(out, "\nMistake: {problem}");
    }
    for (control, one, other) in config.conflicts() {
        let _ = write!(
            out,
            "\n{} is used by both {one} and {other}.",
            shown(&control)
        );
    }
    out
}

/// Puts the fields that were given over those that are there.
fn overlay<T: Serialize + DeserializeOwned>(
    now: &T,
    change: &Map<String, Value>,
    known: &[&str],
) -> Result<T, String> {
    let mut whole = serde_json::to_value(now).map_err(|error| error.to_string())?;
    let fields = whole.as_object_mut().ok_or("this cannot be changed")?;
    for (name, value) in change {
        if !known.contains(&&**name) {
            return Err(format!("`{name}` is not one of: {}", known.join(", ")));
        }
        fields.insert(name.clone(), value.clone());
    }
    serde_json::from_value(whole).map_err(|error| error.to_string())
}

/// Bindings without schemes belong to those that have their device.
fn bindings(config: &InputConfig, value: Value) -> Result<Vec<BindingConfig>, String> {
    let given = value.as_array().ok_or("`bindings` is a list")?.clone();
    let mut all = Vec::new();
    for one in given {
        let has_groups = one.get("groups").is_some();
        let mut binding: BindingConfig = match one {
            Value::String(control) => BindingConfig {
                control,
                ..Default::default()
            },
            one => serde_json::from_value(one).map_err(|error| format!("a binding: {error}"))?,
        };
        if !has_groups {
            let first = binding
                .controls()
                .first()
                .map(|(_, control)| control.to_string());
            binding.groups = schemes_of(config, &first.unwrap_or_default());
        }
        all.push(binding);
    }
    Ok(all)
}

fn change(config: &mut InputConfig, change: &Value) -> Result<String, String> {
    let mut fields = change
        .as_object()
        .ok_or("each change is an object")?
        .clone();
    let mut take = |name: &str| fields.remove(name);
    let word = |value: Value, name: &str| match value {
        Value::String(text) => Ok(text),
        _ => Err(format!("`{name}` is a name")),
    };
    if let Some(place) = take("remove") {
        let place = word(place, "remove")?;
        let before = (config.maps.len(), config.schemes.len());
        if let Some((map, action)) = place.split_once('/') {
            let map = config.maps.iter_mut().find(|one| same(&one.name, map));
            let actions = &mut map
                .ok_or_else(|| format!("there is no map in `{place}`"))?
                .actions;
            let known = actions.len();
            actions.retain(|one| !same(&one.name, action));
            return match actions.len() < known {
                true => Ok(format!("Removed {place}.")),
                false => Err(format!("there is no action `{place}`")),
            };
        }
        config.maps.retain(|one| !same(&one.name, &place));
        if config.maps.len() == before.0 {
            config.schemes.retain(|one| !same(&one.name, &place));
        }
        return match (config.maps.len(), config.schemes.len()) != before {
            true => Ok(format!("Removed {place}.")),
            false => Err(format!("there is no map or scheme `{place}`")),
        };
    }
    if let Some(path) = take("action") {
        let path = word(path, "action")?;
        let (map, name) = path
            .split_once('/')
            .ok_or_else(|| format!("write `{path}` with its map, such as `Player/{path}`"))?;
        let more = take("add_bindings")
            .map(|more| bindings(config, more))
            .transpose()?;
        if let Some(all) = take("bindings") {
            let all = bindings(config, all)?;
            fields.insert(
                "bindings".into(),
                serde_json::to_value(all).map_err(|error| error.to_string())?,
            );
        }
        let known = config.maps.iter().position(|one| same(&one.name, map));
        let index = known.unwrap_or_else(|| {
            config.maps.push(MapConfig {
                name: map.into(),
                ..Default::default()
            });
            config.maps.len() - 1
        });
        let actions = &mut config.maps[index].actions;
        let place = actions.iter().position(|one| same(&one.name, name));
        let new = ActionConfig {
            name: name.into(),
            ..Default::default()
        };
        let now = place.map_or(&new, |place| &actions[place]);
        let names = [
            "name",
            "description",
            "kind",
            "value",
            "enabled",
            "interactions",
            "processors",
            "bindings",
        ];
        let mut made =
            overlay(now, &fields, &names).map_err(|problem| format!("{path}: {problem}"))?;
        made.bindings.extend(more.into_iter().flatten());
        match place {
            Some(place) => actions[place] = made,
            None => actions.push(made),
        }
        return Ok(format!(
            "{} {path}.",
            if place.is_some() { "Changed" } else { "Added" }
        ));
    }
    if let Some(name) = take("map") {
        let name = word(name, "map")?;
        let place = config.maps.iter().position(|one| same(&one.name, &name));
        let new = MapConfig {
            name: name.clone(),
            ..Default::default()
        };
        let now = place.map_or(&new, |place| &config.maps[place]);
        let made = overlay(
            now,
            &fields,
            &["name", "context", "priority", "takes", "enabled"],
        )?;
        match place {
            Some(place) => config.maps[place] = made,
            None => config.maps.push(made),
        }
        return Ok(format!(
            "{} the map {name}.",
            if place.is_some() { "Changed" } else { "Added" }
        ));
    }
    if let Some(name) = take("scheme") {
        let name = word(name, "scheme")?;
        let place = config.schemes.iter().position(|one| same(&one.name, &name));
        let new = SchemeConfig {
            name: name.clone(),
            ..Default::default()
        };
        let now = place.map_or(&new, |place| &config.schemes[place]);
        // Its name is in the bindings.
        let made = overlay(now, &fields, &["needs", "may"])?;
        match place {
            Some(place) => config.schemes[place] = made,
            None => config.schemes.push(made),
        }
        return Ok(format!(
            "{} the scheme {name}.",
            if place.is_some() { "Changed" } else { "Added" }
        ));
    }
    if let Some(settings) = take("settings") {
        let settings = settings
            .as_object()
            .ok_or("`settings` is an object")?
            .clone();
        *config = overlay(config, &settings, &["update", "share_devices"])?;
        return Ok("Changed the settings.".into());
    }
    Err("a change names one of: action, map, scheme, settings, remove".into())
}

pub fn input_change(context: &mut Context, arguments: &Value) -> Answer {
    let workspace = context.workspace()?;
    let changes = arguments.get("changes").and_then(Value::as_array);
    let changes = changes.ok_or("`changes` is a list")?.clone();
    let told = workspace.change_input(|config| {
        let told: Result<Vec<String>, String> =
            changes.iter().map(|one| change(config, one)).collect();
        told
    });
    let mut told = told.map_err(|problem| format!("Nothing was changed: {problem}"))?;
    let last = changes.iter().rev().find_map(|one| {
        ["action", "map", "scheme"]
            .iter()
            .find_map(|name| text(one, name))
    });
    if let Some(last) = last {
        workspace.input.go_to(last);
        workspace.show = Some(crate::workspace::Tab::Input);
    }
    let page = &workspace.input;
    told.push(format!(
        "It is in {}. A running game uses it already.",
        page.file().unwrap_or("no file")
    ));
    done(told.join("\n") + &trouble(page.rules().problems(), page.config()))
}

pub fn input_watch(context: &mut Context, arguments: &Value) -> Answer {
    let workspace = context.workspace()?;
    let Some(play) = &mut workspace.play else {
        return Err("The game is not running. Start it with game_start.".into());
    };
    let mut actions = play.live.app.world.resource_mut::<Actions>();
    actions.set_logging(true);
    let actions = &*actions;
    let mut out = String::new();
    for device in actions.devices().iter().filter(|device| device.connected) {
        let _ = writeln!(
            out,
            "Device {}: {} ({})",
            device.id.0,
            device.name,
            device.kind.name()
        );
    }
    let wanted = text(arguments, "action")
        .map(|name| actions.find(name))
        .transpose()?;
    for player in actions.players() {
        let scheme = actions.scheme(player.id)?.unwrap_or("nothing used yet");
        let maps: Vec<String> = player
            .maps()
            .map(|(name, on)| format!("{name} {}", if on { "on" } else { "off" }))
            .collect();
        let _ = writeln!(
            out,
            "\nPlayer {}: {scheme}. Maps: {}",
            player.id,
            maps.join(", ")
        );
        if let Some(id) = wanted {
            let state = player.action(id);
            let _ = writeln!(
                out,
                "  value {}, held {}, can be used {}",
                written(state.value()),
                state.is_held(),
                state.is_awake()
            );
            for binding in player.bindings(id) {
                let counts = if binding.counts {
                    ", the one that counts"
                } else {
                    ""
                };
                let _ = writeln!(
                    out,
                    "  binding {}: {}, pressed {}{counts}",
                    binding.id,
                    written(binding.value),
                    binding.on
                );
            }
            continue;
        }
        for (path, state) in player
            .actions()
            .filter(|(_, state)| state.value().amount() > 0.0 || state.is_held())
        {
            let _ = writeln!(out, "  {path} is in use: {}", written(state.value()));
        }
    }
    let log: Vec<_> = actions.log().collect();
    let _ = writeln!(
        out,
        "\nWhat happened last{}",
        if log.is_empty() {
            ": nothing since the first call"
        } else {
            ""
        }
    );
    for logged in &log[log.len().saturating_sub(EVENTS)..] {
        let _ = writeln!(
            out,
            "  {:.2} {}",
            logged.at,
            described(&logged.event, actions).0
        );
    }
    done(out)
}
