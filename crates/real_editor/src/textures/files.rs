//! What a texture is in a project: its recipe, the images that are drawn from it and a
//! material that uses them.

use std::sync::Arc;

use real_engine::prelude::*;
use real_runtime::{AssetKind, MaterialFile, MATERIAL_END, TEXTURE_END};
use real_sprites::fingerprint;
use real_textures::{Look, TextureRecipe};
use serde::{Deserialize, Serialize};

use super::worker::{Finished, Part};
use crate::document::Id;
use crate::workspace::{file_label, safe_name, Workspace};

const FOLDER: &str = "textures";
/// Heights are never deeper than this in a material, in meters: what lies deeper is seen torn
/// from the side.
const DEEPEST: f32 = 0.10;
/// How bright a glow of 1 is in a material.
const GLOW: f32 = 4.0;
const ALL_PARTS: [Part; 5] = [
    Part::Color,
    Part::Normal,
    Part::Surface,
    Part::Height,
    Part::Glow,
];

/// The file `textures/<name>.texture.ron`.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct TextureFile {
    pub recipe: TextureRecipe,
    /// The images that were drawn from it, with a number for what was in them.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub made: Vec<(String, u64)>,
}

impl TextureFile {
    pub fn from_ron(text: &str) -> Result<Self, String> {
        ron::from_str(text).map_err(|error| error.to_string())
    }

    pub fn to_ron(&self) -> Result<String, String> {
        let pretty = ron::ser::PrettyConfig::default();
        ron::ser::to_string_pretty(self, pretty).map_err(|error| error.to_string())
    }
}

/// Why images were not written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refused {
    /// These files are not from the recipe, or somebody painted on them.
    InTheWay(Vec<String>),
    Problem(String),
}

impl From<String> for Refused {
    fn from(problem: String) -> Self {
        Self::Problem(problem)
    }
}

/// The name that all files of a texture share.
pub fn name_of(file: &str) -> String {
    let name = file.strip_suffix(TEXTURE_END).unwrap_or(file);
    let name = name.strip_prefix(FOLDER).unwrap_or(name);
    name.trim_start_matches('/').into()
}

pub fn material_of(file: &str) -> String {
    format!("materials/{}{MATERIAL_END}", name_of(file))
}

impl Workspace {
    pub fn read_texture(&self, file: &str) -> Result<TextureFile, String> {
        let text = std::fs::read_to_string(self.project.path(file));
        TextureFile::from_ron(&text.map_err(|error| error.to_string())?)
    }

    /// The recipe behind a material or an image, if there is one.
    pub fn texture_behind(&self, name: &str) -> Option<String> {
        let mut recipes = self
            .assets
            .iter()
            .filter(|(kind, _)| *kind == AssetKind::Texture)
            .map(|(_, file)| file);
        recipes
            .find(|file| {
                let own = name_of(file);
                material_of(file) == name
                    || [Look::Stylized, Look::PixelArt].iter().any(|look| {
                        let mut parts = ALL_PARTS.iter();
                        parts.any(|part| part.file(&own, *look) == name)
                    })
            })
            .cloned()
    }

    /// A name that no texture, material or image has yet.
    pub fn free_texture(&self, wanted: &str) -> String {
        let base = safe_name(wanted, "texture");
        let is_free = |name: &String| {
            let mut files = vec![
                format!("{FOLDER}/{name}{TEXTURE_END}"),
                format!("materials/{name}{MATERIAL_END}"),
            ];
            for look in [Look::Stylized, Look::PixelArt] {
                files.extend(ALL_PARTS.map(|part| part.file(name, look)));
            }
            files.iter().all(|file| {
                !self.project.path(file).exists() && !self.document.materials.contains_key(file)
            })
        };
        (1..)
            .map(|number| match number {
                1 => base.clone(),
                _ => format!("{base} {number}"),
            })
            .find(is_free)
            .expect("numbers never run out")
    }

    /// Writes the images, the material and the recipe. With `force`, it also replaces images
    /// that are not from the recipe. Returns what it did in a few words.
    pub fn write_texture(
        &mut self,
        name: &str,
        finished: &Finished,
        force: bool,
    ) -> Result<String, Refused> {
        let project = self.project.clone();
        let file = format!("{FOLDER}/{name}{TEXTURE_END}");
        let before = match project.path(&file).exists() {
            true => {
                self.read_texture(&file)
                    .map_err(|problem| format!("{file} cannot be read: {problem}"))?
                    .made
            }
            false => Vec::new(),
        };
        let look = finished.recipe.look;
        let new: Vec<(Part, String, u64)> = finished
            .files
            .iter()
            .map(|(part, bytes)| (*part, part.file(name, look), fingerprint(&[bytes])))
            .collect();
        let there = |name: &str| {
            let bytes = std::fs::read(project.path(name)).ok()?;
            Some(fingerprint(&[&bytes]))
        };
        let ours = |name: &str, number: u64| before.iter().any(|(n, w)| n == name && *w == number);
        let in_the_way: Vec<String> = new
            .iter()
            .filter(|(_, name, number)| {
                there(name).is_some_and(|there| there != *number && !ours(name, there))
            })
            .map(|(_, name, _)| name.clone())
            .collect();
        if !in_the_way.is_empty() && !force {
            return Err(Refused::InTheWay(in_the_way));
        }
        for ((_, name, number), (_, bytes)) in new.iter().zip(&finished.files) {
            if there(name) != Some(*number) {
                project.write(name, bytes)?;
            }
        }
        // Another look leaves images behind that nothing uses any more.
        for (old, was) in &before {
            if new.iter().all(|(_, name, _)| name != old) && there(old) == Some(*was) {
                std::fs::remove_file(project.path(old)).ok();
            }
        }
        self.write_material(&material_of(&file), &new, finished)?;
        let written = TextureFile {
            recipe: finished.recipe.clone(),
            made: new.into_iter().map(|(_, name, n)| (name, n)).collect(),
        };
        project.write(&file, written.to_ron()?)?;
        self.refresh();
        let said = format!("Saved {name}: its images and the material {name}.");
        log::info!("{said}");
        Ok(said)
    }

    /// What somebody changed on the material stays: only what comes from the recipe is new.
    fn write_material(
        &mut self,
        name: &str,
        images: &[(Part, String, u64)],
        finished: &Finished,
    ) -> Result<(), String> {
        let image = |wanted: Part| {
            let mut images = images.iter();
            let found = images.find(|(part, ..)| *part == wanted);
            found.map(|(_, name, _)| name.clone())
        };
        let known = self.document.materials.get(name).cloned();
        let mut file = match &known {
            Some(known) => (**known).clone(),
            None => MaterialFile {
                // Everything else is in the images.
                color: Vec4::ONE,
                params: Vec4::ONE,
                ..MaterialFile::default()
            },
        };
        file.texture = image(Part::Color);
        file.normal_texture = image(Part::Normal);
        file.surface_texture = image(Part::Surface);
        file.height_texture = image(Part::Height);
        file.extra.y = match file.height_texture {
            Some(_) => (finished.depth * finished.recipe.meters).min(DEEPEST),
            None => 0.0,
        };
        file.emissive_texture = image(Part::Glow);
        file.emissive = match file.emissive_texture {
            Some(_) => Vec3::splat(GLOW * finished.recipe.glow),
            None => Vec3::ZERO,
        };
        if known.as_deref() == Some(&file) {
            return Ok(());
        }
        self.keep_material(name, file)
    }

    /// Writes a material and shows it. That is no step for undo, because its images are not either.
    fn keep_material(&mut self, name: &str, file: MaterialFile) -> Result<(), String> {
        let text = ron::ser::to_string_pretty(&file, Default::default());
        let text = text.map_err(|error| error.to_string())?;
        self.project.write(name, text)?;
        let file = Arc::new(file);
        self.everywhere(|document| {
            document.materials.insert(name.into(), file.clone());
        });
        Ok(())
    }

    /// Whether an object can have a material.
    pub fn takes_material(&self, id: Id) -> bool {
        self.document
            .get(id)
            .is_some_and(|node| node.components.contains_key("MeshRenderer"))
    }

    /// Gives a texture's material to an object. A material that nothing else uses repeats as
    /// often as the size of the object asks for.
    pub fn put_texture(&mut self, name: &str, meters: f32, id: Id) -> Result<String, String> {
        let material = format!("materials/{name}{MATERIAL_END}");
        if !self.takes_material(id) {
            return Err("Only objects with a mesh can have a material.".into());
        }
        let used = self.document.ids().iter().any(|&id| {
            self.document.get(id).is_some_and(|node| {
                let text = node.components.get("MeshRenderer");
                text.is_some_and(|text| text.get_ron().contains(&material))
            })
        });
        if let (false, Some(repeat)) = (used, self.repeat_on(id, meters)) {
            if let Some(file) = self.document.materials.get(&material) {
                let mut file = (**file).clone();
                file.repeat = repeat;
                self.keep_material(&material, file)?;
            }
        }
        self.set_name(id, "MeshRenderer", "material", &material);
        let object = self.document.get(id).map(|node| node.name.clone());
        let object = object.unwrap_or_default();
        Ok(format!("{} is on {object}.", file_label(&material)))
    }

    /// How often a texture fits on one of the simple shapes, whose images reach once around
    /// or across them. Others have a size of their own.
    fn repeat_on(&mut self, id: Id, meters: f32) -> Option<Vec2> {
        let entity = self.live.entity(id)?;
        let world = &self.live.app.world;
        let mesh = world.get::<MeshRenderer>(entity)?.mesh;
        let shape = world.resource::<Assets<Mesh>>().name(mesh)?.to_string();
        let place = world.get::<GlobalTransform>(entity)?.0;
        let bounds = self.picker.bounds(world, entity)?;
        let (scale, ..) = place.to_scale_rotation_translation();
        let size = (bounds.max - bounds.min) * scale.abs();
        let covered = match shape.as_str() {
            // Of a floor the top counts, of a wall its side.
            "cube" if size.y < size.x.min(size.z) * 0.5 => Vec2::new(size.x, size.z),
            "cube" => Vec2::new(size.x.max(size.z), size.y),
            "plane" => Vec2::new(size.x, size.z),
            "sphere" | "cylinder" | "capsule" => {
                Vec2::new(size.x * std::f32::consts::PI, size.y * 1.5)
            }
            _ => return None,
        };
        Some((covered / meters.max(0.05)).round().max(Vec2::ONE))
    }
}
