//! The tool for things that melt.

use std::fmt::Write;

use serde_json::Value;

use super::tools::{counted, done, find_all, label, set_component, Answer, Context};
use crate::document::Id;
use crate::workspace::Workspace;

/// The settings that were given, written as in a scene file.
fn settings(arguments: &Value, names: &[&str]) -> Result<String, String> {
    let mut parts = Vec::new();
    for name in names {
        match arguments.get(name) {
            None | Some(Value::Null) => {}
            Some(Value::Array(values)) if (3..=4).contains(&values.len()) => {
                let mut values: Vec<String> = values.iter().map(Value::to_string).collect();
                values.resize(4, "1.0".into());
                parts.push(format!("{name}: ({})", values.join(", ")));
            }
            Some(value @ (Value::Number(_) | Value::Bool(_))) => {
                parts.push(format!("{name}: {value}"));
            }
            Some(value) => return Err(format!("`{name}` cannot be {value}.")),
        }
    }
    Ok(format!("({})", parts.join(", ")))
}

/// Whether an object or one inside of it has such a component.
fn has_below(workspace: &Workspace, id: Id, names: &[&str]) -> bool {
    let document = &workspace.document;
    let has = |id: Id| {
        let node = document.get(id);
        // Models and prefabs bring meshes that are not listed here.
        node.is_some_and(|node| names.iter().any(|name| node.components.contains_key(*name)))
    };
    let mut ids = document.ids().iter().copied();
    ids.any(|other| document.is_within(other, &[id]) && has(other))
}

pub fn melt_make(context: &mut Context, arguments: &Value) -> Answer {
    let workspace = context.editing()?;
    let names = [
        "detail",
        "hardness",
        "cooling",
        "spreading",
        "dripping",
        "inside",
        "glow",
        "solid",
    ];
    let change = settings(arguments, &names)?;
    let ids = find_all(workspace, arguments)?;
    let before = workspace.document.clone();
    let mut answer = format!("{} can melt now.\n", counted(ids.len(), "object"));
    for id in ids {
        let node = workspace.document.get(id).ok_or("the object is gone")?;
        let is_model = node.prefab.is_some();
        let is_moving = node.components.contains_key("RigidBody");
        let name = label(workspace, id);
        if !is_model && !has_below(workspace, id, &["MeshRenderer", "Plant", "Prop", "Figure"]) {
            workspace.document = before;
            return Err(format!(
                "Nothing was changed. {name} shows no mesh, so there is nothing to melt."
            ));
        }
        if let Err(problem) = set_component(workspace, id, "Meltable", &change) {
            workspace.document = before;
            return Err(format!("Nothing was changed. {problem}"));
        }
        let _ = write!(answer, "  {name}");
        if !has_below(workspace, id, &["Collider", "MeshCollider"]) {
            set_component(workspace, id, "MeshCollider", "()")?;
            answer += ", which also got a MeshCollider, so that it is solid";
        }
        if is_moving {
            answer += ". It has a RigidBody: if that is dynamic, what is solid of it does not \
                       follow its holes";
        }
        answer.push('\n');
    }
    done(answer)
}
