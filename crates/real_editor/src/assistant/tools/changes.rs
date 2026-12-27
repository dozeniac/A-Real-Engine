//! Making, changing and removing objects.

use super::scenes::line_of;
use super::{
    counted, done, find, find_all, from_degrees, label, spare_root, text, vector, Answer, Context,
};
use crate::assistant::ron_text::{merge, unknown};
use crate::assistant::sight;
use crate::document::{Id, Node};
use crate::objects::{self, TEMPLATES};
use crate::workspace::{file_label, Action, Tab, Workspace};
use real_engine::prelude::*;
use real_runtime::AssetKind;
use real_scene::RawValue;
use serde_json::{Map, Value};
use std::fmt::Write;

pub(crate) fn set_component(
    workspace: &mut Workspace,
    id: Id,
    name: &str,
    change: &str,
) -> Result<(), String> {
    let registry = workspace.registry();
    let node = workspace.document.get(id).ok_or("the object is gone")?;
    let old = node
        .components
        .get(name)
        .map(|text| text.get_ron().to_string());
    let text = match &old {
        Some(old) => merge(old, change),
        None => change.trim().to_string(),
    };
    let problem = |error: String| format!("{name}: {error}. component_describe shows its fields.");
    let raw = RawValue::from_ron(&text).map_err(|error| problem(error.to_string()))?;
    let (value, _) = registry.open(name, raw).map_err(problem)?;
    let written = registry.close(name, &value).map_err(problem)?;
    let missing = unknown(change, written.get_ron());
    if !missing.is_empty() {
        return Err(format!(
            "{name} has no field `{}`. It is written like this: {}",
            missing.join("`, `"),
            written.get_ron()
        ));
    }
    workspace.document.edit(id, |node| {
        node.components.insert(name.into(), written);
    });
    Ok(())
}

/// Applies everything of `spec` except what makes the object.
pub(crate) fn apply(workspace: &mut Workspace, id: Id, spec: &Value) -> Result<(), String> {
    if let Some(name) = text(spec, "name") {
        workspace.document.edit(id, |node| node.name = name.into());
    }
    let position = vector(spec, "position")?;
    let rotation = vector(spec, "rotation")?;
    let scale = match spec.get("scale").and_then(Value::as_f64) {
        Some(all) => Some(Vec3::splat(all as f32)),
        None => vector(spec, "scale")?,
    };
    if position.is_some() || rotation.is_some() || scale.is_some() {
        if workspace.is_interface(id) {
            return Err(format!(
                "{} is part of the interface, which has no place in the world. Place it \
                 on the screen with interface_set.",
                label(workspace, id)
            ));
        }
        let node = workspace.document.get(id).ok_or("the object is gone")?;
        let mut transform = node.transform().ok_or("its Transform is damaged")?;
        transform.translation = position.unwrap_or(transform.translation);
        transform.rotation = rotation.map_or(transform.rotation, from_degrees);
        transform.scale = scale.unwrap_or(transform.scale);
        workspace
            .document
            .edit(id, |node| node.set_transform(&transform));
    }
    if let Some(components) = spec.get("components").filter(|value| !value.is_null()) {
        let components: &Map<String, Value> = components
            .as_object()
            .ok_or("`components` must map names to text, such as {\"RigidBody\": \"()\"}.")?;
        for (name, change) in components {
            match change {
                Value::Null => workspace.document.edit(id, |node| {
                    node.components.remove(name);
                }),
                Value::String(change) => set_component(workspace, id, name, change)?,
                _ => {
                    return Err(format!(
                        "{name} must be text as in a scene file, such as \"(mass: 2.0)\", or null."
                    ))
                }
            }
        }
    }
    if let Some(scripts) = spec.get("scripts").and_then(Value::as_array) {
        workspace.refresh();
        for script in scripts {
            let file = script.as_str().unwrap_or_default();
            let known =
                |asset: &(AssetKind, String)| asset.0 == AssetKind::Script && asset.1 == file;
            if !workspace.assets.iter().any(known) {
                return Err(format!(
                    "There is no script `{file}`. Write the file into the project's scripts \
                     folder first. project_files lists the scripts."
                ));
            }
            workspace.add_script(id, file);
        }
    }
    Ok(())
}

pub(super) fn make(workspace: &mut Workspace, spec: &Value) -> Result<Id, String> {
    let registry = workspace.registry();
    let parent = match spec.get("parent").filter(|value| !value.is_null()) {
        Some(value) => Some(find(workspace, value)?),
        None => None,
    };
    if let Some(part) = text(spec, "part") {
        let id = workspace
            .place_part(part, parent, None)
            .ok_or_else(|| format!("There is no interface part `{part}`. catalog lists them."))?;
        apply(workspace, id, spec)?;
        return Ok(id);
    }
    let node = if let Some(prefab) = text(spec, "prefab") {
        let fits = |asset: &(AssetKind, String)| {
            matches!(asset.0, AssetKind::Prefab | AssetKind::Model) && asset.1 == prefab
        };
        if !workspace.assets.iter().any(fits) {
            workspace.refresh();
        }
        if !workspace.assets.iter().any(fits) {
            return Err(format!(
                "There is no prefab or model `{prefab}`. project_files lists them."
            ));
        }
        if let Some(problem) = workspace.refusal(prefab) {
            return Err(format!("{problem}."));
        }
        Node {
            name: file_label(prefab),
            prefab: Some(prefab.into()),
            ..Default::default()
        }
    } else if let Some(effect) = text(spec, "effect") {
        let two_d = workspace.camera.two_d;
        objects::effect(&registry, effect, two_d)
            .ok_or_else(|| format!("There is no particle effect `{effect}`. See catalog."))?
    } else {
        let kind = text(spec, "kind").unwrap_or("Empty");
        if crate::ground::shape_of(kind).is_some() {
            return Err(format!("{kind} is made with terrain_make."));
        }
        if kind.eq_ignore_ascii_case("Tilemap") {
            return Err("A Tilemap is made with tilemap_make.".into());
        }
        let same = |template: &&objects::Template| template.name.eq_ignore_ascii_case(kind);
        let template = TEMPLATES.iter().find(same).ok_or_else(|| {
            format!("There is no kind of object named `{kind}`. catalog lists the kinds.")
        })?;
        template.node(&registry)
    };
    let id = workspace.place(node, parent);
    // The editor puts new things where its camera looks. An assistant does
    // not see that place, so its objects start at the middle of the scene,
    // or of their parent.
    if !workspace.is_interface(id) {
        workspace.document.edit(id, |node| {
            let mut transform = node.transform().unwrap_or_default();
            transform.translation = Vec3::ZERO;
            node.set_transform(&transform);
        });
    }
    apply(workspace, id, spec)?;
    Ok(id)
}

pub(super) fn objects_create(context: &mut Context, arguments: &Value) -> Answer {
    let workspace = context.editing()?;
    let specs = arguments.get("objects").and_then(Value::as_array);
    let specs = specs.ok_or("`objects` must be a list with one entry per object.")?;
    let before = workspace.document.clone();
    let mut made = Vec::new();
    for spec in specs {
        match make(workspace, spec) {
            Ok(id) => made.push(id),
            Err(problem) => {
                // All or nothing, so that half a level never stays behind.
                workspace.document = before;
                workspace.selection.clear();
                return Err(format!(
                    "Nothing was added. Object {}: {problem}",
                    made.len() + 1
                ));
            }
        }
    }
    workspace.selection = made.clone();
    workspace.material = None;
    let mut text = format!("Added {}:\n", counted(made.len(), "object"));
    for id in made.iter().take(40) {
        if let Some(node) = workspace.document.get(*id) {
            let _ = writeln!(text, "  {}", line_of(workspace, *id, node));
        }
    }
    if made.len() > 40 {
        let _ = writeln!(text, "  … and {} more", made.len() - 40);
    }
    done(text)
}

pub(super) fn object_change(context: &mut Context, arguments: &Value) -> Answer {
    let workspace = context.editing()?;
    let id = find(workspace, arguments.get("object").unwrap_or(&Value::Null))?;
    let before = workspace.document.clone();
    let mut change = || -> Result<(), String> {
        if let Some(parent) = arguments.get("parent").filter(|value| !value.is_null()) {
            let top = parent
                .as_str()
                .is_some_and(|name| name.eq_ignore_ascii_case("none"));
            let parent = if top {
                if workspace.prefab().is_some() {
                    return Err(
                        "Everything in a prefab is inside of its first object, so nothing else \
                         can be at the top level."
                            .into(),
                    );
                }
                None
            } else {
                Some(find(workspace, parent)?)
            };
            if parent.is_some_and(|parent| workspace.document.is_within(parent, &[id])) {
                return Err("An object cannot be inside itself.".into());
            }
            workspace.document.reparent(&[id], parent, None);
        }
        apply(workspace, id, arguments)
    };
    if let Err(problem) = change() {
        workspace.document = before;
        return Err(format!("Nothing was changed. {problem}"));
    }
    workspace.select(id, false);
    let node = workspace.document.get(id).ok_or("it is gone")?;
    done(format!("Changed {}", line_of(workspace, id, node)))
}

pub(super) fn objects_delete(context: &mut Context, arguments: &Value) -> Answer {
    let workspace = context.editing()?;
    let ids = find_all(workspace, arguments)?;
    spare_root(workspace, &ids)?;
    let names: Vec<String> = ids.iter().map(|&id| label(workspace, id)).collect();
    let before = workspace.document.ids().len();
    workspace.document.remove(&ids);
    let gone = before - workspace.document.ids().len();
    let document = &workspace.document;
    workspace.selection.retain(|&id| document.get(id).is_some());
    done(format!(
        "Removed {} with everything inside, {gone} objects in all. edit_undo brings them back.",
        names.join(", ")
    ))
}

pub(super) fn objects_duplicate(context: &mut Context, arguments: &Value) -> Answer {
    let workspace = context.editing()?;
    let ids = find_all(workspace, arguments)?;
    spare_root(workspace, &ids)?;
    let offset = vector(arguments, "offset")?;
    let copies = workspace.document.duplicate(&ids);
    if let Some(offset) = offset {
        for &id in &copies {
            workspace.document.edit(id, |node| {
                if let Some(mut transform) = node.transform() {
                    transform.translation += offset;
                    node.set_transform(&transform);
                }
            });
        }
    }
    workspace.selection = copies.clone();
    let mut text = format!("Made {} copies:\n", copies.len());
    for id in copies {
        if let Some(node) = workspace.document.get(id) {
            let _ = writeln!(text, "  {}", line_of(workspace, id, node));
        }
    }
    done(text)
}

pub(super) fn objects_select(context: &mut Context, arguments: &Value) -> Answer {
    let workspace = context.workspace()?;
    let ids = find_all(workspace, arguments)?;
    workspace.selection = ids.clone();
    workspace.material = None;
    let look = arguments
        .get("look")
        .and_then(Value::as_bool)
        .unwrap_or(true);
    if look && !ids.is_empty() {
        workspace.run(Action::Focus);
        if workspace.play.is_none() {
            workspace.show = Some(Tab::Scene);
        }
    }
    let names: Vec<String> = ids.iter().map(|&id| label(workspace, id)).collect();
    let mut text = match names.is_empty() {
        true => "Nothing is selected now.".to_string(),
        false => format!("Selected {}", names.join(", ")),
    };
    if let (true, [id]) = (look, &ids[..]) {
        if let Some(blocked) = sight::check(workspace, Some(*id)) {
            let _ = write!(text, "\n{blocked}");
        }
    }
    done(text)
}
