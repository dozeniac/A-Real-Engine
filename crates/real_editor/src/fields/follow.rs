//! Fields name other objects. When those get another name, or move, the fields
//! are changed with them.

use std::collections::HashMap;

use real_scene::RawValue;
use real_script::links::{self, Tree};
use real_script::{Call, Events, Property, Scripts};
use serde::de::DeserializeOwned;
use serde::Serialize;

use crate::document::{Document, Id};

struct Objects<'a> {
    document: &'a Document,
    places: HashMap<Id, usize>,
}

impl<'a> Objects<'a> {
    fn new(document: &'a Document) -> Self {
        let ids = document.ids().iter().enumerate();
        let places = ids.map(|(place, id)| (*id, place)).collect();
        Self { document, places }
    }
}

impl Tree for Objects<'_> {
    type Id = Id;

    fn all(&mut self) -> Vec<Id> {
        self.document.ids().to_vec()
    }

    fn name(&self, id: Id) -> &str {
        self.document.get(id).map_or("", |node| &node.name)
    }

    fn parent(&self, id: Id) -> Option<Id> {
        self.document.get(id)?.parent
    }

    fn place(&self, id: Id) -> (u64, usize) {
        (0, self.places.get(&id).copied().unwrap_or(usize::MAX))
    }
}

fn links_of(value: &mut Property) -> Vec<&mut String> {
    match value {
        Property::Object(link) => vec![link],
        Property::Event(calls) => calls.iter_mut().flat_map(links_of_call).collect(),
        _ => Vec::new(),
    }
}

fn links_of_call(call: &mut Call) -> Vec<&mut String> {
    let mut found = vec![&mut call.object];
    if let Some(value) = &mut call.value {
        found.extend(links_of(value));
    }
    found
}

/// The component with other links, if any had to change.
fn changed<Component: Serialize + DeserializeOwned>(
    text: &RawValue,
    links: impl Fn(&mut Component) -> Vec<&mut String>,
    mut new_of: impl FnMut(&str) -> Option<String>,
) -> Option<Box<RawValue>> {
    let mut component: Component = text.into_rust().ok()?;
    let mut is_changed = false;
    for link in links(&mut component) {
        if let Some(new) = new_of(link).filter(|new| new != link) {
            *link = new;
            is_changed = true;
        }
    }
    let text = is_changed.then(|| RawValue::from_rust(&component));
    text?.ok()
}

/// Whether links could lead somewhere else than before.
fn is_arranged_alike(before: &Document, after: &Document) -> bool {
    before.ids() == after.ids()
        && after.ids().iter().all(|id| {
            let (old, new) = (before.get(*id), after.get(*id));
            old.zip(new)
                .is_some_and(|(old, new)| old.name == new.name && old.parent == new.parent)
        })
}

/// Makes all fields lead to the same objects as before a change.
pub fn follow(before: &Document, after: &mut Document) {
    if is_arranged_alike(before, after) {
        return;
    }
    let mut found = Vec::new();
    {
        let mut old = Objects::new(before);
        let mut new = Objects::new(after);
        for &owner in after.ids() {
            let Some(node) = after.get(owner).filter(|_| before.get(owner).is_some()) else {
                continue;
            };
            let mut new_of = |link: &str| {
                let target = links::find(&mut old, owner, link)?;
                after.get(target)?;
                if links::find(&mut new, owner, link) == Some(target) {
                    return None;
                }
                links::link_to(&mut new, owner, target)
            };
            for (name, text) in &node.components {
                let text = match &**name {
                    "Scripts" => changed(
                        text,
                        |scripts: &mut Scripts| {
                            let scripts = scripts.0.iter_mut();
                            let values = scripts.flat_map(|script| script.values.values_mut());
                            values.flat_map(links_of).collect()
                        },
                        &mut new_of,
                    ),
                    "Events" => changed(
                        text,
                        |events: &mut Events| {
                            let calls = events.0.values_mut().flatten();
                            calls.flat_map(links_of_call).collect()
                        },
                        &mut new_of,
                    ),
                    _ => None,
                };
                found.extend(text.map(|text| (owner, name.clone(), text)));
            }
        }
    }
    for (owner, name, text) in found {
        after.edit(owner, |node| {
            node.components.insert(name, text);
        });
    }
}
