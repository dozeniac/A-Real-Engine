//! The texture generator: the window in all views, looks and sizes, and textures on objects of
//! a scene.

use std::path::Path;

use serde_json::json;

use super::{Robot, SIZE};
use crate::assistant::{call, State};
use crate::panels::find_by_name;
use crate::templates::{Game, Kind, Recipe};

type Done = Result<(), String>;

fn tool(robot: &mut Robot, name: &str, arguments: serde_json::Value) -> Done {
    let state = &mut State::default();
    let answer = call(&mut robot.editor, state, name, &arguments);
    answer.map_err(|error| format!("{name}: {error}"))?;
    robot.wait(1);
    Ok(())
}

fn finish(robot: &mut Robot) -> Done {
    robot.wait(2);
    robot.until(|workspace| !workspace.textures.is_busy())?;
    robot.wait(2);
    Ok(())
}

fn click(robot: &mut Robot, spot: &str) -> Done {
    let at = robot.spot(spot)?;
    robot.click(at);
    finish(robot)
}

pub fn tour(robot: &mut Robot, folder: &Path) -> Done {
    let mut number = 0;
    let mut save = |robot: &mut Robot, name: &str| {
        number += 1;
        robot.save_picture(&folder.join(format!("{number:02}-{name}.png")))
    };
    let project = folder.join(format!("project-{}-textures", std::process::id()));
    let recipe = Recipe::new("Textures", Kind::ThreeD, Game::Empty);
    robot.editor.create(&project, &recipe);
    robot.wait(3);
    let all = robot.workspace().document.ids().to_vec();
    robot.workspace().document.remove(&all);
    let objects = json!({ "objects": [
        { "kind": "Sun", "name": "Sun", "rotation": [-42, 38, 0] },
        { "kind": "Plane", "name": "Floor", "scale": [14, 1, 14] },
        { "kind": "Cube", "name": "Wall", "position": [0, 1.5, -3], "scale": [9, 3, 0.4] },
        { "kind": "Cube", "name": "Box", "position": [-2.2, 0.5, 0], "rotation": [0, 25, 0] },
        { "kind": "Sphere", "name": "Lava ball", "position": [0, 0.7, 0.4], "scale": [1.4, 1.4, 1.4] },
        { "kind": "Cube", "name": "Ice", "position": [2.3, 0.6, 0], "rotation": [0, -20, 0], "scale": [1.2, 1.2, 1.2] },
    ]});
    tool(robot, "objects_create", objects)?;
    robot.workspace().save();
    robot.workspace().selection.clear();
    robot.wait(10);

    robot.workspace().open_texture(None);
    finish(robot)?;
    save(robot, "new")?;
    click(robot, "kind Stone blocks")?;
    click(robot, "look Realistic")?;
    let list = robot.spot("texture cover")?;
    robot.click(list);
    robot.wait(10);
    save(robot, "covers")?;
    click(robot, "cover Moss")?;
    save(robot, "stone-moss")?;
    let stage = robot.workspace().spot("texture stage").ok_or("no stage")?;
    robot.drag(stage.center(), stage.center() + egui::vec2(150.0, 60.0));
    finish(robot)?;
    save(robot, "light-turned")?;
    for view in ["Tiled", "Maps"] {
        click(robot, &format!("texture view {view}"))?;
        save(robot, &format!("view-{}", view.to_lowercase()))?;
    }
    click(robot, "texture view Ball")?;
    for look in ["Stylized", "Low poly", "Pixel art"] {
        click(robot, &format!("look {look}"))?;
        save(
            robot,
            &format!("look-{}", look.to_lowercase().replace(' ', "-")),
        )?;
    }
    click(robot, "variation 4")?;
    click(robot, "undo texture")?;
    save(robot, "undone")?;
    // Closing asks first.
    click(robot, "close texture")?;
    save(robot, "asks")?;
    click(robot, "save and close")?;
    robot.wait(20);
    save(robot, "saved-and-closed")?;

    // Onto objects, with the button.
    for (object, kind, look) in [
        ("Floor", "Cobblestones", "Realistic"),
        ("Wall", "Bricks", "Realistic"),
        ("Box", "Planks", "Stylized"),
        ("Lava ball", "Lava", "Stylized"),
        ("Ice", "Ice", "Realistic"),
    ] {
        let id = find_by_name(&robot.workspace().document, object).ok_or("no object")?;
        robot.workspace().select(id, false);
        robot.workspace().open_texture(None);
        finish(robot)?;
        click(robot, &format!("look {look}"))?;
        // Down to the last kinds, or up to the first.
        let first = robot.spot("kind Bricks")?;
        for _ in 0..8 {
            robot.scroll(first, if kind == "Cobblestones" { 5.0 } else { -5.0 });
        }
        robot.wait(20);
        if kind == "Bricks" || kind == "Planks" {
            robot.scroll(first, 3.0);
            robot.wait(20);
        }
        click(robot, &format!("kind {kind}"))?;
        click(robot, "put texture")?;
        if object == "Wall" {
            save(robot, "on-the-wall")?;
        }
        click(robot, "close texture")?;
        if robot.workspace().dialog.is_some() {
            return Err(format!("{kind} is not saved"));
        }
    }
    robot.workspace().selection.clear();
    let camera = &mut robot.workspace().camera;
    camera.turn_to(0.0, -0.30);
    camera.look_at(real_engine::prelude::Vec3::new(0.0, 1.0, 0.0), 2.6);
    robot.wait(30);
    save(robot, "scene")?;
    robot.show_folder(real_runtime::AssetKind::Texture, folder)?;
    save(robot, "content")?;
    let material = "materials/Bricks.material.ron";
    robot.workspace().material = Some(material.into());
    robot.wait(10);
    save(robot, "material")?;
    click(robot, "material texture")?;
    for size in [(1280, 800), (900, 640), (430, 860), (2560, 1300)] {
        robot.size = size;
        finish(robot)?;
        save(robot, &format!("window-{}", size.0))?;
    }
    robot.size = (430, 860);
    robot.wait(4);
    let stage = robot.spot("texture stage")?;
    for _ in 0..12 {
        robot.scroll(stage, 5.0);
    }
    robot.wait(4);
    save(robot, "window-430-below")?;
    robot.size = SIZE;
    robot.workspace().close_texture();
    robot.workspace().dialog = None;
    robot.wait(3);
    Ok(())
}
