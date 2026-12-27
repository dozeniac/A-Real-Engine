//! Tools for the texture generator.

use std::fmt::Write;

use real_engine::prelude::Vec3;
use real_runtime::{AssetKind, TEXTURE_END};
use real_textures::{Cover, Look, TextureKind, TextureRecipe};
use serde_json::Value;

use super::ron_text::{merge, unknown};
use super::tools::{done, find, need, text, Answer, Context};
use super::Outcome;
use crate::textures::{material_of, name_of, picture, Finished, Refused, TextureFile};
use crate::workspace::Workspace;

fn known(workspace: &mut Workspace) -> Vec<String> {
    workspace.refresh();
    let all = workspace.assets.iter();
    let all = all.filter(|(kind, _)| *kind == AssetKind::Texture);
    all.map(|(_, name)| name.clone()).collect()
}

/// The file that is meant: the whole name, or only the texture's.
fn found(workspace: &mut Workspace, wanted: &str) -> Option<String> {
    let all = known(workspace).into_iter();
    let mut all = all.filter(|file| {
        let name = name_of(file);
        file == wanted || name.eq_ignore_ascii_case(wanted)
    });
    all.next()
}

fn plain(recipe: &TextureRecipe) -> Result<String, String> {
    ron::ser::to_string_pretty(recipe, Default::default()).map_err(|error| error.to_string())
}

/// `Cracked earth`, `cracked_earth` and `CrackedEarth` are the same.
fn same(a: &str, b: &str) -> bool {
    let bare = |text: &str| {
        let letters = text.chars().filter(|c| c.is_alphanumeric());
        letters.collect::<String>().to_lowercase()
    };
    bare(a) == bare(b)
}

fn one_of<T: Copy>(
    what: &str,
    wanted: &str,
    all: &[T],
    name: impl Fn(T) -> &'static str,
) -> Result<T, String> {
    let mut known = all.iter().copied();
    known.find(|one| same(name(*one), wanted)).ok_or_else(|| {
        let names: Vec<&str> = all.iter().map(|one| name(*one)).collect();
        format!(
            "There is no {what} `{wanted}`. Known: {}.",
            names.join(", ")
        )
    })
}

fn color(text: &str) -> Result<Vec3, String> {
    let digits = text.trim().trim_start_matches('#');
    let code = u32::from_str_radix(digits, 16).ok();
    let code = code.filter(|_| digits.len() == 6);
    let code = code.ok_or_else(|| format!("`{text}` is no color such as #a0522d."))?;
    let part = |shift: u32| ((code >> shift) & 255) as f32 / 255.0;
    Ok(Vec3::new(part(16), part(8), part(0)))
}

pub(super) fn get(context: &mut Context, arguments: &Value) -> Answer {
    let workspace = context.workspace()?;
    if let Some(wanted) = text(arguments, "texture") {
        let file = found(workspace, wanted).ok_or_else(|| {
            format!("There is no texture `{wanted}` from the generator. texture_set makes one.")
        })?;
        let known = workspace.read_texture(&file)?;
        let files: Vec<&str> = known.made.iter().map(|(name, _)| name.as_str()).collect();
        return done(format!(
            "{file}\n{}\nFiles: {}, {}",
            plain(&known.recipe)?,
            files.join(", "),
            material_of(&file)
        ));
    }
    let mut said = String::new();
    let files = self::known(workspace);
    match files.is_empty() {
        true => said += "The project has no textures from the generator yet.\n",
        false => {
            let _ = writeln!(said, "Textures: {}", files.join(", "));
        }
    }
    said += "Kinds, with what their three colors are for:\n";
    for kind in TextureKind::ALL {
        let colors = kind.swatches().map(|swatch| swatch.name.to_lowercase());
        let _ = writeln!(said, "  {}: {}", kind.name(), colors.join(", "));
    }
    let looks = Look::ALL.map(Look::name);
    let covers = Cover::ALL.map(Cover::name);
    let _ = write!(
        said,
        "Looks: {}\nCovers: {}",
        looks.join(", "),
        covers.join(", ")
    );
    done(said)
}

fn changed(mut recipe: TextureRecipe, arguments: &Value) -> Result<TextureRecipe, String> {
    if let Some(wanted) = text(arguments, "look") {
        recipe.set_look(one_of("look", wanted, &Look::ALL, Look::name)?);
    }
    if let Some(wanted) = text(arguments, "kind") {
        let kind = one_of("kind", wanted, &TextureKind::ALL, TextureKind::name)?;
        if kind != recipe.kind {
            recipe = TextureRecipe {
                size: recipe.size,
                ..TextureRecipe::new(kind, recipe.look)
            };
        }
    }
    if let Some(wanted) = text(arguments, "cover") {
        recipe.cover = one_of("cover", wanted, &Cover::ALL, Cover::name)?;
        recipe.cover_color = None;
    }
    if let Some(colors) = arguments.get("colors").and_then(Value::as_array) {
        let mut palette = recipe.palette();
        if colors.len() > palette.len() {
            return Err("A texture has three colors. texture_get says what they are for.".into());
        }
        for (place, wanted) in palette.iter_mut().zip(colors) {
            if let Some(wanted) = wanted.as_str() {
                *place = color(wanted)?;
            }
        }
        recipe.colors = Some(palette);
    }
    if let Some(change) = text(arguments, "change") {
        let new: TextureRecipe = ron::from_str(&merge(&plain(&recipe)?, change))
            .map_err(|problem| format!("The change could not be read: {problem}"))?;
        let mut all = new.clone();
        all.colors = Some(new.palette());
        all.cover_color = Some(Vec3::ONE);
        let missing = unknown(change, &plain(&all)?);
        if !missing.is_empty() {
            return Err(format!(
                "A texture has no field `{}`. It is written like this:\n{}",
                missing.join("`, `"),
                plain(&new)?
            ));
        }
        recipe = new;
    }
    Ok(recipe.tidy())
}

pub(super) fn set(context: &mut Context, arguments: &Value) -> Answer {
    let object = match arguments.get("object") {
        Some(object) => Some(find(context.editing()?, object)?),
        None => None,
    };
    let workspace = context.workspace()?;
    let wanted = need(arguments, "texture")?;
    if object.is_some_and(|id| !workspace.takes_material(id)) {
        return Err("Only objects with a mesh can have a material.".into());
    }
    let (name, before) = match found(workspace, wanted) {
        Some(file) => (name_of(&file), workspace.read_texture(&file)?),
        None => {
            if text(arguments, "kind").is_none() {
                let kinds = TextureKind::ALL.map(TextureKind::name).join(", ");
                return Err(format!(
                    "There is no texture `{wanted}` yet. Say its `kind`: {kinds}."
                ));
            }
            let name = wanted.strip_suffix(TEXTURE_END).unwrap_or(wanted);
            let name = name.strip_prefix("textures/").unwrap_or(name);
            (workspace.free_texture(name), TextureFile::default())
        }
    };
    let recipe = changed(before.recipe, arguments)?;
    let drawn = recipe.draw();
    let finished = Finished::of(&recipe, &drawn)?;
    let force = arguments.get("replace").and_then(Value::as_bool) == Some(true);
    let said =
        workspace
            .write_texture(&name, &finished, force)
            .map_err(|refused| match refused {
                Refused::Problem(problem) => problem,
                Refused::InTheWay(files) => format!(
                    "{} would be replaced, but somebody else made or changed that. Ask the user, \
                 then call it with `replace`, or use another name.",
                    files.join(", ")
                ),
            })?;
    let mut answer = format!(
        "{said}\nThe material: {}. In the picture it is on a ball, and repeated side by side.\n{}",
        material_of(&name),
        plain(&recipe)?
    );
    if let Some(id) = object {
        let put = workspace.put_texture(&name, recipe.meters, id)?;
        let _ = write!(answer, "\n{put}");
    }
    Ok(Outcome::Shown(picture(&recipe, &drawn)?, answer))
}
