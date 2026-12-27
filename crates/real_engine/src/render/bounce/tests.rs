use glam::{Quat, Vec3, Vec4};

use super::rays::{Boxes, Triangle};
use super::*;
use crate::app::App;
use crate::assets::Assets;
use crate::render::{DirectionalLight, Environment, Material, Mesh, MeshRenderer};

const QUICK: Bake = Bake {
    rays: 512,
    bounces: 4,
};

fn thing(app: &mut App, mesh: Mesh, color: Vec3, place: Transform) {
    let mesh = app.world.resource_mut::<Assets<Mesh>>().add(mesh);
    let material = Material {
        color: color.extend(1.0),
        ..Material::lit(Vec4::ONE)
    };
    let material = app.world.resource_mut::<Assets<Material>>().add(material);
    app.world.spawn((MeshRenderer { mesh, material }, place));
}

fn bake(app: &mut App, light: &BouncedLight) -> LightGrid {
    app.tick(0.0);
    let scene = BounceScene::new(&mut app.world, |_, _| false);
    scene
        .bake(Vec3::ZERO, light, QUICK, &Progress::default())
        .unwrap()
}

/// A box that one is inside of: six thick walls around four meters of room.
fn room(app: &mut App, colors: [Vec3; 6]) {
    for (axis, color) in AXES.into_iter().zip(colors) {
        let size = Vec3::splat(5.0) - axis.abs() * 4.0;
        thing(
            app,
            Mesh::cuboid(size),
            color,
            Transform::from_translation(axis * 2.5),
        );
    }
}

#[test]
fn rays_find_the_same_triangle_as_looking_at_all() {
    let part = |at: usize| ((at * 7919 + 13) % 997) as f32 / 997.0 - 0.5;
    let triangles: Vec<Triangle> = (0..500)
        .map(|at| Triangle {
            corner: Vec3::new(part(at), part(at + 1000), part(at + 2000)) * 10.0,
            one: Vec3::new(part(at + 3000), part(at + 4000), part(at + 5000)) * 4.0,
            two: Vec3::new(part(at + 6000), part(at + 7000), part(at + 8000)) * 4.0,
        })
        .collect();
    let boxes = Boxes::new(&triangles);
    let mut found = 0;
    for at in 0..400 {
        let from = Vec3::new(part(at + 11), part(at + 22), -8.0);
        let way = Vec3::new(part(at + 33), part(at + 44), 1.0).normalize();
        let near = boxes.first(from, way, 100.0, |_| true);
        let single = triangles.iter().filter_map(|one| {
            let alone = Boxes::new(&[*one]);
            alone.first(from, way, 100.0, |_| true).map(|hit| hit.away)
        });
        let single = single.min_by(f32::total_cmp);
        assert_eq!(near.map(|hit| hit.away), single);
        assert_eq!(boxes.any(from, way, 100.0, |_| true), single.is_some());
        found += single.is_some() as u32;
    }
    assert!(found > 30, "{found}");
}

#[test]
fn an_even_sky_lights_everything_alike() {
    let mut app = App::new();
    let mut environment = app.world.resource_mut::<Environment>();
    environment.ambient = 1.0;
    environment.sky = Vec4::ONE;
    environment.horizon = Vec4::ONE;
    let light = BouncedLight {
        size: Vec3::splat(2.0),
        spacing: 1.0,
        ..Default::default()
    };
    let grid = bake(&mut app, &light);
    assert_eq!(grid.places.len(), 27);
    let up = grid.look(Vec3::ZERO, Vec3::Y);
    assert!((up - Vec4::ONE).abs().max_element() < 0.02, "{up}");
}

#[test]
fn a_closed_room_is_dark_and_a_glowing_wall_lights_it_with_its_color() {
    let mut app = App::new();
    room(&mut app, [Vec3::splat(0.5); 6]);
    let light = BouncedLight {
        size: Vec3::splat(5.0),
        spacing: 0.5,
        ..Default::default()
    };
    let sun = (DirectionalLight::default(), Transform::default());
    app.world.spawn(sun);
    let dark = bake(&mut app, &light);
    for normal in AXES {
        let seen = dark.look(normal * -1.99, normal);
        assert!(seen.max_element() < 1e-3, "{normal} {seen}");
    }

    let red = app.world.resource_mut::<Assets<Material>>().add(Material {
        emissive: Vec3::new(2.0, 0.0, 0.0),
        ..Material::lit(Vec4::ONE)
    });
    let mesh = app
        .world
        .resource_mut::<Assets<Mesh>>()
        .add(Mesh::cuboid(Vec3::splat(0.5)));
    let lamp = MeshRenderer {
        mesh,
        material: red,
    };
    app.world.spawn((lamp, Transform::from_xyz(0.0, 1.0, 0.0)));
    let lit = bake(&mut app, &light);
    let floor = lit.look(Vec3::Y * -1.99, Vec3::Y);
    assert!(
        floor.x > 0.02 && floor.y < 1e-3 && floor.w < 1e-3,
        "{floor}"
    );
    // Below the lamp is brighter than a corner.
    let corner = lit.look(Vec3::new(1.9, -1.99, 1.9), Vec3::Y);
    assert!(floor.x > corner.x * 1.5, "{floor} {corner}");
}

#[test]
fn a_red_wall_in_the_sun_makes_the_floor_beside_it_red() {
    let mut app = App::new();
    let mut environment = app.world.resource_mut::<Environment>();
    environment.ambient = 0.0;
    let gray = Vec3::splat(0.5);
    let red = Vec3::new(0.8, 0.05, 0.05);
    thing(
        &mut app,
        Mesh::cuboid(Vec3::new(8.0, 1.0, 8.0)),
        gray,
        Transform::from_xyz(0.0, -0.5, 0.0),
    );
    thing(
        &mut app,
        Mesh::cuboid(Vec3::new(1.0, 4.0, 8.0)),
        red,
        Transform::from_xyz(-1.5, 2.0, 0.0),
    );
    // Shines flat against the wall.
    let away = Transform {
        rotation: Quat::from_rotation_arc(Vec3::NEG_Z, Vec3::new(-1.0, -0.2, 0.0).normalize()),
        ..Default::default()
    };
    app.world.spawn((DirectionalLight::default(), away));
    let light = BouncedLight {
        size: Vec3::splat(4.0),
        spacing: 0.25,
        ..Default::default()
    };
    let grid = bake(&mut app, &light);
    let near = grid.look(Vec3::new(-0.7, 0.0, 0.0), Vec3::Y);
    let far = grid.look(Vec3::new(1.8, 0.0, 0.0), Vec3::Y);
    assert!(
        near.x > near.y * 3.0 && near.x > far.x * 1.5,
        "{near} {far}"
    );
}

#[test]
fn files_bring_the_same_light_back() {
    let count = UVec3::new(3, 2, 4);
    let grid = LightGrid {
        low: Vec3::new(-1.0, 0.0, 2.0),
        size: Vec3::new(3.0, 1.0, 2.0),
        count,
        places: (0..24)
            .map(|at| {
                std::array::from_fn(|side| Vec4::new(at as f32, side as f32 * 0.25, 0.001, 0.5))
            })
            .collect(),
    };
    let bytes = grid.to_bytes();
    let again = LightGrid::from_bytes(&bytes).unwrap();
    assert_eq!(
        (again.low, again.size, again.count),
        (grid.low, grid.size, count)
    );
    let pairs = grid
        .places
        .iter()
        .flatten()
        .zip(again.places.iter().flatten());
    for (one, other) in pairs {
        assert!((*one - *other).abs().max_element() < 1e-3 + one.max_element() * 1e-3);
    }
    assert!(LightGrid::from_bytes(&bytes[..bytes.len() - 1]).is_err());
    assert!(LightGrid::from_bytes(b"something else").is_err());
}
