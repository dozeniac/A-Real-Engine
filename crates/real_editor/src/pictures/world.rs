//! Pictures of what stands in scenes: sprites, worlds, plants, melting things and models that replace others.

use super::{Robot, SIZE};
use crate::panels::find_by_name;
use crate::templates::{Game, Kind, Recipe};
use crate::workspace::{Action, Dialog, Tab};
use egui::{vec2, Pos2};
use real_engine::prelude::Vec3;
use real_runtime::AssetKind;
use std::path::Path;

/// A picture of the crate on white, as URage Now would paint it.
pub(crate) fn painted_crate() -> Result<Vec<u8>, String> {
    let recipe = real_sprites::SpriteRecipe {
        model: "crate.glb".into(),
        turn: 32.0,
        tilt: 18.0,
        height: 1.0,
        pixels_per_meter: 700,
        looks: real_sprites::Looks::Smooth,
        ..Default::default()
    };
    let mut studio = real_sprites::Studio::open()?;
    let source = real_sprites::Source::model(&crate::kinds::crate_file(false));
    let made = studio.make(&recipe, &source, &mut |_, _| true)?;
    let made = made.and_then(|made| made.smooth).ok_or("no picture")?;
    let mut white = image::RgbaImage::from_pixel(1024, 1024, image::Rgba([255; 4]));
    let room = |all: u32, own: u32| (all as i64 - own as i64) / 2;
    let (left, top) = (
        room(1024, made.colors.width()),
        room(1024, made.colors.height()),
    );
    image::imageops::overlay(&mut white, &made.colors, left, top);
    let mut png = std::io::Cursor::new(Vec::new());
    white
        .write_to(&mut png, image::ImageFormat::Png)
        .map_err(|error| error.to_string())?;
    Ok(png.into_inner())
}

/// The window for sprites in every state, and the sprite in a scene.
pub(super) fn sprites_tour(robot: &mut Robot, folder: &Path) -> Result<(), String> {
    let mut number = 0;
    let mut save = |robot: &mut Robot, name: &str| {
        number += 1;
        robot.save_picture(&folder.join(format!("{number:02}-{name}.png")))
    };
    let project = folder.join(format!("project-{}-sprites", std::process::id()));
    robot
        .editor
        .create(&project, &Recipe::new("Sprites", Kind::TwoD, Game::Empty));
    robot.wait(3);
    robot.workspace().open_sprite(None);
    robot.wait(20);
    save(robot, "no-models")?;
    robot.workspace().dialog = None;
    for (name, bytes) in [
        ("hero", crate::kinds::figure_file()),
        ("crate", crate::kinds::crate_file(false)),
    ] {
        let file = format!("models/{name}.glb");
        robot.workspace().project.write(&file, bytes)?;
    }
    robot.workspace().refresh();
    robot.workspace().open_sprite(None);
    robot.show_folder(AssetKind::Model, folder)?;
    save(robot, "choose")?;
    let hero = robot.spot("model models/hero.glb")?;
    robot.click(hero);
    save(robot, "first")?;
    robot.finish_sprite()?;
    robot.wait(2);
    save(robot, "new")?;
    let right = robot.spot("quarter 90")?;
    robot.click(right);
    robot.finish_sprite()?;
    let more = robot.spot("more 0")?;
    robot.click(more);
    robot.wait(3);
    save(robot, "turned")?;
    let make = robot.spot("make images")?;
    robot.click(make);
    robot.wait(3);
    save(robot, "made")?;
    for view in ["Smooth", "Normal map", "Pixel art"] {
        let button = robot.spot(&format!("view {view}"))?;
        robot.click(button);
        robot.wait(8);
        save(robot, &view.to_lowercase().replace(' ', "-"))?;
    }
    let all = robot.spot("view All")?;
    robot.click(all);
    let turning = robot.spot("choice Turning")?;
    robot.click(turning);
    robot.finish_sprite()?;
    robot.wait(3);
    save(robot, "outdated")?;
    // Somebody painted on it.
    let image = image::RgbaImage::from_pixel(4, 4, image::Rgba([255, 0, 0, 255]));
    let path = robot.workspace().project.path("images/hero.png");
    image.save(path).map_err(|error| error.to_string())?;
    let make = robot.spot("make images")?;
    robot.click(make);
    robot.wait(3);
    save(robot, "in-the-way")?;
    let replace = robot.spot("replace images")?;
    robot.click(replace);
    robot.wait(3);
    let place = robot.spot("place sprite")?;
    robot.click(place);
    robot.wait(3);
    save(robot, "placed")?;
    let animated = robot.spot("choice Animated")?;
    robot.click(animated);
    robot.finish_sprite()?;
    for (name, size) in [
        ("laptop", (1280, 720)),
        ("small", (800, 600)),
        ("tiny", (480, 640)),
        ("large", (2560, 1300)),
    ] {
        robot.size = size;
        robot.wait(3);
        save(robot, name)?;
    }
    robot.size = SIZE;
    // The model disappears.
    let model = robot.workspace().project.path("models/hero.glb");
    std::fs::remove_file(model).map_err(|error| error.to_string())?;
    robot.workspace().stamps.remove("models/hero.glb");
    robot.workspace().refresh();
    let left = robot.spot("quarter -90")?;
    robot.click(left);
    robot.wait(3);
    save(robot, "failed")?;
    robot.workspace().dialog = None;
    robot.workspace().close_sprite();
    let crates = robot.workspace().new_sprite("models/crate.glb", None)?;
    robot.wait(3);
    robot.show_folder(AssetKind::Sprite, folder)?;
    save(robot, "assets")?;
    let tile = robot.spot(&format!("asset {crates}"))?;
    robot.right_click(tile);
    robot.wait(20);
    save(robot, "menu")
}

/// The window for worlds without and with Via, and the starter world in the
/// scene view, from above and from a place in it.
pub(super) fn worlds_tour(robot: &mut Robot, folder: &Path) -> Result<(), String> {
    let project = folder.join(format!("project-{}-worlds", std::process::id()));
    robot
        .editor
        .create(&project, &Recipe::new("Worlds", Kind::ThreeD, Game::Empty));
    robot.wait(3);
    robot.workspace().dialog = Some(Dialog::Worlds);
    robot.workspace().worlds.pretend(false);
    robot.wait(3);
    robot.save_picture(&folder.join("1-offer.png"))?;
    robot.workspace().worlds.look_again();
    robot.workspace().write_world("meadow", None)?;
    robot.wait(3);
    robot.save_picture(&folder.join("2-list.png"))?;
    let build = robot.spot("build meadow")?;
    robot.click(build);
    robot
        .workspace()
        .wait_for_worlds(std::time::Duration::from_secs(60));
    robot.wait(3);
    robot.save_picture(&folder.join("3-built.png"))?;
    robot.workspace().dialog = None;
    // What the empty preset brings would stand in the middle of the world.
    for name in ["Ground", "Scenery", "Box", "Box", "Ball"] {
        if let Some(id) = find_by_name(&robot.workspace().document, name) {
            robot.workspace().select(id, false);
            robot.workspace().run(Action::Delete);
        }
    }
    robot.workspace().selection.clear();
    robot.workspace().grid = false;
    for (name, target, distance, yaw, pitch) in [
        ("4-above", Vec3::new(0.0, 0.0, 5.0), 95.0, 25.0, -38.0),
        ("5-lane", Vec3::new(-22.0, 1.0, 8.0), 26.0, -60.0, -14.0),
        ("6-stream", Vec3::new(12.0, -1.0, 6.0), 18.0, 30.0, -24.0),
    ] {
        let camera = &mut robot.workspace().camera;
        camera.turn_to(f32::to_radians(yaw), f32::to_radians(pitch));
        camera.look_at(target, distance / 3.0);
        robot.wait(30);
        robot.save_picture(&folder.join(format!("{name}.png")))?;
    }
    // The picture on the website, in the size of the others there.
    robot.size = (1440, 860);
    robot.scale = 1.5;
    let environment = &mut robot.workspace().document.environment;
    std::sync::Arc::make_mut(environment).fog_density = 0.0006;
    let camera = &mut robot.workspace().camera;
    camera.turn_to(f32::to_radians(-40.0), f32::to_radians(-24.0));
    camera.look_at(Vec3::new(-8.0, 0.0, 7.0), 15.0);
    robot.wait(120);
    robot.save_picture(&folder.join("worlds.png"))
}

/// Rock that melts, in the scene, in the inspector and in the menu.
pub(super) fn melting_tour(robot: &mut Robot, folder: &Path) -> Result<(), String> {
    let project = folder.join(format!("project-{}-melting", std::process::id()));
    let recipe = Recipe::new("Melting", Kind::ThreeD, Game::Empty);
    robot.editor.create(&project, &recipe);
    robot.wait(3);
    robot.size = (1600, 1000);
    robot.workspace().run(Action::Create("Meltable rock", None));
    robot.wait(60);
    robot.save_picture(&folder.join("1-rock.png"))?;
    let menu = robot.spot("menu Create")?;
    robot.click(menu);
    robot.wait(8);
    robot.save_picture(&folder.join("2-menu.png"))
}

/// Every plant of the menu, its settings, and the same place as a cartoon.
pub(super) fn plants_tour(robot: &mut Robot, folder: &Path) -> Result<(), String> {
    let project = folder.join(format!("project-{}-plants", std::process::id()));
    let recipe = Recipe::new("Plants", Kind::ThreeD, Game::Empty);
    robot.editor.create(&project, &recipe);
    robot.wait(3);
    robot.size = (1600, 1000);
    let mut x = -8.0;
    for kind in crate::objects::TEMPLATES {
        if kind.group == crate::objects::PLANTS {
            robot.workspace().run(Action::Create(kind.name, None));
            robot.wait(2);
            let id = robot.workspace().selection[0];
            let place = real_engine::prelude::Transform::from_xyz(x, 0.0, -4.0);
            robot
                .workspace()
                .document
                .edit(id, |node| node.set_transform(&place));
            x += 3.4;
        }
    }
    let camera = &mut robot.workspace().camera;
    camera.turn_to(0.35, -0.22);
    camera.look_at(Vec3::new(0.5, 1.2, -3.0), 4.6);
    robot.wait(30);
    robot.save_picture(&folder.join("1-plants.png"))?;
    let menu = robot.spot("menu Create")?;
    robot.click(menu);
    robot.wait(8);
    robot.save_picture(&folder.join("2-menu.png"))?;
    robot.click(menu);
    for (number, name) in [(3, "toon"), (4, "toon dots")] {
        let object = find_by_name(&robot.workspace().document, "Ball").ok_or("no ball")?;
        let material = robot.workspace().new_material(Some(name));
        let workspace = robot.workspace();
        workspace.drop_asset(AssetKind::Material, &material, Vec3::ZERO, Some(object));
        workspace.select(object, false);
        workspace.camera.look_at(Vec3::new(1.0, 0.6, 0.0), 2.4);
        workspace.material = Some(material);
        workspace.content.folder = Some(AssetKind::Material);
        robot.wait(60);
        robot.save_picture(&folder.join(format!("{number}-{name}.png")))?;
    }
    robot.workspace().start();
    robot.wait(30);
    robot.save_picture(&folder.join("5-playing.png"))?;
    robot.workspace().stop();
    Ok(())
}

/// A model with one part, as the text of a `.gltf` file: a flat square.
pub const SQUARE: &str = r#"{
    "asset": {"version": "2.0"}, "scenes": [{"nodes": [0]}],
    "nodes": [{"name": "Slab", "mesh": 0, "translation": [0, 1, 0]}],
    "meshes": [{"primitives": [{"attributes": {"POSITION": 0}, "mode": 5, "material": 0}]}],
    "materials": [{"name": "Stone"}],
    "accessors": [{"bufferView": 0, "componentType": 5126, "count": 4, "type": "VEC3",
        "min": [-1, 0, -1], "max": [1, 0, 1]}],
    "bufferViews": [{"buffer": 0, "byteLength": 48}],
    "buffers": [{"byteLength": 48, "uri": "data:application/octet-stream;base64,AACAvwAAAAAAAIC/AACAvwAAAAAAAIA/AACAPwAAAAAAAIC/AACAPwAAAAAAAIA/"}]
}"#;

/// Pictures of the quality picker of the game view, and of the menu that
/// replaces objects with another prefab or model. The project is made inside
/// `place`, and the pictures go into `folder`.
pub(super) fn replacer_tour(robot: &mut Robot, place: &Path, folder: &Path) -> Result<(), String> {
    let project = place.join(format!("project-{}-replace", std::process::id()));
    robot
        .editor
        .create(&project, &Recipe::new("Forest", Kind::ThreeD, Game::Empty));
    robot.wait(3);
    let models = [
        "tree",
        "tree_low",
        "rock",
        "rock_low",
        "barrel",
        "bench",
        "bush",
        "fence",
        "lamp post",
        "a market stall with a very long name that does not fit",
    ];
    for model in models {
        let name = format!("models/{model}.gltf");
        robot.workspace().project.write(&name, SQUARE)?;
    }
    robot.workspace().refresh();
    let model = real_runtime::AssetKind::Model;
    for x in [-3.0, 0.0, 3.0] {
        let at = real_engine::prelude::Vec3::new(x, 0.0, 2.0);
        robot
            .workspace()
            .drop_asset(model, "models/tree.gltf", at, None);
    }
    robot
        .workspace()
        .drop_asset(model, "models/rock_low.gltf", Default::default(), None);
    robot.wait(3);

    // The game view, as a weak computer shows it.
    robot.workspace().show = Some(Tab::Game);
    robot.wait(3);
    robot.save_picture(&folder.join("1-quality-high.png"))?;
    let low = robot.spot("quality Low")?;
    robot.click(low);
    let auto = robot.spot("quality Auto")?;
    robot.click(auto);
    // Long enough for the hover text.
    robot.wait(60);
    robot.save_picture(&folder.join("2-quality-low-auto.png"))?;
    let details = robot.spot("quality details")?;
    robot.click(details);
    robot.wait(3);
    let shadows = robot.spot("shadows High")?;
    robot.click(shadows);
    robot.wait(60);
    robot.save_picture(&folder.join("2b-quality-details.png"))?;
    let mut smaller = robot.workspace().quality_shown();
    smaller.auto_resolution = 0.8;
    robot.workspace().set_quality(smaller);
    let now = robot.spot("models Low")?;
    robot.point(now);
    robot.wait(20);
    robot.save_picture(&folder.join("2c-quality-smaller.png"))?;
    robot.click(details);
    robot.wait(3);
    let medium = robot.spot("quality Medium")?;
    robot.point(medium);
    robot.wait(60);
    robot.save_picture(&folder.join("3-quality-hover.png"))?;
    robot.workspace().start();
    robot.wait(30);
    robot.save_picture(&folder.join("4-quality-playing.png"))?;
    robot.workspace().stop();
    robot.wait(2);

    // The menu of an object made from a model.
    let row = robot.spot("row tree")?;
    robot.right_click(row);
    robot.save_picture(&folder.join("5-object-menu.png"))?;
    let with = robot.spot("Replace with")?;
    robot.point(with);
    robot.wait(20);
    robot.save_picture(&folder.join("6-replace-with.png"))?;
    robot.workspace().replace_search.1 = "ro".into();
    robot.wait(3);
    robot.save_picture(&folder.join("7-replace-search.png"))?;
    robot.workspace().replace_search.1 = "zebra".into();
    robot.wait(3);
    robot.save_picture(&folder.join("8-replace-search-finds-nothing.png"))?;
    robot.workspace().replace_search.1.clear();
    let all = robot.spot("Replace all like this")?;
    robot.point(all);
    robot.wait(20);
    robot.save_picture(&folder.join("9-replace-all.png"))?;
    // The low-poly version, at the top of the open list.
    let first = all + vec2(200.0, 22.0);
    robot.point(first);
    robot.wait(5);
    robot.save_picture(&folder.join("10-replace-all-hover.png"))?;
    robot.click(first);
    robot.wait(5);
    robot.save_picture(&folder.join("11-replaced-all.png"))?;

    // The other way round, and a project with nothing else to choose.
    let row = robot.spot("row rock_low")?;
    robot.right_click(row);
    let with = robot.spot("Replace with")?;
    robot.point(with);
    robot.wait(20);
    robot.save_picture(&folder.join("12-low-poly-object-menu.png"))?;
    robot.point(Pos2::ZERO);
    robot.click(Pos2::new(800.0, 20.0));
    Ok(())
}
