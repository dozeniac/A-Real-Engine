//! Writes the ground, the snow and the scene of `games/landscape`. Its scripts,
//! materials and interface are ordinary files of that project.
//!
//! `cargo run -p real_demos --example landscape_files`

use std::fmt::Write;
use std::path::Path;

use real_engine::glam::UVec3;
use real_engine::model::{Model, ModelNode};
use real_engine::prelude::*;
use real_terrain::Layer;

/// Blocks of 32 cells along each side, and the meters of a cell.
const BLOCKS: u32 = 5;
const CELL: f32 = 0.5;
/// How far the ground goes down below the water, whose surface is at zero.
const BELOW: f32 = 5.0;
const SEA_BED: f32 = -4.4;
/// Half the width of the island, and how round its corners are.
const ISLAND: f32 = 31.0;
const ROUND: f32 = 17.0;
/// From the coast inland, until the ground has its full height.
const COAST: f32 = 8.0;
/// Where the mesh of the snow lies: its middle and width, and how many squares it has
/// along a side in both styles.
const SNOW: Vec2 = Vec2::new(4.0, -2.0);
const SNOW_WIDTH: f32 = 60.0;
const SNOW_FINE: u32 = 200;
const SNOW_LOW: u32 = 60;
/// How far the snow is above the ground, and how deep its edge goes into it.
const SNOW_DEEP: f32 = 0.18;
const SNOW_EDGE: f32 = -0.3;
/// The low version has long edges, which must not go through the ground.
const SNOW_LOW_LIFT: f32 = 0.16;

const LAKE: Vec2 = Vec2::new(0.0, 6.0);
/// The middle and width of the polished floor, and how far it is above the ground.
const FLOOR: Vec2 = Vec2::new(-20.0, 19.4);
const FLOOR_WIDTH: f32 = 7.0;
const FLOOR_ABOVE: f32 = 0.25;
/// Where the player starts, and where they look, in degrees to the left.
const START: Vec2 = Vec2::new(-7.4, 15.4);
const START_TURN: f32 = -38.0;
/// From the ground to the middle of the player, and from there to the eyes.
const MIDDLE: f32 = 1.0;
const EYES: f32 = 0.7;

/// How far a place is inside of the coast, negative in the sea.
fn inland(x: f32, z: f32) -> f32 {
    let corner = Vec2::new(x, z).abs() - ISLAND + ROUND;
    let outside = corner.max(Vec2::ZERO).length() + corner.max_element().min(0.0) - ROUND;
    let waves = (x * 0.31 + 1.3).sin() * (z * 0.27 + 0.4).cos() * 1.4;
    waves - outside
}

/// A lake in the middle, a meadow on the left, and snowy hills on the right and behind.
fn ground(x: f32, z: f32) -> f32 {
    let bumps = (x * 0.31).sin() * (z * 0.27).cos() * 0.35;
    let hills = ((x - 6.0) * 0.12).clamp(0.0, 1.0) + ((-z - 6.0) * 0.08).clamp(0.0, 1.0);
    let ridges = (x * 0.42 + z * 0.2).sin() * 1.1 + (z * 0.55 - x * 0.13).cos() * 0.9;
    let shore = ((Vec2::new(x, z).distance(LAKE) - 6.0) * 0.28).clamp(-1.0, 0.45);
    let land = shore * 2.0 + bumps + hills * (2.6 + ridges);
    let inland = inland(x, z);
    let part = (inland / COAST).clamp(0.0, 1.0);
    let part = part * part * (3.0 - 2.0 * part);
    let beach = (inland * 0.35 - 0.3).max(SEA_BED);
    beach + (land - beach) * part
}

/// How much snow lies at a place, negative where there is none.
fn snowy(x: f32, z: f32) -> f32 {
    let edge = (x * 0.9).sin() * 0.8 + (z * 0.7).cos() * 0.8;
    let hills = ((x - 5.0 + edge) * 0.5).max((-z - 6.0 + edge) * 0.5);
    // The beach and the shore of the lake are free of it.
    hills
        .min((inland(x, z) - 3.0) * 0.4)
        .min((ground(x, z) - 0.3) * 1.5)
}

fn snow_top(x: f32, z: f32) -> f32 {
    ground(x, z) + snowy(x, z).clamp(SNOW_EDGE, SNOW_DEEP)
}

/// The Z of the middle of the path through the meadow.
fn path_middle(x: f32) -> f32 {
    12.0 + (x * 0.22).sin() * 2.2 + (x * 0.07).cos() * 1.5
}

fn terrain() -> Vec<u8> {
    let depth = |place: Vec3| {
        let near = |x: f32, z: f32| ground(place.x + x, place.z + z);
        let slope = Vec2::new(
            near(1.0, 0.0) - near(-1.0, 0.0),
            near(0.0, 1.0) - near(0.0, -1.0),
        );
        // Divided by how steep it is, the height above is a distance.
        (near(0.0, 0.0) - place.y) / (1.0 + slope.length_squared() * 0.25).sqrt()
    };
    let paint = |place: Vec3| {
        let from_floor = (Vec2::new(place.x, place.z) - FLOOR).abs().max_element();
        // Nothing grows under the snow and the floor, and the coast is a beach.
        if snowy(place.x, place.z) > -0.3 || from_floor < FLOOR_WIDTH * 0.5 + 0.2 {
            Layer::Bare
        } else if ground(place.x, place.z) < 0.35 {
            Layer::Sand
        } else {
            Layer::Auto
        }
    };
    let size = UVec3::new(BLOCKS, 1, BLOCKS);
    real_terrain::shaped(size, CELL, BELOW, depth, Some(&paint)).to_bytes()
}

/// The snow, only where some lies.
fn snow(squares: u32, lift: f32) -> Vec<u8> {
    let height = |x: f32, z: f32| snow_top(x + SNOW.x, z + SNOW.y) + lift;
    let mut mesh = Mesh::terrain(SNOW_WIDTH, squares, height);
    let bare = |index: &u32| {
        let [x, _, z] = mesh.vertices[*index as usize].position;
        snowy(x + SNOW.x, z + SNOW.y) <= SNOW_EDGE
    };
    let shown = mesh.indices.chunks(3).filter(|face| !face.iter().all(bare));
    let indices: Vec<u32> = shown.flatten().copied().collect();
    // Without the corners that nothing uses any more.
    let mut places = vec![None; mesh.vertices.len()];
    let mut vertices = Vec::new();
    mesh.indices = indices
        .into_iter()
        .map(|index| {
            *places[index as usize].get_or_insert_with(|| {
                vertices.push(mesh.vertices[index as usize]);
                vertices.len() as u32 - 1
            })
        })
        .collect();
    mesh.vertices = vertices;
    let node = ModelNode {
        name: "snow".into(),
        parent: None,
        transform: Transform::default(),
        mesh: Some(0),
        material: None,
    };
    let model = Model {
        images: Vec::new(),
        materials: Vec::new(),
        meshes: vec![("snow".into(), mesh)],
        nodes: vec![node],
        animations: Vec::new(),
    };
    model.to_bytes().expect("a model")
}

/// Text of a scene file.
#[derive(Default)]
struct Scene {
    text: String,
    count: usize,
}

impl Scene {
    /// Returns its position, for what is inside of it.
    fn add(
        &mut self,
        name: &str,
        parent: Option<usize>,
        prefab: Option<&str>,
        place: Transform,
        parts: &[(&str, &str)],
    ) -> usize {
        let [x, y, z] = place.translation.to_array();
        let [a, b, c, d] = place.rotation.to_array();
        let [wide, high, deep] = place.scale.to_array();
        let text = &mut self.text;
        write!(text, "        (\n            name: Some({name:?}),\n").unwrap();
        if let Some(parent) = parent {
            writeln!(text, "            parent: Some({parent}),").unwrap();
        }
        if let Some(prefab) = prefab {
            writeln!(text, "            prefab: Some({prefab:?}),").unwrap();
        }
        write!(
            text,
            "            components: {{\n                \"Transform\": (translation: ({x:.3}, {y:.3}, {z:.3}), \
             rotation: ({a:.4}, {b:.4}, {c:.4}, {d:.4}), scale: ({wide:.3}, {high:.3}, {deep:.3})),\n"
        )
        .unwrap();
        for (kind, settings) in parts {
            writeln!(text, "                {kind:?}: {settings},").unwrap();
        }
        text.push_str("            },\n        ),\n");
        self.count += 1;
        self.count - 1
    }

    fn thing(&mut self, name: &str, place: Transform, parts: &[(&str, &str)]) -> usize {
        self.add(name, None, None, place, parts)
    }
}

/// On the ground, or so far above it.
fn on(x: f32, z: f32, above: f32) -> Transform {
    Transform::from_xyz(x, ground(x, z) + above, z)
}

fn turned(radians: f32) -> Quat {
    Quat::from_rotation_y(radians)
}

const ENVIRONMENT: &str = "(
    version: 1,
    environment: Some((
        sky: (0.0369, 0.2051, 0.6308, 1),
        horizon: (0.5089, 0.7157, 0.8963, 1),
        skybox: (clouds: 0.5, cloud_softness: 0.7, cloud_size: 1.3),
        ambient: 0.8,
        fog_density: 0.0035,
        shadow_distance: 48,
        shadow_resolution: 4096,
        shadow_softness: 1.5,
        shadow_strength: 0.85,
        ambient_occlusion: 0.7,
        ambient_occlusion_radius: 0.8,
        reflections: true,
        look: (contrast: 1.08, saturation: 1.12, temperature: 0.05, bloom: 0.3, bloom_threshold: 0.8, vignette: 0.15),
        trail_center: (8, 0),
        trail_size: 56,
        trail_refill: 90,
    )),
    entities: [
";

/// Firs: X, Z, height and turn.
const FIRS: [[f32; 4]; 16] = [
    [-21.0, 3.0, 5.8, 0.3],
    [-17.5, -1.5, 5.0, 1.9],
    [-24.0, 8.5, 6.6, 4.0],
    [-13.0, -5.0, 5.4, 2.6],
    [-6.5, -4.5, 6.2, 5.1],
    [-25.0, -3.0, 5.6, 0.9],
    [-3.5, 19.0, 5.2, 3.3],
    [-9.0, 21.5, 6.0, 1.2],
    [4.0, 20.0, 4.8, 5.7],
    [-13.5, 23.0, 5.2, 2.2],
    [13.0, 20.0, 5.6, 0.6],
    [20.5, 12.5, 6.4, 1.4],
    [22.0, -2.0, 5.4, 3.9],
    [16.0, -15.0, 6.2, 5.0],
    [2.0, -17.0, 5.8, 0.1],
    [-12.0, -17.5, 6.6, 2.9],
];
/// Broad-leaved trees: X, Z, height and turn.
const TREES: [[f32; 4]; 5] = [
    [-15.0, 4.2, 4.6, 1.0],
    [-22.5, 13.2, 5.2, 2.4],
    [-19.2, 9.0, 4.2, 0.2],
    [-5.6, 24.0, 4.8, 4.4],
    [-11.4, 18.6, 4.4, 5.3],
];
const BARRELS: [[f32; 3]; 3] = [[-9.0, 7.6, 0.4], [-8.7, 6.3, 2.2], [-12.3, 5.4, 4.4]];
/// X, Z, how high above the ground, and turn.
const CRATES: [[f32; 4]; 4] = [
    [-11.2, 6.2, 0.0, 0.2],
    [-10.1, 6.5, 0.0, -0.3],
    [-10.7, 6.3, 1.0, 0.6],
    [-9.9, 5.3, 0.0, 1.0],
];
/// Blocks of ice: X, Z, size and turn.
const ICE: [(f32, f32, [f32; 3], f32); 3] = [
    (8.6, -1.6, [1.7, 2.1, 1.6], 0.5),
    (6.9, -2.7, [1.25, 1.35, 1.25], 1.1),
    (9.9, -2.6, [1.0, 0.95, 1.0], 0.1),
];
/// Stones in the lake and beside it, and boulders in the snow: X, Z, width, and whether
/// snow lies on it.
const STONES: [(f32, f32, f32, bool); 9] = [
    (-1.5, 5.0, 1.8, false),
    (0.3, 4.2, 1.2, false),
    (1.2, 6.8, 2.2, false),
    (-0.6, 8.2, 1.0, false),
    (-7.4, 9.0, 1.3, false),
    (7.5, 3.0, 2.5, true),
    (10.5, 0.5, 2.1, true),
    (17.0, 6.0, 2.8, true),
    (-2.0, -12.0, 2.4, true),
];

/// Bushes on the meadow, away from everything else: X, Z, size and turn.
fn bushes() -> Vec<[f32; 4]> {
    let mut random = 23u32;
    let mut chance = move || {
        random = random.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (random >> 8) as f32 / (1 << 24) as f32
    };
    let mut kept = vec![[START.x, START.y, 2.4], [FLOOR.x, FLOOR.y, 5.2]];
    kept.extend(FIRS.iter().chain(&TREES).map(|[x, z, ..]| [*x, *z, 1.0]));
    kept.extend(BARRELS.iter().map(|[x, z, _]| [*x, *z, 0.6]));
    kept.extend(CRATES.iter().map(|[x, z, ..]| [*x, *z, 0.8]));
    // The round of the walker.
    kept.push([-13.5, 10.0, 2.6]);
    let mut bushes = Vec::new();
    for _ in 0..140 {
        let (x, z) = ((chance() - 0.5) * 50.0, (chance() - 0.5) * 50.0);
        let (size, turn) = (0.75 + 0.55 * chance(), chance() * 6.3);
        let free = kept
            .iter()
            .all(|[a, b, wide]| Vec2::new(x - a, z - b).length() > size + wide);
        let on_path = (z - path_middle(x)).abs() < 1.2 + size;
        if free && !on_path && ground(x, z) > 0.6 && snowy(x, z) < -0.3 {
            kept.push([x, z, size * 0.6]);
            bushes.push([x, z, size, turn]);
        }
    }
    bushes
}

/// The settings of a path along the meadow, from one X to another.
fn path(from: f32, to: f32, more: &str) -> String {
    let count = (to - from) as usize;
    let points: Vec<String> = (0..=count)
        .map(|step| {
            let x = from + (to - from) * step as f32 / count as f32;
            let z = path_middle(x);
            format!("({x:.2}, {:.2}, {z:.2})", ground(x, z))
        })
        .collect();
    format!("(points: [{}], width: 1.9, {more})", points.join(", "))
}

/// The settings of the script that leads someone around.
fn route(at: [f32; 2], reach: [f32; 2], seconds: f32, start: f32, more: &str) -> String {
    let [x, z] = at;
    let [wide, deep] = reach;
    format!(
        "[(file: \"scripts/route.lua\", values: {{\"middle\": Vector(({x}, 0, {z})), \
         \"reach\": Vector(({wide}, 0, {deep})), \"seconds\": Number({seconds}), \"from\": Number({start}){more}}})]"
    )
}

fn plants(scene: &mut Scene) {
    let group = scene.thing("Plants", Transform::default(), &[]);
    let mut plant = |name: &str, place: Transform, settings: String| {
        let parts = [("Plant", settings.as_str())];
        scene.add(name, Some(group), None, place, &parts);
    };
    for (index, [x, z, tall, turn]) in FIRS.into_iter().enumerate() {
        let white = if snowy(x, z) > -0.2 {
            ", snow: 0.7"
        } else {
            ""
        };
        let settings = format!(
            "(kind: Fir, seed: {}, height: {tall}, width: {:.2}, trunk: {:.2}{white})",
            index % 4 + 1,
            tall * 0.6,
            tall * 0.036
        );
        plant("Fir", on(x, z, -0.06).with_rotation(turned(turn)), settings);
    }
    for (index, [x, z, tall, turn]) in TREES.into_iter().enumerate() {
        let settings = format!(
            "(kind: Leafy, seed: {}, height: {tall}, width: {:.2}, trunk: {:.2})",
            index % 3 + 1,
            tall * 0.86,
            tall * 0.045
        );
        plant(
            "Tree",
            on(x, z, -0.06).with_rotation(turned(turn)),
            settings,
        );
    }
    for (index, [x, z, size, turn]) in bushes().into_iter().enumerate() {
        let blossoms = [0.0, 0.5, 0.0][index % 3];
        let place = on(x, z, -0.04).with_rotation(turned(turn));
        let settings = format!(
            "(kind: Bush, seed: {}, blossoms: {blossoms})",
            index % 3 + 1
        );
        plant("Bush", place.with_scale(Vec3::splat(size)), settings);
    }
}

fn things(scene: &mut Scene) {
    let group = scene.thing("Things", Transform::default(), &[]);
    let mut prop = |name: &str, place: Transform, settings: String| {
        let parts = [("Prop", settings.as_str())];
        scene.add(name, Some(group), None, place, &parts);
    };
    for [x, z, turn] in BARRELS {
        let place = on(x, z, -0.04).with_rotation(turned(turn));
        prop("Barrel", place, "(kind: Barrel, metal: true)".into());
    }
    for [x, z, above, turn] in CRATES {
        let place = on(x, z, above - 0.05).with_rotation(turned(turn));
        prop("Crate", place, "(kind: Crate, metal: true)".into());
    }
    for (index, (x, z, [wide, high, deep], turn)) in ICE.into_iter().enumerate() {
        let lean = Quat::from_euler(EulerRot::YXZ, turn, 0.06, 0.05);
        let settings = format!(
            "(kind: IceBlock, seed: {}, size: ({wide}, {high}, {deep}))",
            index + 1
        );
        prop("Ice", on(x, z, -0.12 * high).with_rotation(lean), settings);
    }
    for (index, (x, z, wide, white)) in STONES.into_iter().enumerate() {
        let top = if white { ", top: Snow" } else { "" };
        let settings = format!(
            "(kind: Rock, seed: {}, size: ({wide}, {:.2}, {:.2}){top})",
            index % 5 + 1,
            wide * 0.7,
            wide * 0.88
        );
        let place = on(x, z, -0.12 * wide).with_rotation(turned(index as f32 * 1.7));
        prop("Rock", place, settings);
    }
}

/// A polished floor with pillars and a ball on it, which it mirrors.
fn mirror(scene: &mut Scene) {
    let top = ground(FLOOR.x, FLOOR.y) + FLOOR_ABOVE;
    let at = |x: f32, y: f32, z: f32| Transform::from_xyz(FLOOR.x + x, top + y, FLOOR.y + z);
    let renderer = |mesh: &str, material: &str| {
        format!("(mesh: {mesh:?}, material: \"materials/{material}.material.ron\")")
    };
    // Deep enough to reach the ground where that lies lower.
    let slab = at(0.0, -1.1, 0.0).with_scale(Vec3::new(FLOOR_WIDTH, 2.2, FLOOR_WIDTH));
    let floor = renderer("cube", "polished");
    scene.thing(
        "Polished floor",
        slab,
        &[("MeshRenderer", &floor), ("Collider", "()")],
    );
    let corners = [(-2.4, -2.4), (2.4, -2.4), (-2.4, 2.4), (2.4, 2.4)];
    for ((x, z), material) in corners
        .into_iter()
        .zip(["wood", "brass", "red_paint", "stone"])
    {
        let pillar = renderer("cylinder", material);
        scene.thing(
            "Pillar",
            at(x, 1.2, z).with_scale(Vec3::new(0.6, 2.4, 0.6)),
            &[("MeshRenderer", &pillar), ("Collider", "()")],
        );
    }
    let ball = renderer("sphere", "brass");
    scene.thing(
        "Ball",
        at(0.0, 0.8, 0.0).with_scale(Vec3::splat(1.6)),
        &[
            ("MeshRenderer", &ball),
            ("Collider", "(shape: Sphere(radius: 0.5))"),
        ],
    );
}

/// Those who walk around, a snowball that rolls, and a buoy on the lake.
fn movers(scene: &mut Scene) {
    let walk = "(model: \"Person\", clip: \"Walk\", speed: 0.8)";
    let mut walker = |name: &str, looks: &str, script: String, more: &[(&str, &str)]| {
        let mut parts = vec![
            ("Figure", looks),
            ("AnimationPlayer", walk),
            ("Scripts", script.as_str()),
        ];
        parts.extend(more);
        scene.thing(name, Transform::default(), &parts);
    };
    walker(
        "Walker in the meadow",
        "(height: 1.8, hat: Straw)",
        route([-13.5, 10.0], [2.2, 1.2], 14.0, 0.0, ""),
        &[("Presence", "(radius: 1.3)")],
    );
    walker(
        "Walker in the snow",
        "(height: 1.8, seed: 3, scarf: true, boots: true)",
        route([14.0, 6.0], [4.8, 2.6], 24.0, 0.2, ""),
        &[("SnowTrail", "(kind: Footprints, width: 0.5)")],
    );
    let ball = "(mesh: \"sphere\", material: \"materials/snowball.material.ron\")";
    let script = route(
        [13.2, -3.4],
        [3.6, 1.9],
        26.0,
        0.5,
        ", \"lift\": Number(0.5), \"rolls\": Number(0.45)",
    );
    scene.thing(
        "Snowball",
        Transform::default().with_scale(Vec3::splat(0.9)),
        &[
            ("MeshRenderer", ball),
            ("SnowTrail", "(kind: Path, width: 0.7)"),
            ("Scripts", &script),
        ],
    );
    let buoy = "(mesh: \"sphere\", material: \"materials/red_paint.material.ron\")";
    scene.thing(
        "Buoy",
        Transform::from_xyz(-1.8, 0.0, 9.2).with_scale(Vec3::splat(0.7)),
        &[
            ("MeshRenderer", buoy),
            ("Presence", "(radius: 0.45)"),
            ("Scripts", "[(file: \"scripts/float.lua\")]"),
        ],
    );
}

fn player(scene: &mut Scene) {
    let place = on(START.x, START.y, MIDDLE);
    let player = scene.thing(
        "Player",
        place,
        &[
            ("Collider", "(shape: Capsule(radius: 0.4, height: 1.8))"),
            ("CharacterController", "()"),
            ("Presence", "(radius: 0.8)"),
            ("Footsteps", "()"),
            ("SnowTrail", "(kind: Footprints, width: 0.5)"),
            (
                "Scripts",
                "[(file: \"scripts/walk.lua\"), (file: \"scripts/trail.lua\")]",
            ),
        ],
    );
    // What turns with the player. A figure would go in here.
    scene.add("Body", Some(player), None, Transform::default(), &[]);
    let mut eyes = place;
    eyes.translation.y += EYES;
    eyes.rotation = turned(START_TURN.to_radians());
    let script = format!(
        "[(file: \"scripts/first_person.lua\", values: {{\"turn\": Number({START_TURN}), \"eye_height\": Number({EYES})}})]"
    );
    scene.thing(
        "Camera",
        eyes,
        &[
            ("Camera", "()"),
            ("AudioListener", "(ignore_z: false, pan_strength: 0.8)"),
            ("Scripts", &script),
        ],
    );
}

fn scene() -> String {
    let mut scene = Scene::default();
    scene.thing(
        "Sun",
        Transform::default().looking_at(Vec3::new(-0.55, -0.62, -0.45), Vec3::Y),
        &[(
            "DirectionalLight",
            "(color: (1, 0.94, 0.84), intensity: 2.8)",
        )],
    );
    scene.thing(
        "Ground",
        Transform::default(),
        &[(
            "Terrain",
            "(ground: \"terrain/island.terrain\", material: \"materials/ground.material.ron\", \
             grass: Some(\"materials/grass.material.ron\"), grass_height: 0.42, grass_amount: 45)",
        )],
    );
    scene.thing(
        "Snow",
        Transform::from_xyz(SNOW.x, 0.0, SNOW.y),
        &[(
            "MeshRenderer",
            "(mesh: \"models/snow.glb#snow\", material: \"materials/snow.material.ron\")",
        )],
    );
    scene.thing(
        "Water",
        Transform::default().with_scale(Vec3::new(12.0, 1.0, 12.0)),
        &[(
            "MeshRenderer",
            "(mesh: \"water plane\", material: \"materials/water.material.ron\")",
        )],
    );
    scene.thing(
        "Sea bed",
        Transform::from_xyz(0.0, SEA_BED - 0.05, 0.0).with_scale(Vec3::new(260.0, 1.0, 260.0)),
        &[(
            "MeshRenderer",
            "(mesh: \"plane\", material: \"materials/sand.material.ron\")",
        )],
    );
    for (from, to, more) in [
        (-27.0, -11.0, "surface: Earth"),
        (0.0, 6.0, "surface: Earth, seed: 2"),
        (
            -12.0,
            1.0,
            "surface: Cobblestones, sides: Grass, layer: 1, seed: 3",
        ),
    ] {
        let settings = path(from, to, more);
        scene.thing("Path", Transform::default(), &[("Pathway", &settings)]);
    }
    // Nobody swims off the edge of the world.
    let far = BLOCKS as f32 * CELL * 16.0 - 1.0;
    for (name, x, z) in [
        ("East border", 1.0, 0.0),
        ("West border", -1.0, 0.0),
        ("South border", 0.0, 1.0),
        ("North border", 0.0, -1.0),
    ] {
        let size = Vec3::new(
            if x == 0.0 { far * 2.0 } else { 1.0 },
            60.0,
            if z == 0.0 { far * 2.0 } else { 1.0 },
        );
        let wall = format!("(shape: Box(size: ({}, {}, {})))", size.x, size.y, size.z);
        scene.thing(
            name,
            Transform::from_xyz(x * far, 20.0, z * far),
            &[("Collider", &wall)],
        );
    }
    player(&mut scene);
    movers(&mut scene);
    mirror(&mut scene);
    plants(&mut scene);
    things(&mut scene);
    scene.add(
        "Interface",
        None,
        Some("prefabs/interface.prefab.ron"),
        Transform::default(),
        &[],
    );
    scene.thing(
        "Music",
        Transform::default(),
        &[(
            "AudioSource",
            "(sound: \"sounds/music.ogg\", group: Music, volume: 0.5, looping: true, falloff: None)",
        )],
    );
    format!("{ENVIRONMENT}{}    ],\n)\n", scene.text)
}

fn main() {
    let game = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../games/landscape");
    let write = |name: &str, bytes: &[u8]| {
        std::fs::write(game.join(name), bytes).expect("a file of the game");
        println!("{name}: {} KB", bytes.len() / 1000);
    };
    write("terrain/island.terrain", &terrain());
    write("models/snow.glb", &snow(SNOW_FINE, 0.0));
    write("models/snow_low.glb", &snow(SNOW_LOW, SNOW_LOW_LIFT));
    write("scenes/main.scene.ron", scene().as_bytes());
}
