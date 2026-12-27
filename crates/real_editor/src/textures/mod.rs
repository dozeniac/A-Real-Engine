//! The texture generator: a recipe in the project's folder `textures` says how a texture is
//! drawn. The window shows it on a ball while something is changed, and writes its images and
//! a material that uses them.

mod files;
#[cfg(test)]
mod tests;
mod window;
mod worker;

use std::collections::HashMap;

use egui::TextureHandle;
use image::{Rgba, RgbaImage};
use real_textures::{ball, Ball, Drawn, Look, TextureKind, TextureRecipe};

pub use files::{material_of, name_of, Refused, TextureFile};
pub use window::show;
pub use worker::Finished;

use crate::workspace::{Dialog, Workspace};
use window::Open;
use worker::Worker;

/// The texture generator and what it has drawn.
#[derive(Default)]
pub struct Textures {
    worker: Option<Worker>,
    open: Option<Open>,
    /// A ball of each kind in each look, once it was drawn.
    kinds: HashMap<(TextureKind, Look), TextureHandle>,
    /// The look whose balls were ordered.
    ordered: Option<Look>,
}

impl Textures {
    pub fn is_busy(&self) -> bool {
        self.worker.as_ref().is_some_and(Worker::is_busy)
            || self.open.as_ref().is_some_and(Open::is_saving)
    }
}

impl Workspace {
    /// Opens the generator with a recipe of the project, or with a new one.
    pub fn open_texture(&mut self, file: Option<&str>) {
        let open = match file {
            None => Open::new(None, TextureRecipe::default()),
            Some(file) => match self.read_texture(file) {
                Ok(known) => Open::new(Some(name_of(file)), known.recipe),
                Err(problem) => {
                    log::error!("{file}: {problem}");
                    self.say(format!("{file} cannot be read, see the console"));
                    return;
                }
            },
        };
        self.textures.open = Some(open);
        self.dialog = Some(Dialog::Texture);
    }

    /// Forgets the window. Balls of the kinds stay for the next time.
    pub fn close_texture(&mut self) {
        self.textures.open = None;
        self.textures.worker = None;
        self.textures.ordered = None;
    }

    /// Whether the window has to stay, because it asks about unsaved changes now.
    pub fn texture_asks(&mut self) -> bool {
        self.textures.open.as_mut().is_some_and(Open::asks)
    }
}

/// A picture for an assistant: the texture on a ball, and beside it repeated on a flat wall.
pub fn picture(recipe: &TextureRecipe, drawn: &Drawn) -> Result<Vec<u8>, String> {
    const HIGH: u32 = 480;
    let how = Ball {
        size: HIGH,
        relief: Ball::relief_of(recipe.look),
        ..Ball::default()
    };
    let ball = RgbaImage::from_raw(HIGH, HIGH, ball(drawn, &how)).ok_or("no picture")?;
    let mut whole = RgbaImage::from_pixel(HIGH * 2, HIGH, Rgba([38, 40, 46, 255]));
    image::imageops::overlay(&mut whole, &ball, 0, 0);
    // Twice, so that a seam would show.
    let step = drawn.size as f32 / (HIGH as f32 / 2.0);
    for y in 0..HIGH {
        for x in 0..HIGH {
            let at = |place: u32| (place as f32 * step) as u32 % drawn.size;
            let from = ((at(y) * drawn.size + at(x)) * 4) as usize;
            let pixel = [0, 1, 2].map(|channel| drawn.color[from + channel]);
            whole.put_pixel(HIGH + x, y, Rgba([pixel[0], pixel[1], pixel[2], 255]));
        }
    }
    let mut png = std::io::Cursor::new(Vec::new());
    whole
        .write_to(&mut png, image::ImageFormat::Png)
        .map_err(|error| error.to_string())?;
    Ok(png.into_inner())
}
