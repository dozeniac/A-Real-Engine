//! What scenes and scripts say about the shadow of an object.

use std::collections::HashSet;

use real_engine::prelude::*;
use real_scene::Registry;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Casts {
    /// As everything does that has none of these settings.
    #[default]
    Shadow,
    Nothing,
    /// It is not seen itself.
    OnlyShadow,
}

/// Which shadow an object casts in a 3D scene, and everything inside of it that
/// has no setting of its own.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[require(Transform)]
#[serde(default)]
pub struct ObjectShadow {
    pub casts: Casts,
}

/// What [`give_shadows`] put on an entity. The game's own code can use the same
/// components, and those stay as they are.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
struct Given(Casts);

pub(crate) fn plugin(app: &mut App) {
    let mut registry = app.world.resource_mut::<Registry>();
    registry.register::<ObjectShadow>("ObjectShadow");
}

/// Hands the setting on to all parts of an object.
pub(crate) fn give_shadows(world: &mut World) {
    let mut chosen = world.query::<(Entity, &ObjectShadow)>();
    let chosen = chosen.iter(world);
    let mut open: Vec<_> = chosen
        .map(|(entity, shadow)| (entity, shadow.casts))
        .collect();
    let mut given = world.query_filtered::<Entity, With<Given>>();
    let mut old: HashSet<Entity> = given.iter(world).collect();
    while let Some((entity, casts)) = open.pop() {
        if casts != Casts::Shadow {
            old.remove(&entity);
            give(world, entity, casts);
        }
        let Some(children) = world.get::<Children>(entity) else {
            continue;
        };
        let children = children.iter();
        let children = children.filter(|child| world.get::<ObjectShadow>(*child).is_none());
        open.extend(children.map(|child| (child, casts)));
    }
    for entity in old {
        take(world, entity);
    }
}

fn give(world: &mut World, entity: Entity, casts: Casts) {
    if world.get::<Given>(entity) == Some(&Given(casts)) {
        return;
    }
    take(world, entity);
    let mut entity = world.entity_mut(entity);
    if entity.contains::<NoShadow>() || entity.contains::<OnlyShadow>() {
        return;
    }
    match casts {
        Casts::Shadow => return,
        Casts::Nothing => entity.insert(NoShadow),
        Casts::OnlyShadow => entity.insert(OnlyShadow),
    };
    entity.insert(Given(casts));
}

fn take(world: &mut World, entity: Entity) {
    let mut entity = world.entity_mut(entity);
    match entity.take::<Given>() {
        Some(Given(Casts::Nothing)) => entity.remove::<NoShadow>(),
        Some(Given(Casts::OnlyShadow)) => entity.remove::<OnlyShadow>(),
        _ => return,
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_setting_reaches_what_is_inside_and_can_change() {
        let mut app = App::new();
        app.add_plugin(crate::plugin);
        let set = |casts| ObjectShadow { casts };
        let held = app.world.spawn(set(Casts::Nothing)).id();
        let part = || (Transform::default(), ChildOf(held));
        let inside = app.world.spawn(part()).id();
        let own = app.world.spawn((set(Casts::Shadow), part())).id();
        let of_code = app.world.spawn((part(), NoShadow)).id();
        let mut look = |casts: Option<Casts>| {
            match casts {
                Some(casts) => app.world.entity_mut(held).insert(set(casts)),
                None => app.world.entity_mut(held).remove::<ObjectShadow>(),
            };
            app.tick(1.0 / 60.0);
            [held, inside, own, of_code].map(|entity| {
                let entity = app.world.entity(entity);
                (
                    entity.contains::<NoShadow>(),
                    entity.contains::<OnlyShadow>(),
                )
            })
        };
        let (none, only, usual) = ((true, false), (false, true), (false, false));
        assert_eq!(look(Some(Casts::Nothing)), [none, none, usual, none]);
        assert_eq!(look(Some(Casts::OnlyShadow)), [only, only, usual, none]);
        assert_eq!(look(Some(Casts::Shadow)), [usual, usual, usual, none]);
        assert_eq!(look(Some(Casts::Nothing)), [none, none, usual, none]);
        assert_eq!(look(None), [usual, usual, usual, none]);
    }
}
