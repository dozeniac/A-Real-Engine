//! How fields name other objects, so that people can read it in the files:
//! `Door`, `House/Door` for the one inside of House, and `Coin#2` for the
//! second one of the same name.
//!
//! The nearest one counts: inside of the object itself first, then inside of
//! what it belongs to, and so on. So a copy, or another object made from the
//! same prefab, finds its own parts.

use bevy_ecs::entity_disabling::Disabled;
use real_engine::prelude::*;

/// Objects inside of each other, in the editor or in a running game.
pub trait Tree {
    type Id: Copy + PartialEq;
    fn all(&mut self) -> Vec<Self::Id>;
    fn name(&self, id: Self::Id) -> &str;
    fn parent(&self, id: Self::Id) -> Option<Self::Id>;
    /// Where it is among those with the same parent.
    fn place(&self, id: Self::Id) -> (u64, usize);
}

fn above<T: Tree>(tree: &T, id: T::Id) -> impl Iterator<Item = T::Id> + '_ {
    std::iter::successors(Some(id), |id| tree.parent(*id))
}

/// Whether `path` names this object, with as many of those above it as it says.
fn is_called<T: Tree>(tree: &T, id: T::Id, path: &str) -> bool {
    let mut rest = path;
    for id in above(tree, id) {
        let name = tree.name(id);
        if name.is_empty() {
            return false;
        }
        if rest == name {
            return true;
        }
        let before = rest.strip_suffix(name);
        match before.and_then(|before| before.strip_suffix('/')) {
            Some(before) => rest = before,
            None => return false,
        }
    }
    false
}

/// All that `path` could mean for `owner`, the best first.
fn matches<T: Tree>(tree: &mut T, owner: T::Id, path: &str) -> Vec<T::Id> {
    let mut found = tree.all();
    found.retain(|id| is_called(tree, *id, path));
    if found.len() < 2 {
        return found;
    }
    let around: Vec<T::Id> = above(tree, owner).collect();
    let distance = |id: T::Id| {
        let mut distances =
            above(tree, id).filter_map(|above| around.iter().position(|other| *other == above));
        distances.next().unwrap_or(around.len())
    };
    let order = |id: T::Id| {
        let mut places: Vec<_> = above(tree, id).map(|id| tree.place(id)).collect();
        places.reverse();
        places
    };
    found.sort_by_cached_key(|id| (distance(*id), order(*id)));
    found
}

pub fn find<T: Tree>(tree: &mut T, owner: T::Id, link: &str) -> Option<T::Id> {
    if link.is_empty() {
        return None;
    }
    if let Some(found) = matches(tree, owner, link).first() {
        return Some(*found);
    }
    let (path, number) = link.rsplit_once('#')?;
    let index = number.parse::<usize>().ok()?.checked_sub(1)?;
    matches(tree, owner, path).get(index).copied()
}

/// The shortest link that leads from `owner` to `target`. `None` if the target,
/// or something above it that is needed to tell it apart, has no name.
pub fn link_to<T: Tree>(tree: &mut T, owner: T::Id, target: T::Id) -> Option<String> {
    let names: Vec<String> = above(tree, target)
        .map(|id| tree.name(id).to_string())
        .take_while(|name| !name.is_empty())
        .collect();
    let mut path = String::new();
    for name in names {
        path = match path.is_empty() {
            true => name,
            false => format!("{name}/{path}"),
        };
        if find(tree, owner, &path) == Some(target) {
            return Some(path);
        }
    }
    let same = matches(tree, owner, &path);
    let index = same.iter().position(|id| *id == target)?;
    let link = format!("{path}#{}", index + 1);
    (find(tree, owner, &link) == Some(target)).then_some(link)
}

struct Living<'a>(&'a mut World);

impl Tree for Living<'_> {
    type Id = Entity;

    fn all(&mut self) -> Vec<Entity> {
        let mut named = self
            .0
            .query_filtered::<Entity, (With<Name>, Allow<Disabled>)>();
        named.iter(self.0).collect()
    }

    fn name(&self, id: Entity) -> &str {
        self.0.get::<Name>(id).map_or("", |name| name.as_str())
    }

    fn parent(&self, id: Entity) -> Option<Entity> {
        self.0.get::<ChildOf>(id).map(ChildOf::parent)
    }

    fn place(&self, id: Entity) -> (u64, usize) {
        let siblings = self.parent(id).and_then(|id| self.0.get::<Children>(id));
        match siblings {
            Some(siblings) => (0, siblings.iter().position(|one| one == id).unwrap_or(0)),
            None => real_scene::place_in_file(self.0, id),
        }
    }
}

/// The object that a field of `owner` means. Also those that are switched off.
pub fn in_world(world: &mut World, owner: Entity, link: &str) -> Option<Entity> {
    find(&mut Living(world), owner, link)
}
