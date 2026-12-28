//! A whole scene that becomes fake 3D: the window in all states and sizes, the scene
//! before and after from several sides, and while it is played.

use std::path::Path;

use real_engine::prelude::*;
use serde_json::json;

use super::fake_3d::tool;
use super::{Robot, SIZE};
use crate::kinds::figure_file;
use crate::templates::{Game, Kind, Recipe};

type Done = Result<(), String>;

/// A village with things of all kinds: alike and different ones, some that move, some that
/// lean, some far away, and ground, walls, glass and water, which cannot be sprites.
pub(super) fn village(robot: &mut Robot, folder: &Path) -> Done {
    let project = folder.join(format!("project-{}-village", std::process::id()));
    let recipe = Recipe::new("Village", Kind::ThreeD, Game::Empty);
    robot.editor.create(&project, &recipe);
    robot.wait(3);
    let figure = "models/figure.glb";
    robot.workspace().project.write(figure, figure_file())?;
    robot.workspace().refresh();
    let all = robot.workspace().document.ids().to_vec();
    robot.workspace().document.remove(&all);
    for (name, color) in [
        ("Meadow", "(0.2, 0.3, 0.1, 1.0)"),
        ("Stone", "(0.5, 0.36, 0.26, 1.0)"),
    ] {
        tool(
            robot,
            "material_set",
            json!({ "material": format!("materials/{name}.material.ron"),
                "change": format!("(color: {color})") }),
        )?;
    }
    let mut objects = vec![
        json!({ "kind": "Sun", "name": "Sun", "position": [0, 40, 0], "rotation": [-42, 35, 0] }),
        json!({ "name": "Camera", "position": [0, 5, 15], "rotation": [-14, 0, 0], "components": { "Camera": "()" } }),
        json!({ "kind": "Plane", "name": "Meadow", "scale": [160, 1, 160], "components": { "MeshRenderer": "(mesh: \"plane\", material: \"materials/Meadow.material.ron\")" } }),
        json!({ "kind": "Cube", "name": "Wall", "position": [-7, 1, -7], "scale": [9, 2, 0.3] }),
        json!({ "name": "Van", "position": [-3.5, 0, 1], "rotation": [0, 25, 0], "components": {
            "Car": "(kind: Van, color: (0.85, 0.52, 0.03))" } }),
        json!({ "name": "Runner", "prefab": figure, "position": [0.5, 0, 3], "rotation": [0, 60, 0], "components": {
            "AnimationPlayer": "(clip: \"Run\", model: \"models/figure.glb\")" } }),
        json!({ "kind": "Cube", "name": "Tower", "position": [30, 10, -95], "scale": [14, 20, 14], "components": { "MeshRenderer": "(mesh: \"cube\", material: \"materials/Stone.material.ron\")" } }),
        json!({ "kind": "Crate", "name": "Leaning crate", "position": [3.4, 0.35, 3], "rotation": [0, 20, 35] }),
        json!({ "kind": "Cylinder", "name": "Post", "position": [6, 1, 2], "scale": [0.3, 2, 0.3] }),
    ];
    for (index, (x, z)) in [(-9, -3), (7, -6), (11, -2), (-13, -12), (3, -11), (15, -14)]
        .into_iter()
        .enumerate()
    {
        objects.push(
            json!({ "kind": "Tree", "name": format!("Tree {}", index + 1),
            "position": [x, 0, z], "rotation": [0, index * 50, 0] }),
        );
    }
    for (index, (x, z)) in [(2, 0), (3, 0), (4, -2)].into_iter().enumerate() {
        objects.push(
            json!({ "kind": "Crate", "name": format!("Crate {}", index + 1),
            "position": [x, 0, z], "rotation": [0, index * 20, 0] }),
        );
    }
    tool(robot, "objects_create", json!({ "objects": objects }))?;
    robot.workspace().save();
    Ok(())
}

fn finish(robot: &mut Robot) -> Done {
    for _ in 0..1500 {
        robot.wait(1);
        if robot
            .workspace()
            .fake_scene()
            .is_none_or(|whole| !whole.is_working())
        {
            robot.wait(3);
            return Ok(());
        }
        std::thread::sleep(std::time::Duration::from_millis(40));
    }
    Err("the pictures of the scene are not finished".into())
}

fn look(robot: &mut Robot, around: f32, above: f32, size: f32) {
    let camera = &mut robot.workspace().camera;
    camera.turn_to(around.to_radians(), -above.to_radians());
    camera.look_at(Vec3::new(0.0, 1.2, 0.0), size);
    robot.wait(30);
}

/// Only what is saved is drawn, and small pictures and costs need some drawn ones.
fn draw(robot: &mut Robot, folder: &Path, times: u32) -> Done {
    let spare = folder.join("spare.png");
    for _ in 0..times {
        robot.wait(14);
        robot.save_picture(&spare)?;
    }
    robot.wait(14);
    std::fs::remove_file(spare).map_err(|error| error.to_string())
}

pub fn tour(robot: &mut Robot, folder: &Path) -> Done {
    let mut number = 0;
    let mut save = |robot: &mut Robot, name: &str| {
        number += 1;
        robot.save_picture(&folder.join(format!("{number:02}-{name}.png")))
    };
    village(robot, folder)?;
    robot.workspace().selection.clear();
    robot.workspace().grid = false;
    let views = [(0.0, 14.0), (55.0, 25.0), (-120.0, 35.0)];
    for (around, above) in views {
        look(robot, around, above, 7.0);
        save(robot, &format!("before-{around}"))?;
    }
    look(robot, 0.0, 14.0, 7.0);
    robot.workspace().open_fake_scene();
    robot.wait(20);
    save(robot, "window")?;
    for size in [(430, 800), (900, 600), (2560, 1300)] {
        robot.size = size;
        robot.wait(6);
        save(robot, &format!("window-{}", size.0))?;
    }
    robot.size = SIZE;
    robot.wait(3);
    let make = robot.spot("make")?;
    robot.click(make);
    for _ in 0..40 {
        robot.wait(1);
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    save(robot, "working")?;
    finish(robot)?;
    draw(robot, folder, 24)?;
    save(robot, "done")?;
    let models = robot.spot("show 3D")?;
    robot.click(models);
    draw(robot, folder, 2)?;
    save(robot, "done-3d")?;
    let sprites = robot.spot("show Fake 3D")?;
    robot.click(sprites);
    robot.size = (430, 800);
    robot.wait(20);
    save(robot, "done-430")?;
    robot.size = SIZE;
    robot.workspace().dialog = None;
    robot.wait(3);
    for problem in &robot
        .workspace()
        .fake_scene()
        .ok_or("no plan")?
        .problems
        .clone()
    {
        println!("{problem}");
    }
    for (around, above) in views {
        look(robot, around, above, 7.0);
        save(robot, &format!("after-{around}"))?;
    }
    tool(robot, "game_start", json!({}))?;
    robot.wait(40);
    save(robot, "playing")?;
    robot.wait(12);
    save(robot, "playing-later")?;
    tool(robot, "game_stop", json!({}))?;
    // Everything at once, and back.
    robot.workspace().undo();
    look(robot, 0.0, 14.0, 7.0);
    save(robot, "undone")?;
    for name in ["Pixel art", "Old games"] {
        tool(robot, "scene_fake_3d", json!({ "look": name }))?;
        for around in [0.0, 30.0] {
            look(robot, around, 14.0, 7.0);
            save(
                robot,
                &format!("{}-{around}", name.to_lowercase().replace(' ', "-")),
            )?;
        }
    }
    Ok(())
}

/// Starter games as fake 3D, before and after, and while they are played.
pub fn games(robot: &mut Robot, folder: &Path, only: &str) -> Done {
    let all = [
        ("adventure", Game::Adventure),
        ("kart", Game::Kart),
        ("platformer", Game::Platformer),
    ];
    for (name, game) in all.into_iter().filter(|(name, _)| name.starts_with(only)) {
        let project = folder.join(format!("project-{}-{name}", std::process::id()));
        robot
            .editor
            .create(&project, &Recipe::new(name, Kind::ThreeD, game));
        robot.wait(10);
        robot.workspace().selection.clear();
        for step in ["before", "after"] {
            if step == "after" {
                let state = &mut crate::assistant::State::default();
                let answer = crate::assistant::call(
                    &mut robot.editor,
                    state,
                    "scene_fake_3d",
                    &json!({ "size": "Small" }),
                );
                if let crate::assistant::Outcome::Done(text) = answer? {
                    println!("{name}: {text}");
                }
            }
            robot.wait(20);
            robot.save_picture(&folder.join(format!("{name}-{step}.png")))?;
            tool(robot, "game_start", json!({}))?;
            robot.wait(60);
            robot.save_picture(&folder.join(format!("{name}-{step}-played.png")))?;
            let stats = *robot.workspace().shown().app.world.resource::<FrameStats>();
            println!(
                "{name} {step}: {} triangles, {} draw calls, {} MB of images, {:.2} ms",
                stats.triangles,
                stats.draws,
                stats.image_memory >> 20,
                stats.prepare_ms
            );
            tool(robot, "game_stop", json!({}))?;
        }
    }
    Ok(())
}

/// For the guide: the window, and an island with its models, as fake 3D and as pixel art.
pub(super) fn guide(robot: &mut Robot, folder: &Path) -> Done {
    robot.make(
        folder,
        &Recipe::new("Island", Kind::ThreeD, Game::Platformer),
    )?;
    robot.workspace().selection.clear();
    robot.workspace().grid = false;
    robot.wait(20);
    robot.workspace().open_fake_scene();
    draw(robot, folder, 16)?;
    robot.save_picture(&folder.join("window.png"))?;
    robot.workspace().dialog = None;
    robot.wait(30);
    robot.save_scene(folder, "models")?;
    for (look, size, name) in [
        ("Smooth", "Medium", "sprites"),
        ("Pixel art", "Medium", "pixels"),
    ] {
        tool(
            robot,
            "scene_fake_3d",
            json!({ "look": look, "size": size }),
        )?;
        robot.wait(30);
        robot.save_scene(folder, name)?;
    }
    Ok(())
}
