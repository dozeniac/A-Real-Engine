//! Tools for what scripts offer in the inspector: values, other objects, and
//! events that call functions.

use std::fmt::Write;

use real_engine::prelude::Vec3;
use real_scene::RawValue;
use real_script::{Call, EngineFunction, Events, Field, Offer, Property, Scripts, MOMENTS};
use serde_json::Value;

use super::tools::{done, find, label, short, text, Answer, Context};
use crate::document::Id;
use crate::workspace::Workspace;

fn component<Component: serde::de::DeserializeOwned + Default>(
    workspace: &Workspace,
    id: Id,
    name: &str,
) -> Result<Component, String> {
    let node = workspace.document.get(id).ok_or("it is gone")?;
    match node.components.get(name) {
        Some(text) => text.into_rust().map_err(|error| format!("{name}: {error}")),
        None => Ok(Component::default()),
    }
}

fn store<Component: serde::Serialize>(
    workspace: &mut Workspace,
    id: Id,
    name: &str,
    component: &Component,
) -> Result<(), String> {
    let text = RawValue::from_rust(component).map_err(|error| error.to_string())?;
    workspace.document.edit(id, |node| {
        node.components.insert(name.into(), text);
    });
    Ok(())
}

fn kind_of(value: &Property) -> &'static str {
    match value {
        Property::Bool(_) => "true or false",
        Property::Number(_) => "number",
        Property::Text(_) => "text",
        Property::Vector(_) => "place",
        Property::Object(_) => "object",
        Property::Event(_) => "event",
    }
}

fn words_of(value: &Property) -> String {
    match value {
        Property::Bool(value) => value.to_string(),
        Property::Number(value) => value.to_string(),
        Property::Text(value) => format!("{value:?}"),
        Property::Vector(at) => format!("[{}, {}, {}]", short(at.x), short(at.y), short(at.z)),
        Property::Object(link) if link.is_empty() => "none".into(),
        Property::Object(link) => link.clone(),
        Property::Event(calls) if calls.is_empty() => "calls nothing".into(),
        Property::Event(calls) => {
            let calls = calls.iter().map(|call| {
                let object = match call.object.is_empty() {
                    true => "itself",
                    false => &call.object,
                };
                let value = call.value.as_ref();
                let value = value.map(|value| format!(" with {}", words_of(value)));
                let value = value.unwrap_or_default();
                format!("{} of {object}{value}", call.function)
            });
            format!("calls {}", calls.collect::<Vec<_>>().join(", then "))
        }
    }
}

fn offer_of(workspace: &mut Workspace, file: &str) -> Result<Offer, String> {
    let offer = real_script::offer(&mut workspace.live.app.world, file);
    offer.map_err(|problem| format!("{file}: {problem}"))
}

fn script_file(workspace: &Workspace, wanted: &str) -> Result<String, String> {
    let is_wanted = |name: &str| name == wanted || crate::workspace::file_label(name) == wanted;
    let mut scripts = workspace.assets.iter();
    let found =
        scripts.find(|(kind, name)| *kind == real_runtime::AssetKind::Script && is_wanted(name));
    let found = found.map(|(_, name)| name.clone());
    found.ok_or_else(|| format!("There is no script {wanted}. See project_files."))
}

fn describe_script(
    workspace: &mut Workspace,
    text: &mut String,
    file: &str,
    script: Option<&real_script::Script>,
    owner: Option<Id>,
) -> Result<(), String> {
    let offer = offer_of(workspace, file)?;
    let _ = writeln!(text, "{file}");
    if offer.fields.is_empty() {
        text.push_str("  It offers no fields.\n");
    }
    for Field { name, usual, about } in &offer.fields {
        let own = script.and_then(|script| script.values.get(name));
        let own = own.filter(|own| own.is_same_kind(usual));
        let _ = write!(text, "  {name} ({}): ", kind_of(usual));
        match own {
            Some(own) => {
                let _ = write!(text, "{} here, {} usually", words_of(own), words_of(usual));
            }
            None => text.push_str(&words_of(usual)),
        }
        if let (Some(owner), Property::Object(link)) = (owner, own.unwrap_or(usual)) {
            if !link.is_empty() && !workspace.is_linked(owner, link) {
                text.push_str(" (MISSING: there is no such object)");
            }
        }
        if !about.is_empty() {
            let _ = write!(text, ". {about}");
        }
        text.push('\n');
    }
    if !offer.functions.is_empty() {
        let functions = offer.functions.join(", ");
        let _ = writeln!(text, "  Functions that events can call: {functions}");
    }
    Ok(())
}

pub fn describe(context: &mut Context, arguments: &Value) -> Answer {
    let workspace = context.workspace()?;
    let mut answer = String::new();
    if let Some(file) = text(arguments, "script") {
        workspace.refresh();
        let file = script_file(workspace, file)?;
        describe_script(workspace, &mut answer, &file, None, None)?;
        return done(answer);
    }
    let object = arguments.get("object").filter(|object| !object.is_null());
    let id = find(workspace, object.ok_or("Give an `object` or a `script`.")?)?;
    workspace.live.follow(&workspace.document);
    let _ = writeln!(answer, "{}", label(workspace, id));
    let scripts: Scripts = component(workspace, id, "Scripts")?;
    if scripts.0.is_empty() {
        answer += "It has no scripts of its own.\n";
    }
    for script in &scripts.0 {
        describe_script(workspace, &mut answer, &script.file, Some(script), Some(id))?;
    }
    let events: Events = component(workspace, id, "Events")?;
    for (name, calls) in events.0 {
        let _ = writeln!(answer, "{name}: {}", words_of(&Property::Event(calls)));
    }
    let own = workspace.engine_functions().into_iter().map(|function| {
        let EngineFunction { name, takes, .. } = function;
        match takes {
            Some(takes) => format!("{name} ({})", kind_of(&takes)),
            None => name,
        }
    });
    let own: Vec<String> = own.collect();
    let _ = writeln!(answer, "Events can also call or set: {}", own.join(", "));
    done(answer)
}

/// The link from `owner` to an object that was given by its number or name.
fn link(workspace: &mut Workspace, owner: Id, wanted: &Value) -> Result<String, String> {
    match wanted {
        Value::Null => return Ok(String::new()),
        Value::String(name) if name.is_empty() || name.eq_ignore_ascii_case("none") => {
            return Ok(String::new());
        }
        // Also `House/Door`, and parts inside of prefabs.
        Value::String(name) if workspace.is_linked(owner, name) => return Ok(name.clone()),
        _ => {}
    }
    let target = find(workspace, wanted)?;
    let link = workspace.link_between(owner, target);
    link.ok_or_else(|| "The object needs a name before a field can hold it.".into())
}

fn value_of(workspace: &mut Workspace, owner: Id, value: &Value) -> Result<Property, String> {
    Ok(match value {
        Value::Bool(value) => Property::Bool(*value),
        Value::Number(value) => Property::Number(value.as_f64().unwrap_or_default()),
        Value::String(value) => Property::Text(value.clone()),
        Value::Array(parts) => {
            let parts: Vec<f32> = parts
                .iter()
                .filter_map(|part| part.as_f64().map(|part| part as f32))
                .collect();
            let [x, y, z] = parts[..] else {
                return Err(format!("{value} is no place. Write [x, y, z]."));
            };
            Property::Vector(Vec3::new(x, y, z))
        }
        Value::Object(fields) => match fields.get("object") {
            Some(object) => Property::Object(link(workspace, owner, object)?),
            None => {
                return Err(format!(
                    "{value} cannot be used. For an object: {{\"object\": name}}"
                ))
            }
        },
        Value::Null => return Err("There is no value.".into()),
    })
}

fn calls_of(workspace: &mut Workspace, owner: Id, value: &Value) -> Result<Vec<Call>, String> {
    let list = value.as_array().ok_or_else(|| {
        format!("{value} is no list of calls. Write [{{\"object\": …, \"function\": …}}].")
    })?;
    let mut calls = Vec::new();
    for one in list {
        let function = text(one, "function").ok_or("Each call needs a `function`.")?;
        let object = one.get("object").unwrap_or(&Value::Null);
        let object = link(workspace, owner, object)?;
        let plain = |name: &str| name.replace([' ', '_'], "").to_lowercase();
        if function.starts_with("object.") {
            let mut all = workspace.engine_functions().into_iter();
            if !all.any(|known| known.name == function) {
                return Err(format!(
                    "Events cannot use {function}. script_describe lists what they can."
                ));
            }
        } else {
            let known = workspace.script_functions(owner, &object);
            if !known.iter().any(|(_, name)| plain(name) == plain(function)) {
                let known: Vec<&str> = known.iter().map(|(_, name)| &**name).collect();
                return Err(format!(
                    "No script there has a function {function}. There are: {}. The engine's own begin with `object.`",
                    known.join(", ")
                ));
            }
        }
        let value = one.get("value").filter(|value| !value.is_null());
        let value = value.map(|value| value_of(workspace, owner, value));
        calls.push(Call {
            object,
            function: function.into(),
            value: value.transpose()?.map(Box::new),
        });
    }
    Ok(calls)
}

fn change_fields(workspace: &mut Workspace, id: Id, arguments: &Value) -> Result<(), String> {
    let Some(values) = arguments.get("values").and_then(Value::as_object) else {
        return Ok(());
    };
    let mut scripts: Scripts = component(workspace, id, "Scripts")?;
    let wanted = text(arguments, "script");
    let is_wanted = |file: &str| {
        wanted.is_none_or(|wanted| wanted == file || crate::workspace::file_label(file) == wanted)
    };
    let mut fitting = (0..scripts.0.len()).filter(|index| is_wanted(&scripts.0[*index].file));
    let index = match (fitting.next(), fitting.next()) {
        (Some(index), None) => index,
        (None, _) => return Err("The object has no such script.".into()),
        _ => return Err("The object has several scripts. Say which one with `script`.".into()),
    };
    let file = scripts.0[index].file.clone();
    let offer = offer_of(workspace, &file)?;
    for (name, value) in values {
        let field = offer.fields.iter().find(|field| field.name == *name);
        let Some(field) = field else {
            let known: Vec<&str> = offer.fields.iter().map(|field| &*field.name).collect();
            let known = known.join(", ");
            return Err(format!("{file} offers no field {name}. It has: {known}."));
        };
        let new = match &field.usual {
            Property::Object(_) => Property::Object(link(workspace, id, value)?),
            // Nothing given brings back what the script says.
            _ if value.is_null() => field.usual.clone(),
            Property::Event(_) => Property::Event(calls_of(workspace, id, value)?),
            _ => value_of(workspace, id, value)?,
        };
        if !new.is_same_kind(&field.usual) {
            let kind = kind_of(&field.usual);
            return Err(format!(
                "{name} is of the kind {kind}, so {value} does not fit."
            ));
        }
        let values = &mut scripts.0[index].values;
        match new == field.usual {
            true => values.remove(name),
            false => values.insert(name.clone(), new),
        };
    }
    store(workspace, id, "Scripts", &scripts)
}

fn change_events(workspace: &mut Workspace, id: Id, arguments: &Value) -> Result<(), String> {
    let Some(wanted) = arguments.get("events").and_then(Value::as_object) else {
        return Ok(());
    };
    let mut events: Events = component(workspace, id, "Events")?;
    for (name, calls) in wanted {
        if !MOMENTS.iter().any(|moment| moment.name == *name) {
            let known: Vec<&str> = MOMENTS.iter().map(|moment| moment.name).collect();
            let known = known.join(", ");
            return Err(format!("Nothing is called {name}. There are: {known}."));
        }
        let calls = match calls.is_null() {
            true => Vec::new(),
            false => calls_of(workspace, id, calls)?,
        };
        match calls.is_empty() {
            true => events.0.remove(name),
            false => events.0.insert(name.clone(), calls),
        };
    }
    if events.0.is_empty() {
        workspace.document.edit(id, |node| {
            node.components.remove("Events");
        });
        return Ok(());
    }
    store(workspace, id, "Events", &events)
}

pub fn set(context: &mut Context, arguments: &Value) -> Answer {
    let workspace = context.editing()?;
    let id = find(workspace, arguments.get("object").unwrap_or(&Value::Null))?;
    let is_given = |name: &str| arguments.get(name).is_some_and(Value::is_object);
    if !is_given("values") && !is_given("events") {
        return Err("Give `values` for the fields of a script, or `events`.".into());
    }
    workspace.live.follow(&workspace.document);
    let before = workspace.document.clone();
    let changed = change_fields(workspace, id, arguments)
        .and_then(|()| change_events(workspace, id, arguments));
    if let Err(problem) = changed {
        workspace.document = before;
        return Err(format!("Nothing was changed. {problem}"));
    }
    workspace.select(id, false);
    describe(context, &serde_json::json!({ "object": id }))
}
