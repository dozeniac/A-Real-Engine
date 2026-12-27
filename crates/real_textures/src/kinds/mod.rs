mod ground;
mod growing;
mod made;
mod stone;
mod wood;

use real_engine::glam::{Vec2, Vec3};

use crate::canvas::{Canvas, Spot};
use crate::laid::Part;
use crate::noise::{bent, chance, fbm, hash, mix, ridges, smooth, swing};
use crate::recipe::{Look, TextureKind, TextureRecipe};

/// Pixel art is drawn this many times larger first.
pub const PIXEL_STEPS: u32 = 8;

/// What all kinds need to know.
pub struct Plan {
    pub seed: u32,
    /// Width of the drawing in pixels.
    pub size: usize,
    pub across: u32,
    /// Width of one part.
    pub part: f32,
    pub colors: [Vec3; 3],
    pub variety: f32,
    pub gaps: f32,
    pub wear: f32,
    pub glow: f32,
    /// How much fine detail there is: 1 for realistic, less where it is drawn.
    pub fine: f32,
    /// Flat planes and plain colors.
    pub flat: bool,
    pub look: Look,
}

impl Plan {
    fn of(recipe: &TextureRecipe) -> Self {
        let steps = match recipe.look {
            Look::PixelArt => PIXEL_STEPS.min(1024 / recipe.size).max(1),
            _ => 1,
        };
        Self {
            seed: hash(recipe.seed as i32, recipe.kind as i32, 3),
            size: (recipe.size * steps) as usize,
            across: recipe.across,
            part: 1.0 / recipe.across as f32,
            colors: recipe.palette(),
            variety: recipe.variety,
            gaps: recipe.gaps,
            wear: recipe.wear,
            glow: recipe.glow,
            fine: match recipe.look {
                Look::Realistic => 1.0,
                Look::Stylized => 0.22,
                Look::LowPoly | Look::PixelArt => 0.0,
            },
            flat: recipe.look == Look::LowPoly,
            look: recipe.look,
        }
    }

    /// Bends straight things, unless they are cut with a knife.
    pub fn bend(&self, at: Vec2, times: f32, far: f32, turn: u32) -> Vec2 {
        match self.flat {
            true => at,
            false => bent(at, self.cells(times), self.part * far, self.seed ^ turn),
        }
    }

    pub fn is_real(&self) -> bool {
        self.look == Look::Realistic
    }

    /// The color of a part: between the first two, some lighter and some darker.
    pub fn tone(&self, id: u32) -> Vec3 {
        let other = chance(id, 11).powf(1.6) * self.variety * 1.5;
        let light = 1.0 + swing(id, 12) * 0.28 * self.variety;
        let warm = swing(id, 13) * 0.035 * self.variety;
        let color = self.colors[0].lerp(self.colors[1], other.min(1.0)) * light;
        (color + Vec3::new(warm, 0.0, -warm)).clamp(Vec3::ZERO, Vec3::ONE)
    }

    /// Cells of a pattern that is `times` finer than the parts.
    pub fn cells(&self, times: f32) -> u32 {
        ((self.across as f32 * times).round() as u32).clamp(1, 256)
    }
}

/// How parts look that are laid next to each other.
pub struct Laying {
    /// How high parts stand, in widths of a part, as `high` of the shorter side.
    pub high: f32,
    /// How much of the shorter side is round at the edge.
    pub bevel: f32,
    /// The widest gap, as a share of the shorter side.
    pub gap: f32,
    /// How rough the upper side is.
    pub coarse: f32,
    /// How far they lean.
    pub lean: f32,
    pub rough: f32,
    /// How strongly cracks and chips show.
    pub chips: f32,
}

/// A part and the gap around it.
pub fn lay(plan: &Plan, at: Vec2, part: &Part, how: &Laying) -> Spot {
    let short = part.half.min_element() * 2.0;
    let gap = how.gap * plan.gaps * short * 0.5;
    let seed = plan.seed;
    let shift = Vec2::new(chance(part.id, 21), chance(part.id, 22));
    // Edges are never quite straight, and break where they are old.
    let nibble = fbm(at + shift, plan.cells(5.0), 4, seed ^ 1);
    let mut edge = part.edge - gap;
    edge +=
        nibble * short * (0.02 + 0.05 * plan.wear) * how.chips * if plan.flat { 0.0 } else { 1.0 };
    let bite =
        smooth(0.30, 0.62, fbm(at + shift, plan.cells(2.2), 3, seed ^ 2)) * plan.wear * how.chips;
    edge -= bite * short * 0.24 * (1.0 - smooth(0.0, short * 0.4, part.edge));

    let bevel = (how.bevel * short).max(1e-4);
    let rise = (edge / bevel).clamp(0.0, 1.0);
    let rise = match plan.flat {
        true => rise,
        false => (1.0 - (1.0 - rise) * (1.0 - rise)).sqrt(),
    };
    let high = how.high * short;
    let mut height = rise * high * (1.0 + swing(part.id, 23) * 0.18);
    let lean = Vec2::new(swing(part.id, 24), swing(part.id, 25));
    height += part.inside.dot(lean) * high * how.lean * rise;

    let mut color = plan.tone(part.id);
    let mut rough = how.rough;
    if plan.flat {
        // A few planes, as if cut with a knife.
        let planes = (0..4).map(|index| {
            let way = Vec2::from_angle(chance(part.id, 30 + index) * std::f32::consts::TAU);
            let steep = 0.15 + chance(part.id, 40 + index) * 0.4;
            1.0 + chance(part.id, 50 + index) * 0.25 - part.inside.dot(way) * steep
        });
        let cut = planes.fold(1.0f32, f32::min);
        height *= 1.0 - (1.0 - cut).min(0.8) * how.coarse.min(1.0) * 0.9;
    } else {
        let grain = fbm(at + shift, plan.cells(3.0), 5, seed ^ 3);
        let fine = fbm(at + shift, plan.cells(16.0), 4, seed ^ 4);
        height += (grain * 0.55 + fine * 0.35 * plan.fine) * high * how.coarse * rise;
        let pits = smooth(0.30, 0.55, fbm(at + shift, plan.cells(12.0), 3, seed ^ 5));
        height -= pits * high * 0.35 * how.coarse * plan.fine * rise;
        // Clouds of light and dark, and the grain itself.
        let cloud = fbm(at + shift, plan.cells(1.5), 4, seed ^ 6);
        color *=
            1.0 + cloud * 0.30 + grain * 0.10 + fine * 0.30 * plan.fine - pits * 0.30 * plan.fine;
        rough += fine * 0.12;
        // One line across the part, that ends somewhere in it.
        let way = Vec2::from_angle(chance(part.id, 27) * std::f32::consts::TAU);
        let wobble = fbm(at + shift, plan.cells(1.6), 4, seed ^ 7) * 1.1;
        let far = part.inside.dot(way) + wobble - swing(part.id, 28) * 0.45;
        let ends = 1.0
            - smooth(
                0.1,
                0.7,
                part.inside.perp_dot(way) + swing(part.id, 29) * 0.5,
            );
        let thin = 0.020 + 0.03 * ends;
        let crack = (1.0 - smooth(thin * 0.4, thin, far.abs())) * ends;
        let is_old = chance(part.id, 26) < plan.wear * 0.75;
        let crack = if is_old {
            crack * how.chips.min(1.0)
        } else {
            0.0
        };
        height -= crack * high * 0.45 * rise;
        color *= 1.0 - crack * 0.45;
    }
    // Rubbed edges are lighter, and dirt gathers further down.
    let rim = smooth(0.25, 0.9, rise) * (1.0 - smooth(bevel, bevel * 2.2, edge));
    color *= 1.0 + rim * (0.10 + 0.14 * plan.wear);

    let bottom = fbm(at, plan.cells(9.0), 4, seed ^ 8);
    let filling = Spot {
        height: bottom * high * 0.10 * plan.fine.max(0.3),
        color: plan.colors[2] * (1.0 + bottom * 0.35 * plan.fine.max(0.35)),
        rough: 0.95,
        ..Spot::default()
    };
    let part = Spot {
        height,
        color,
        rough: rough.clamp(0.05, 1.0),
        ..Spot::default()
    };
    // Half a pixel of softness, so that edges are not stairs.
    let pixel = 1.2 / plan.size as f32;
    let mut spot = filling.toward(part, smooth(-pixel, pixel * 1.5, edge));
    spot.height = spot.height.max(filling.height);
    spot
}

/// Thin cracks: 1 in them, 0 elsewhere.
pub fn cracks(at: Vec2, cells: u32, thin: f32, seed: u32) -> f32 {
    smooth(1.0 - thin, 1.0, ridges(at, cells, 1, seed))
}

pub fn draw(recipe: &TextureRecipe) -> Canvas {
    let plan = Plan::of(recipe);
    let mut canvas = match recipe.kind {
        TextureKind::Grass => growing::grass(&plan),
        TextureKind::Clover => growing::clover(&plan),
        TextureKind::Leaves => growing::leaves(&plan),
        TextureKind::Dirt => ground::dirt(&plan),
        TextureKind::CrackedEarth => ground::cracked(&plan),
        TextureKind::Sand => ground::sand(&plan),
        TextureKind::Gravel => ground::gravel(&plan),
        TextureKind::Snow => ground::snow(&plan),
        TextureKind::Ice => ground::ice(&plan),
        TextureKind::Lava => ground::lava(&plan),
        TextureKind::Bricks => stone::bricks(&plan),
        TextureKind::StoneBlocks => stone::blocks(&plan),
        TextureKind::Plaster => stone::plaster(&plan),
        TextureKind::Concrete => stone::concrete(&plan),
        TextureKind::Rock => stone::rock(&plan),
        TextureKind::Cobblestones => stone::cobbles(&plan),
        TextureKind::Paving => stone::paving(&plan),
        TextureKind::Planks => wood::planks(&plan),
        TextureKind::Bark => wood::bark(&plan),
        TextureKind::Tiles => made::tiles(&plan),
        TextureKind::Asphalt => made::asphalt(&plan),
        TextureKind::Metal => made::metal(&plan),
        TextureKind::RoofTiles => made::roof(&plan),
        TextureKind::Fabric => made::fabric(&plan),
    };
    let polish = recipe.polish;
    canvas.each(|_, _, spot| {
        spot.height *= recipe.relief;
        spot.rough = match polish > 0.0 {
            true => mix(spot.rough, 0.06, polish * 0.85),
            false => mix(spot.rough, 1.0, -polish),
        };
        // Wet things are darker too.
        spot.color *= 1.0 - polish.max(0.0) * 0.12;
    });
    canvas
}
