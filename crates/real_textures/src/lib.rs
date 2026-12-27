//! Textures drawn from numbers: grass, bricks, snow, lava, walls. A
//! [`TextureRecipe`] says what is drawn, and [`TextureRecipe::draw`] makes
//! images of its color, bumps, roughness, height and glow that repeat without a
//! seam. [`ball`] shows them on a ball without a graphics card.

mod ball;
mod canvas;
mod cover;
mod kinds;
mod laid;
mod looks;
mod noise;
mod recipe;
mod scatter;
#[cfg(test)]
mod tests;

pub use ball::{ball, Ball};
pub use recipe::{Cover, Look, Swatch, TextureGroup, TextureKind, TextureRecipe};

use canvas::Canvas;

/// The images of a texture, in rows from the top, four bytes for each pixel.
#[derive(Debug, Clone, PartialEq)]
pub struct Drawn {
    /// Width and height of all images.
    pub size: u32,
    pub color: Vec<u8>,
    /// Directions of bumps, with green pointing up.
    pub normal: Vec<u8>,
    /// Shading in red, roughness in green, metal in blue.
    pub surface: Vec<u8>,
    /// White is high.
    pub height: Vec<u8>,
    /// What shines by itself, if anything does.
    pub glow: Option<Vec<u8>>,
    /// How deep black lies below white in `height`, in widths of the image.
    pub depth: f32,
}

impl TextureRecipe {
    /// Draws the images. Takes a moment, so not while somebody waits for the
    /// next picture of the screen.
    pub fn draw(&self) -> Drawn {
        let recipe = self.tidy();
        let mut canvas = kinds::draw(&recipe);
        cover::lay(&recipe, &mut canvas);
        looks::finish(&recipe, canvas)
    }
}

fn byte(value: f32) -> u8 {
    (value.clamp(0.0, 1.0) * 255.0 + 0.5) as u8
}

impl Drawn {
    fn of(canvas: &Canvas, shade: &[f32]) -> Self {
        let low = canvas
            .spots
            .iter()
            .map(|s| s.height)
            .fold(f32::MAX, f32::min);
        let high = canvas
            .spots
            .iter()
            .map(|s| s.height)
            .fold(f32::MIN, f32::max);
        let depth = (high - low).max(1e-5);
        let glows = canvas
            .spots
            .iter()
            .any(|spot| spot.glow.max_element() > 0.004);
        let four = |of: &dyn Fn(usize) -> [f32; 3]| -> Vec<u8> {
            let each = (0..canvas.spots.len()).flat_map(|at| {
                let [r, g, b] = of(at);
                [byte(r), byte(g), byte(b), 255]
            });
            each.collect()
        };
        let normals = canvas.normals();
        let spots = &canvas.spots;
        Self {
            size: canvas.size as u32,
            color: four(&|at| spots[at].color.to_array()),
            normal: four(&|at| (normals[at] * 0.5 + 0.5).to_array()),
            surface: four(&|at| [shade[at], spots[at].rough, spots[at].metal]),
            height: four(&|at| [(spots[at].height - low) / depth; 3]),
            glow: glows.then(|| four(&|at| spots[at].glow.to_array())),
            depth,
        }
    }
}
