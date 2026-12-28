//! Objects of a 3D world that show a fake 3D version of themselves: pictures from all
//! around instead of their model. The object itself stays as it is, with its scripts,
//! its physics and its animations, so a game can go back and forth while it runs.

use std::f32::consts::TAU;

use real_animation::{Animate, Playback, SpriteAnimation, SpritePlayback};
use real_engine::bevy_ecs::change_detection::Tick;
use real_engine::prelude::*;
use real_physics::PhysicsSet;
use real_scene::{
    is_resting, spawn_one, FromPrefab, Hint, OfEditor, Prefabs, Registry, SceneEntity, SceneId,
};
use serde::{Deserialize, Serialize};

/// Shows a sprite in the place of the object's model, as long as
/// [`Fake3dShown`] is on.
#[derive(Component, Debug, Clone, PartialEq, Serialize, Deserialize)]
#[require(Transform)]
#[serde(default)]
pub struct Fake3d {
    /// The prefab with the sprite, such as "sprites/van.prefab.ron".
    pub sprite: String,
    /// It also stands for the objects inside of this one. Otherwise only for the model
    /// of this object itself.
    pub with_inside: bool,
    /// Changes from side to side at once, as in old games and in pixel art. Otherwise
    /// it turns smoothly.
    pub hard_turns: bool,
    /// In how many steps it gets twice as large when the camera comes closer, as in old
    /// games. 0 is smooth.
    pub size_steps: u32,
    /// Where the sprite is from the object.
    pub offset: Vec3,
    /// How it is turned from the object, in radians around X, Y and Z.
    pub turned: Vec3,
    /// How large it is, compared to the object.
    pub scale: Vec3,
}

impl Default for Fake3d {
    fn default() -> Self {
        Self {
            sprite: String::new(),
            with_inside: true,
            hard_turns: false,
            size_steps: 0,
            offset: Vec3::ZERO,
            turned: Vec3::ZERO,
            scale: Vec3::ONE,
        }
    }
}

impl Fake3d {
    fn place(&self) -> Transform {
        let Vec3 { x, y, z } = self.turned % TAU;
        Transform {
            translation: self.offset,
            rotation: Quat::from_euler(EulerRot::YXZ, y, x, z),
            scale: self.scale,
        }
    }
}

/// Marks the sprite that a [`Fake3d`] shows.
#[derive(Component, Debug, Clone, Copy)]
pub struct FakePicture;

/// What an object shows instead of its model now.
#[derive(Component)]
struct Faked {
    of: Fake3d,
    picture: Entity,
    /// The meshes that are left out for it.
    unshown: Vec<Entity>,
}

/// The model became another one while the game runs, such as a car in other colors. The
/// pictures do not show that, so it is seen itself.
#[derive(Component)]
struct Outgrown(Fake3d);

/// When the prefabs changed that the sprites were made from. The systems share it, as each
/// of them would take what it sees for the first time for new.
#[derive(Resource, Default)]
struct MadeFrom(Option<Tick>);

/// There is no such sprite, which was said already.
#[derive(Component)]
struct Missing(String);

pub(crate) fn plugin(app: &mut App) {
    app.world
        .resource_mut::<Registry>()
        .register::<Fake3d>("Fake3d")
        .hint("Fake3d.turned", Hint::Angle);
    app.world.init_resource::<MadeFrom>();
    // Before scripts change something for the first time, so that it is noticed.
    app.add_systems(Stage::First, show);
    app.add_systems(
        Stage::PostUpdate,
        (show, move_along)
            .chain()
            .after(Animate)
            .after(PhysicsSet::Show)
            .before(EngineSet::Transforms),
    );
}

/// The same for tools that show a scene without running it. Before
/// `App::update_transforms`.
pub fn refresh_fake_3d(world: &mut World) {
    world
        .run_system_cached(show)
        .expect("only needs what the plugin adds");
    world
        .run_system_cached(move_along)
        .expect("only needs assets that always exist");
}

fn show(world: &mut World) {
    let on = world.resource::<Fake3dShown>().0;
    // Sprites that were made again have other pictures.
    let prefabs = world.resource_ref::<Prefabs>().last_changed();
    let made_from = world.resource_mut::<MadeFrom>().0.replace(prefabs);
    let renewed = made_from != Some(prefabs);
    let mut old = world.query::<(Entity, &Outgrown, Option<&Fake3d>)>();
    let over: Vec<Entity> = old
        .iter(world)
        .filter(|(_, old, wanted)| !on || renewed || *wanted != Some(&old.0))
        .map(|(entity, ..)| entity)
        .collect();
    for entity in over {
        world.entity_mut(entity).remove::<Outgrown>();
    }
    let mut faked = world.query::<(Entity, &Faked, Option<&Fake3d>)>();
    let is_gone = |entity: Entity| world.get_entity(entity).is_err();
    let mut done = Vec::new();
    for (entity, faked, wanted) in faked.iter(world) {
        let outdated = !on || renewed || is_gone(faked.picture) || wanted != Some(&faked.of);
        let outgrown = !outdated && faked.unshown.iter().any(|mesh| is_gone(*mesh));
        if outdated || outgrown {
            done.push((entity, outgrown));
        }
    }
    for (entity, outgrown) in done {
        let Some(faked) = world.entity_mut(entity).take::<Faked>() else {
            continue;
        };
        world.try_despawn(faked.picture).ok();
        for mesh in faked.unshown {
            show_mesh(world, mesh, true);
        }
        if outgrown {
            world.entity_mut(entity).insert(Outgrown(faked.of));
        }
    }
    if !on {
        return;
    }
    let mut wanted =
        world.query_filtered::<(Entity, &Fake3d), (Without<Faked>, Without<Outgrown>)>();
    let wanted: Vec<(Entity, Fake3d)> = wanted
        .iter(world)
        .filter(|(_, fake)| !fake.sprite.is_empty())
        .map(|(entity, fake)| (entity, fake.clone()))
        .collect();
    for (entity, fake) in wanted {
        put(world, entity, fake);
    }
    leave_out_new(world);
}

/// Adds the sprite. Without one, the model stays.
fn put(world: &mut World, entity: Entity, fake: Fake3d) {
    if !world
        .resource::<Prefabs>()
        .0
        .contains_key(fake.sprite.as_str())
    {
        // It may still be on its way.
        let said = world.get::<Missing>(entity);
        if said.is_none_or(|said| said.0 != fake.sprite) {
            log::warn!("there is no fake 3D sprite `{}` yet", fake.sprite);
            world
                .entity_mut(entity)
                .insert(Missing(fake.sprite.clone()));
        }
        return;
    }
    let description = SceneEntity {
        prefab: Some(fake.sprite.clone()),
        ..Default::default()
    };
    let picture = match spawn_one(world, &description) {
        Ok(picture) => picture,
        Err(error) => {
            log::error!("the fake 3D sprite `{}`: {error}", fake.sprite);
            // Not again with every picture.
            world.entity_mut(entity).insert(Missing(fake.sprite));
            return;
        }
    };
    if let Some(mut views) = world.get_mut::<SpriteViews>(picture) {
        if fake.hard_turns {
            (views.blend, views.smooth) = (0.0, false);
        }
        if fake.size_steps > 0 {
            views.size_steps = fake.size_steps;
        }
    }
    // Scripts that look for the object by its name must not find the sprite.
    let inside = world.get::<Children>(picture).into_iter().flatten();
    for entity in inside.copied().chain([picture]).collect::<Vec<_>>() {
        world.entity_mut(entity).remove::<Name>();
    }
    // The animations of the model say what it shows.
    if let Some(mut animation) = world.get_mut::<SpriteAnimation>(picture) {
        animation.paused = true;
    }
    if world.get::<Standing>(picture).is_none() {
        let standing = Standing {
            turns: true,
            lean: 0.0,
        };
        world.entity_mut(picture).insert(standing);
    }
    world
        .entity_mut(picture)
        .insert((Generated, FakePicture, fake.place(), ChildOf(entity)));
    let mut faked = Faked {
        of: fake,
        picture,
        unshown: Vec::new(),
    };
    for mesh in meshes_of(world, entity, faked.of.with_inside) {
        show_mesh(world, mesh, false);
        faked.unshown.push(mesh);
    }
    world.entity_mut(entity).remove::<Missing>().insert(faked);
}

/// Whether something belongs to the object that it is inside of, and is no object of
/// its own.
fn is_part(world: &World, entity: Entity) -> bool {
    world.get::<FromPrefab>(entity).is_some()
        || world.get::<Generated>(entity).is_some()
        // The parts of vehicles, trees and other things that the engine makes.
        || (world.get::<SceneId>(entity).is_none() && world.get::<OfEditor>(entity).is_none())
}

/// The meshes that the sprite of an object stands for and that are shown now.
fn meshes_of(world: &World, object: Entity, with_inside: bool) -> Vec<Entity> {
    let mut found = Vec::new();
    let mut open = vec![object];
    while let Some(entity) = open.pop() {
        if world.get::<MeshRenderer>(entity).is_some() && world.get::<Unshown>(entity).is_none() {
            found.push(entity);
        }
        let children = world.get::<Children>(entity).into_iter().flatten();
        open.extend(children.copied().filter(|&child| {
            // Those with a sprite of their own take care of themselves.
            world.get::<Fake3d>(child).is_none() && (with_inside || is_part(world, child))
        }));
    }
    found
}

/// What is built or loaded later is left out too.
fn leave_out_new(world: &mut World) {
    let mut new = world.query_filtered::<Entity, (Added<MeshRenderer>, Without<Unshown>)>();
    let new: Vec<Entity> = new.iter(world).collect();
    for mesh in new {
        let above = |entity: &Entity| world.get::<ChildOf>(*entity).map(ChildOf::parent);
        let mut way = std::iter::successors(Some(mesh), above);
        let mut own = true;
        let owner = way.find(|entity| {
            if world.get::<Fake3d>(*entity).is_some() {
                return true;
            }
            own &= is_part(world, *entity);
            false
        });
        let Some(owner) = owner else {
            continue;
        };
        let takes = |faked: &Faked| own || faked.of.with_inside;
        if !world.get::<Faked>(owner).is_some_and(takes) || is_resting(world, mesh) {
            continue;
        }
        show_mesh(world, mesh, false);
        if let Some(mut faked) = world.get_mut::<Faked>(owner) {
            faked.unshown.push(mesh);
        }
    }
}

/// Shows the moment of the animation that the model is in.
fn move_along(
    objects: Query<(Entity, &Faked)>,
    players: Query<&Playback>,
    children: Query<&Children>,
    clips: Res<Assets<AnimationClip>>,
    mut pictures: Query<(&mut SpriteAnimation, &mut SpritePlayback)>,
) {
    for (object, faked) in &objects {
        let Ok((mut animation, mut playback)) = pictures.get_mut(faked.picture) else {
            continue;
        };
        let all = std::iter::once(object).chain(children.iter_descendants(object));
        let mut shown = all.filter_map(|entity| players.get(entity).ok()?.shown());
        let Some((clip, part)) = shown.next() else {
            continue;
        };
        // "models/fox.glb#Run" is "Run" in the sprite.
        let name = clips.name(clip).unwrap_or_default();
        let name = name.rsplit('#').next().unwrap_or(name);
        let Some(known) = animation.clips.iter().find(|clip| clip.name == name) else {
            continue;
        };
        let seconds = part * known.count as f32 / known.pictures_per_second.max(1e-3);
        playback.show_moment(seconds);
        if animation.clip != name {
            animation.clip = name.into();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use real_physics::RigidBody;

    const SPRITE: &str = r#"(version: 1, entities: [(name: Some("Box"), components: {
        "Sprite": (size: (1.0, 1.0)),
        "SpriteViews": (sides: 8, blend: 0.6),
    })])"#;
    const SCENE: &str = r#"(version: 1, entities: [
        (name: Some("Box"), components: {
            "Transform": (scale: (2.0, 2.0, 2.0)),
            "MeshRenderer": (mesh: "cube", material: "default"),
            "RigidBody": (kind: Fixed),
            "Fake3d": (sprite: "sprites/box.prefab.ron", hard_turns: true, with_inside: false),
        }),
        (name: Some("Lid"), parent: Some(0), components: {
            "MeshRenderer": (mesh: "cube", material: "default"),
        }),
        (name: Some("Car"), components: {
            "Car": (), "Fake3d": (sprite: "sprites/box.prefab.ron"),
        }),
        (name: Some("Lost"), components: {
            "MeshRenderer": (mesh: "cube", material: "default"),
            "Fake3d": (sprite: "sprites/nothing.prefab.ron"),
        }),
    ])"#;

    fn app() -> App {
        let mut app = App::new();
        app.insert_resource(real_audio::Audio::silent());
        let files = [
            ("project.ron", "(main_scene: \"a.scene.ron\")"),
            ("sprites/box.prefab.ron", SPRITE),
            ("a.scene.ron", SCENE),
        ];
        let files = files.map(|(name, text)| (name.to_string(), text.into()));
        crate::add_files(&mut app, files.into()).unwrap();
        for _ in 0..3 {
            app.tick(1.0 / 60.0);
        }
        app
    }

    /// Whether the object with this name shows a mesh, itself or in its parts.
    fn shows_mesh(app: &mut App, name: &str) -> bool {
        let world = &mut app.world;
        let mut named = world.query::<(Entity, &Name)>();
        let found = named.iter(world).find(|(_, found)| found.as_str() == name);
        let (object, _) = found.unwrap();
        !meshes_of(world, object, false).is_empty()
    }

    fn pictures(app: &mut App) -> usize {
        let mut all = app.world.query::<(&FakePicture, &Standing)>();
        all.iter(&app.world).count()
    }

    #[test]
    fn a_sprite_is_shown_instead_of_the_model_and_the_object_stays() {
        let mut app = app();
        assert_eq!(pictures(&mut app), 2);
        assert!(!shows_mesh(&mut app, "Box"));
        assert!(!shows_mesh(&mut app, "Car"));
        // Only the box itself, not what lies on it. And nothing disappears without a
        // sprite.
        assert!(shows_mesh(&mut app, "Lid"));
        assert!(shows_mesh(&mut app, "Lost"));
        let mut views = app.world.query::<&SpriteViews>();
        let hard = views.iter(&app.world).filter(|views| views.blend == 0.0);
        assert_eq!(hard.count(), 1);
        let mut bodies = app.world.query::<&RigidBody>();
        assert_eq!(bodies.iter(&app.world).count(), 1);

        app.world.resource_mut::<Fake3dShown>().0 = false;
        app.tick(1.0 / 60.0);
        assert_eq!(pictures(&mut app), 0);
        assert!(shows_mesh(&mut app, "Box") && shows_mesh(&mut app, "Car"));

        app.world.resource_mut::<Fake3dShown>().0 = true;
        app.tick(1.0 / 60.0);
        app.tick(1.0 / 60.0);
        assert_eq!(pictures(&mut app), 2);
        assert!(!shows_mesh(&mut app, "Box") && !shows_mesh(&mut app, "Car"));
    }

    #[test]
    fn a_model_that_changes_while_playing_is_seen_itself() {
        let mut app = app();
        // As scripts do it that choose a color when the game starts.
        let paint = |cars: Query<(Entity, &real_vehicles::Car)>,
                     mut commands: Commands,
                     mut is_done: Local<bool>| {
            if std::mem::replace(&mut *is_done, true) {
                return;
            }
            let (car, look) = cars.single().unwrap();
            commands.entity(car).insert(real_vehicles::Car {
                color: Vec3::new(0.1, 0.2, 0.9),
                ..*look
            });
        };
        app.add_systems(Stage::Update, paint);
        for _ in 0..3 {
            app.tick(1.0 / 60.0);
            assert_eq!(pictures(&mut app), 1);
            let mut names = app.world.query::<&Name>();
            let boxes = names.iter(&app.world).filter(|name| name.as_str() == "Box");
            assert_eq!(boxes.count(), 1);
            assert!(shows_mesh(&mut app, "Car") && !shows_mesh(&mut app, "Box"));
        }
    }

    #[test]
    fn sprites_are_not_saved_with_the_scene() {
        let mut app = app();
        // The parts of a car are made by the engine and have no files.
        let mut cars = app.world.query::<(Entity, &Name)>();
        let car = cars
            .iter(&app.world)
            .find(|(_, name)| name.as_str() == "Car");
        let car = car.unwrap().0;
        app.world.despawn(car);
        let saved = real_scene::capture(&mut app.world, None).unwrap();
        assert_eq!(saved.entities.len(), 3);
    }
}
