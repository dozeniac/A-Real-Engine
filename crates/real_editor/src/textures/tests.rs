use std::path::PathBuf;

use real_textures::{Look, TextureKind, TextureRecipe};

use super::*;
use crate::pictures::Robot;
use crate::templates::{Game, Kind, Recipe};
use crate::workspace::Action;

/// An empty project that is gone after the test.
struct Place(PathBuf);

impl Drop for Place {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.0).ok();
    }
}

fn small(kind: TextureKind, look: Look) -> TextureRecipe {
    TextureRecipe {
        size: 32,
        ..TextureRecipe::new(kind, look)
    }
}

fn finished(recipe: &TextureRecipe) -> Finished {
    Finished::of(recipe, &recipe.draw()).expect("it can be packed")
}

#[test]
fn recipes_are_read_as_they_were_written() {
    let mut file = TextureFile {
        recipe: small(TextureKind::Lava, Look::LowPoly),
        made: vec![("images/a.png".into(), 7)],
    };
    file.recipe.colors = Some(file.recipe.palette());
    let text = file.to_ron().unwrap();
    assert_eq!(TextureFile::from_ron(&text).unwrap(), file);
}

#[test]
fn images_and_a_material_are_written_and_follow_changes() {
    let name = format!("real_editor_{}_textures", std::process::id());
    let place = Place(std::env::temp_dir().join(name));
    let mut robot = Robot::new(|_| {}, None);
    let recipe = Recipe::new("Test", Kind::ThreeD, Game::Empty);
    robot.editor.create(&place.0, &recipe);
    robot.wait(3);
    robot.workspace().run(Action::Create("Plane", None));
    let floor = robot.workspace().selection[0];
    robot.workspace().save();
    robot.wait(2);
    let workspace = robot.workspace();
    let bricks = small(TextureKind::Bricks, Look::Realistic);
    workspace
        .write_texture("Wall", &finished(&bricks), false)
        .unwrap();
    let exists = |workspace: &Workspace, name: &str| workspace.project.path(name).exists();
    for part in ["", "_normal", "_surface", "_height"] {
        assert!(exists(workspace, &format!("images/Wall{part}.png")));
    }
    let material = "materials/Wall.material.ron";
    let made = workspace.document.materials[material].clone();
    assert_eq!(
        made.height_texture.as_deref(),
        Some("images/Wall_height.png")
    );
    assert!(made.extra.y > 0.0);
    assert!(!workspace.is_changed(), "it is saved already");
    assert_eq!(
        workspace.texture_behind(material).as_deref(),
        Some("textures/Wall.texture.ron")
    );
    assert_eq!(workspace.free_texture("Wall"), "Wall 2");

    // On an object, it repeats as often as its size asks for.
    workspace.put_texture("Wall", 0.25, floor).unwrap();
    assert_eq!(workspace.material_of(floor).as_deref(), Some(material));
    let repeat = workspace.document.materials[material].repeat;
    assert!(repeat.x >= 4.0, "{repeat}");

    // Lava as pixel art has other images: the old ones are gone.
    let lava = small(TextureKind::Lava, Look::PixelArt);
    workspace
        .write_texture("Wall", &finished(&lava), false)
        .unwrap();
    assert!(!exists(workspace, "images/Wall.png"));
    assert!(exists(workspace, "images/Wall_pixel.png"));
    let made = workspace.document.materials[material].clone();
    assert_eq!(made.height_texture, None);
    assert_eq!(
        made.emissive_texture.as_deref(),
        Some("images/Wall_glow_pixel.png")
    );

    // What somebody painted is only replaced when they want that.
    let painted = b"painted";
    workspace
        .project
        .write("images/Wall_pixel.png", painted)
        .unwrap();
    let other = small(TextureKind::Snow, Look::PixelArt);
    let refused = workspace.write_texture("Wall", &finished(&other), false);
    let in_the_way = Refused::InTheWay(vec!["images/Wall_pixel.png".into()]);
    assert_eq!(refused, Err(in_the_way));
    workspace
        .write_texture("Wall", &finished(&other), true)
        .unwrap();
}
