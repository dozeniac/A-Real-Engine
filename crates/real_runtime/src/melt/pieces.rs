//! Hot pieces of rock: what a blast throws, and what loses its hold. They fall,
//! cool down and are gone.

use real_engine::prelude::*;
use real_physics::{Collider, RigidBody, Velocity};

/// A hot piece of rock that cools down.
#[derive(Component)]
struct Chunk {
    age: f32,
    life: f32,
}

/// So many pieces lie around at most.
const MOST_CHUNKS: usize = 60;
/// Seconds until a piece is dark.
const COOLS_IN: f32 = 3.5;
/// From white hot to cold.
const CHUNK_STEPS: usize = 10;

#[derive(Resource)]
struct Chunks([Handle<Material>; CHUNK_STEPS]);

/// Small random numbers, enough for effects.
#[derive(Resource, Default)]
struct Luck(u32);

impl Luck {
    /// From 0 to 1.
    pub fn next(&mut self) -> f32 {
        self.0 = self.0.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (self.0 >> 8) as f32 / (1 << 24) as f32
    }

    pub fn between(&mut self, low: f32, high: f32) -> f32 {
        low + (high - low) * self.next()
    }

    /// Somewhere in a ball around zero.
    pub fn ball(&mut self) -> Vec3 {
        let way = Vec3::new(
            self.between(-1.0, 1.0),
            self.between(-1.0, 1.0),
            self.between(-1.0, 1.0),
        );
        way.clamp_length_max(1.0)
    }
}

pub(super) fn plugin(app: &mut App) {
    app.world.init_resource::<Luck>();
    app.add_systems(
        Stage::PostUpdate,
        (
            cool.before(real_melt::MeltSet),
            crumble
                .after(real_melt::MeltSet)
                .before(EngineSet::Transforms),
        ),
    );
}

/// What lost its hold falls down as hot pieces.
fn crumble(world: &mut World) {
    let crumbs = std::mem::take(&mut world.resource_mut::<real_melt::Crumbs>().0);
    // A few of them stand for all.
    let step = crumbs.len().div_ceil(6).max(1);
    for at in crumbs.into_iter().step_by(step) {
        throw(world, at, Vec3::Y * 0.8, 0.06, 1.0);
    }
}

/// Hot pieces that fly off, fall down and cool.
pub(super) fn throw(world: &mut World, at: Vec3, way: Vec3, size: f32, count: f32) {
    let there = world.query::<&Chunk>().iter(world).count();
    let count = (count.round() as usize).min(MOST_CHUNKS.saturating_sub(there));
    if count == 0 {
        return;
    }
    let materials = chunk_materials(world);
    let shapes = world.resource::<Assets<Mesh>>();
    let Some(mesh) = shapes.find("rock").or_else(|| shapes.find("cube")) else {
        return;
    };
    for _ in 0..count {
        let mut luck = world.resource_mut::<Luck>();
        let wide = size * luck.between(0.5, 1.4);
        let scale = Vec3::new(1.0, luck.between(0.5, 1.0), luck.between(0.6, 1.2)) * wide;
        let speed = way.length().max(0.5);
        let way = (way / speed + Vec3::Y * 0.7 + luck.ball() * 0.9).normalize_or(Vec3::Y);
        let place = Transform {
            translation: at + luck.ball() * 0.1,
            rotation: Quat::from_scaled_axis(luck.ball() * 3.0),
            scale,
        };
        let velocity = Velocity {
            linear: way * speed * luck.between(0.4, 1.0),
            angular: luck.ball() * 15.0,
        };
        let life = luck.between(5.0, 8.0);
        world.spawn((
            place,
            velocity,
            RigidBody::dynamic(),
            Collider::cuboid(Vec3::splat(0.9)).with_layers(CHUNK_LAYER, !CHUNK_LAYER),
            MeshRenderer {
                mesh,
                material: materials[0],
            },
            Chunk { age: 0.0, life },
        ));
    }
}

/// Pieces do not push each other, which would cost much for so little.
const CHUNK_LAYER: u32 = 1 << 31;

fn chunk_materials(world: &mut World) -> [Handle<Material>; CHUNK_STEPS] {
    if let Some(known) = world.get_resource::<Chunks>() {
        return known.0;
    }
    let made = std::array::from_fn(|step| {
        let heat = 1.0 - step as f32 / (CHUNK_STEPS - 1) as f32;
        let mut material = Material::lit(srgb(0.24, 0.22, 0.21));
        let glow = Vec3::new(0.3, 0.004, 0.0).lerp(Vec3::new(3.2, 0.8, 0.12), heat * heat);
        material.emissive = glow * heat;
        world.resource_mut::<Assets<Material>>().add(material)
    });
    world.insert_resource(Chunks(made));
    made
}

/// Lets pieces cool down.
fn cool(world: &mut World) {
    let delta = world.resource::<Time>().delta;
    let mut done = Vec::new();
    if let Some(materials) = world.get_resource::<Chunks>().map(|chunks| chunks.0) {
        let mut pieces = world.query::<(Entity, &mut Chunk, &mut MeshRenderer, &mut Transform)>();
        for (entity, mut chunk, mut renderer, mut place) in pieces.iter_mut(world) {
            chunk.age += delta;
            let step = (chunk.age / COOLS_IN * CHUNK_STEPS as f32) as usize;
            let material = materials[step.min(CHUNK_STEPS - 1)];
            if renderer.material != material {
                renderer.material = material;
            }
            // Gets small at the end instead of vanishing.
            if chunk.age > chunk.life {
                place.scale *= 1.0 - (delta * 6.0).min(0.9);
            }
            if chunk.age > chunk.life + 0.6 {
                done.push(entity);
            }
        }
    }
    for entity in done {
        world.try_despawn(entity).ok();
    }
}
