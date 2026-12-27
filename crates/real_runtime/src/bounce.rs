//! Bounced light in scene files, and finding it out for a project.

use std::path::Path;

use real_engine::prelude::*;
use real_engine::render::{Bake, BounceScene, BouncedLight, LightGrid, Progress};
use real_physics::{BodyKind, CharacterController, RigidBody};
use real_scene::{find, name_of, Hint, Registry};
use serde::{Deserialize, Serialize};

use crate::project::{Project, LIGHT_END};

#[derive(Serialize, Deserialize)]
#[serde(default)]
struct BouncedLightFile {
    size: Vec3,
    spacing: f32,
    strength: f32,
    /// The file with what was found out.
    light: Option<String>,
}

impl Default for BouncedLightFile {
    fn default() -> Self {
        let usual = BouncedLight::default();
        Self {
            size: usual.size,
            spacing: usual.spacing,
            strength: usual.strength,
            light: None,
        }
    }
}

pub(crate) fn plugin(app: &mut App) {
    app.world
        .resource_mut::<Registry>()
        .register_as::<BouncedLight, BouncedLightFile>(
            "BouncedLight",
            |world, light| {
                Ok(BouncedLightFile {
                    size: light.size,
                    spacing: light.spacing,
                    strength: light.strength,
                    light: light
                        .grid
                        .map(|grid| name_of(world, grid, "light"))
                        .transpose()?,
                })
            },
            |world, file| {
                // A file that is missing is found out again, and until then the
                // light comes from the sky.
                let known = |name: String| find::<LightGrid>(world, &name, "light").ok();
                Ok(BouncedLight {
                    size: file.size,
                    spacing: file.spacing,
                    strength: file.strength,
                    grid: file.light.and_then(known),
                })
            },
        )
        .hint("BouncedLight.spacing", Hint::Range(0.05, 2.0))
        .hint("BouncedLight.strength", Hint::Range(0.0, 2.0));
}

/// Whether something will be elsewhere while the game runs, so that no light may
/// bounce off it where it is now.
pub fn moves(world: &World, entity: Entity) -> bool {
    let mut current = Some(entity);
    while let Some(here) = current {
        let body = world.get::<RigidBody>(here);
        if body.is_some_and(|body| body.kind != BodyKind::Fixed)
            || world.get::<CharacterController>(here).is_some()
            || world.get::<Camera>(here).is_some()
        {
            return true;
        }
        current = world.get::<ChildOf>(here).map(ChildOf::parent);
    }
    false
}

/// The files that the bounced light of a scene goes into, one for each object with
/// [`BouncedLight`], in the order of the scene.
pub fn light_files(scene: &str, count: usize) -> Vec<String> {
    let name = Path::new(scene)
        .file_name()
        .map_or(scene.into(), |name| name.to_string_lossy());
    let name = name.split('.').next().unwrap_or("scene");
    let file = |at: usize| match at {
        0 => format!("light/{name}{LIGHT_END}"),
        _ => format!("light/{name} {}{LIGHT_END}", at + 1),
    };
    (0..count).map(file).collect()
}

/// Finds out all bounced light of a scene, writes it into the project, and gives the
/// names of the files. The scene file has to name them itself.
pub fn bake_scene(project: &Project, scene: &str, settings: Bake) -> Result<Vec<String>, String> {
    let mut app = App::new();
    crate::add_files(&mut app, project.files())?;
    real_scene::change(&mut app.world, scene).map_err(|error| error.to_string())?;
    // Trees and other things that are made from numbers need a moment.
    for _ in 0..SETTLE {
        app.tick(0.0);
    }
    let bounce = BounceScene::new(&mut app.world, moves);
    let mut lights = app.world.query::<(&BouncedLight, &GlobalTransform)>();
    let lights: Vec<_> = lights
        .iter(&app.world)
        .map(|(light, place)| (*light, place.translation()))
        .collect();
    if lights.is_empty() {
        return Err(format!("{scene} has no object with BouncedLight"));
    }
    let files = light_files(scene, lights.len());
    for ((light, place), file) in lights.iter().zip(&files) {
        let grid = bounce.bake(*place, light, settings, &Progress::default());
        let grid = grid.ok_or("it was stopped")?;
        project.write(file, grid.to_bytes())?;
    }
    Ok(files)
}

const SETTLE: usize = 4;
