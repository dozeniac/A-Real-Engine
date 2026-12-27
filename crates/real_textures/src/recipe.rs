use real_engine::glam::Vec3;
use serde::{Deserialize, Serialize};

/// What a texture shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum TextureKind {
    Grass,
    Clover,
    Leaves,
    Dirt,
    CrackedEarth,
    Sand,
    Gravel,
    Snow,
    Ice,
    Lava,
    #[default]
    Bricks,
    StoneBlocks,
    Plaster,
    Concrete,
    Rock,
    Planks,
    Bark,
    Cobblestones,
    Paving,
    Tiles,
    Asphalt,
    Metal,
    RoofTiles,
    Fabric,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TextureGroup {
    Ground,
    Walls,
    Floors,
}

impl TextureGroup {
    pub const ALL: [Self; 3] = [Self::Ground, Self::Walls, Self::Floors];

    pub fn name(self) -> &'static str {
        match self {
            Self::Ground => "Ground",
            Self::Walls => "Walls",
            Self::Floors => "Floors and more",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum Look {
    Realistic,
    #[default]
    Stylized,
    LowPoly,
    PixelArt,
}

impl Look {
    pub const ALL: [Self; 4] = [
        Self::Realistic,
        Self::Stylized,
        Self::LowPoly,
        Self::PixelArt,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Realistic => "Realistic",
            Self::Stylized => "Stylized",
            Self::LowPoly => "Low poly",
            Self::PixelArt => "Pixel art",
        }
    }
}

/// What lies on top.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum Cover {
    #[default]
    None,
    /// Grows in the gaps first.
    Moss,
    /// Lies on what is high.
    Snow,
    Dirt,
    Sand,
    /// Fills what is low.
    Water,
    /// Covers a wall, and has fallen off in places.
    Plaster,
}

impl Cover {
    pub const ALL: [Self; 7] = [
        Self::None,
        Self::Moss,
        Self::Snow,
        Self::Dirt,
        Self::Sand,
        Self::Water,
        Self::Plaster,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::None => "Nothing",
            Self::Moss => "Moss",
            Self::Snow => "Snow",
            Self::Dirt => "Dirt",
            Self::Sand => "Sand",
            Self::Water => "Water",
            Self::Plaster => "Plaster",
        }
    }

    pub fn color(self) -> Vec3 {
        match self {
            Self::None | Self::Moss => of(0x566e2c),
            Self::Snow => of(0xeef4fb),
            Self::Dirt => of(0x6a4e35),
            Self::Sand => of(0xd9b87c),
            Self::Water => of(0x3c5a63),
            Self::Plaster => of(0xe6d7ba),
        }
    }
}

/// A color of a texture and what it is for.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Swatch {
    pub name: &'static str,
    pub color: Vec3,
}

/// A color as it is written on the web.
pub(crate) fn of(code: u32) -> Vec3 {
    let part = |shift: u32| ((code >> shift) & 255) as f32 / 255.0;
    Vec3::new(part(16), part(8), part(0))
}

impl TextureKind {
    pub const ALL: [Self; 24] = [
        Self::Grass,
        Self::Clover,
        Self::Leaves,
        Self::Dirt,
        Self::CrackedEarth,
        Self::Sand,
        Self::Gravel,
        Self::Snow,
        Self::Ice,
        Self::Lava,
        Self::Bricks,
        Self::StoneBlocks,
        Self::Plaster,
        Self::Concrete,
        Self::Rock,
        Self::Planks,
        Self::Bark,
        Self::Cobblestones,
        Self::Paving,
        Self::Tiles,
        Self::Asphalt,
        Self::Metal,
        Self::RoofTiles,
        Self::Fabric,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Grass => "Grass",
            Self::Clover => "Clover",
            Self::Leaves => "Leaves",
            Self::Dirt => "Dirt",
            Self::CrackedEarth => "Cracked earth",
            Self::Sand => "Sand",
            Self::Gravel => "Gravel",
            Self::Snow => "Snow",
            Self::Ice => "Ice",
            Self::Lava => "Lava",
            Self::Bricks => "Bricks",
            Self::StoneBlocks => "Stone blocks",
            Self::Plaster => "Plaster",
            Self::Concrete => "Concrete",
            Self::Rock => "Rock",
            Self::Planks => "Planks",
            Self::Bark => "Bark",
            Self::Cobblestones => "Cobblestones",
            Self::Paving => "Paving",
            Self::Tiles => "Tiles",
            Self::Asphalt => "Asphalt",
            Self::Metal => "Metal plates",
            Self::RoofTiles => "Roof tiles",
            Self::Fabric => "Fabric",
        }
    }

    pub fn group(self) -> TextureGroup {
        match self {
            Self::Grass
            | Self::Clover
            | Self::Leaves
            | Self::Dirt
            | Self::CrackedEarth
            | Self::Sand
            | Self::Gravel
            | Self::Snow
            | Self::Ice
            | Self::Lava => TextureGroup::Ground,
            Self::Bricks
            | Self::StoneBlocks
            | Self::Plaster
            | Self::Concrete
            | Self::Rock
            | Self::Planks
            | Self::Bark => TextureGroup::Walls,
            _ => TextureGroup::Floors,
        }
    }

    /// Whether it is made of parts with gaps between them.
    pub fn has_gaps(self) -> bool {
        matches!(
            self,
            Self::CrackedEarth
                | Self::Lava
                | Self::Bricks
                | Self::StoneBlocks
                | Self::Planks
                | Self::Cobblestones
                | Self::Paving
                | Self::Tiles
                | Self::Metal
        )
    }

    /// How many parts lie next to each other, and how many meters they cover.
    fn usual(self) -> (u32, f32) {
        match self {
            Self::Grass => (14, 1.5),
            Self::Clover => (9, 1.0),
            Self::Leaves => (8, 1.5),
            Self::Dirt => (8, 2.0),
            Self::CrackedEarth => (5, 2.0),
            Self::Sand => (7, 2.0),
            Self::Gravel => (15, 1.0),
            Self::Snow => (4, 2.0),
            Self::Ice => (4, 2.0),
            Self::Lava => (4, 3.0),
            Self::Bricks => (4, 1.2),
            Self::StoneBlocks => (3, 2.0),
            Self::Plaster => (4, 2.0),
            Self::Concrete => (2, 2.5),
            Self::Rock => (3, 3.0),
            Self::Planks => (6, 1.2),
            Self::Bark => (8, 1.0),
            Self::Cobblestones => (7, 1.5),
            Self::Paving => (4, 2.0),
            Self::Tiles => (4, 1.2),
            Self::Asphalt => (30, 2.0),
            Self::Metal => (2, 2.0),
            Self::RoofTiles => (6, 1.5),
            Self::Fabric => (28, 0.3),
        }
    }

    /// Its colors when nobody chose others.
    pub fn swatches(self) -> [Swatch; 3] {
        let (names, colors) = match self {
            Self::Grass => (["Blades", "Tips", "Earth"], [0x4f8a26, 0xa9c747, 0x33401c]),
            Self::Clover => (
                ["Leaves", "Young leaves", "Below"],
                [0x4c9434, 0x8fbf4a, 0x1f3f1f],
            ),
            Self::Leaves => (
                ["Leaves", "Other leaves", "Earth"],
                [0xc4691f, 0xd9a437, 0x3b2a1c],
            ),
            Self::Dirt => (
                ["Earth", "Dry earth", "Pebbles"],
                [0x6b4a30, 0x967150, 0x9a8f80],
            ),
            Self::CrackedEarth => (
                ["Earth", "Dry earth", "Cracks"],
                [0xa8794f, 0xc79c6b, 0x4a2f1e],
            ),
            Self::Sand => (
                ["Sand", "Light sand", "Shade"],
                [0xdcb274, 0xf0d29a, 0xb98650],
            ),
            Self::Gravel => (
                ["Pebbles", "Other pebbles", "Below"],
                [0x8e8a84, 0xb7a68f, 0x3d3933],
            ),
            Self::Snow => (
                ["Snow", "Fresh snow", "Shade"],
                [0xe4edf7, 0xffffff, 0xa9c2de],
            ),
            Self::Ice => (
                ["Ice", "Cracks", "Deep ice"],
                [0x9fd2e8, 0xeafaff, 0x3f8fb8],
            ),
            Self::Lava => (["Crust", "Embers", "Glow"], [0x2e2523, 0x57403a, 0xff6a14]),
            Self::Bricks => (
                ["Bricks", "Other bricks", "Mortar"],
                [0xa5492f, 0xc27248, 0xb9a893],
            ),
            Self::StoneBlocks => (
                ["Stone", "Other stones", "Gaps"],
                [0x8f8b80, 0xaea48d, 0x4c4a44],
            ),
            Self::Plaster => (
                ["Plaster", "Light plaster", "Stains"],
                [0xd8c7a6, 0xeadfc6, 0xa68f6d],
            ),
            Self::Concrete => (
                ["Concrete", "Light spots", "Stains"],
                [0x93928e, 0xaeaca6, 0x6b6a67],
            ),
            Self::Rock => (
                ["Rock", "Light rock", "Cracks"],
                [0x7d766c, 0xa59a89, 0x423d38],
            ),
            Self::Planks => (
                ["Wood", "Other planks", "Gaps"],
                [0x9a673a, 0xbd8a54, 0x3a2414],
            ),
            Self::Bark => (
                ["Bark", "Light bark", "Cracks"],
                [0x6d4d35, 0x92704f, 0x2e1f16],
            ),
            Self::Cobblestones => (
                ["Stones", "Other stones", "Gaps"],
                [0x88857f, 0xa79a87, 0x514736],
            ),
            Self::Paving => (
                ["Stones", "Other stones", "Gaps"],
                [0xa39a88, 0xc0ac8c, 0x5c5344],
            ),
            Self::Tiles => (
                ["Tiles", "Other tiles", "Joints"],
                [0x2f7f8f, 0xe9e2d0, 0xcfc8ba],
            ),
            Self::Asphalt => (
                ["Asphalt", "Stones", "Cracks"],
                [0x47474a, 0x7d7b78, 0x232325],
            ),
            Self::Metal => (
                ["Metal", "Worn metal", "Rust"],
                [0x707980, 0xa3abb0, 0x8a4a24],
            ),
            Self::RoofTiles => (
                ["Tiles", "Other tiles", "Below"],
                [0xa84f33, 0xc5754a, 0x3d2219],
            ),
            Self::Fabric => (
                ["Threads", "Other threads", "Below"],
                [0x9c3f4a, 0xc9a37a, 0x3a1f24],
            ),
        };
        std::array::from_fn(|at| Swatch {
            name: names[at],
            color: of(colors[at]),
        })
    }
}

/// How a texture is drawn. The same recipe always draws the same.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct TextureRecipe {
    pub kind: TextureKind,
    pub look: Look,
    /// Another number gives other bricks of the same kind.
    pub seed: u32,
    /// Width and height of the images, in pixels.
    pub size: u32,
    /// How many parts lie next to each other: bricks, stones, waves.
    pub across: u32,
    /// How wide the ground or wall is that the images cover, in meters.
    pub meters: f32,
    /// The usual colors of the kind if there are none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub colors: Option<[Vec3; 3]>,
    /// How much colors differ from part to part, from 0 to 1.
    pub variety: f32,
    /// How wide the gaps between parts are, from 0 to 1.
    pub gaps: f32,
    /// How high and low it is. 1 is usual.
    pub relief: f32,
    /// How old it looks: cracks, chips and stains, from 0 to 1.
    pub wear: f32,
    /// More for polished or wet, less for dry. 0 is usual, from -1 to 1.
    pub polish: f32,
    /// How bright lava shines. 1 is usual.
    pub glow: f32,
    pub cover: Cover,
    /// How much of it is covered, from 0 to 1.
    pub cover_amount: f32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cover_color: Option<Vec3>,
}

impl Default for TextureRecipe {
    fn default() -> Self {
        Self::new(TextureKind::default(), Look::default())
    }
}

impl TextureRecipe {
    /// Images are not larger than this.
    pub const LARGEST: u32 = 4096;
    pub const MOST_ACROSS: u32 = 64;
    /// Sizes to choose from.
    pub const SIZES: [u32; 5] = [256, 512, 1024, 2048, 4096];
    /// Those of pixel art.
    pub const PIXEL_SIZES: [u32; 4] = [16, 32, 64, 128];

    pub fn new(kind: TextureKind, look: Look) -> Self {
        let (across, meters) = kind.usual();
        let mut recipe = Self {
            kind,
            look: Look::Realistic,
            seed: 1,
            size: 1024,
            across,
            meters,
            colors: None,
            variety: 0.5,
            gaps: 0.35,
            relief: 1.0,
            wear: 0.3,
            polish: 0.0,
            glow: 1.0,
            cover: Cover::None,
            cover_amount: 0.4,
            cover_color: None,
        };
        recipe.set_look(look);
        recipe
    }

    /// Changes the look, with what suits it: fewer and larger parts, and small images for pixel art.
    pub fn set_look(&mut self, look: Look) {
        let was_pixels = self.look == Look::PixelArt;
        let usual = Self::usual_across(self.kind, self.look);
        if self.across == usual {
            self.across = Self::usual_across(self.kind, look);
        }
        self.look = look;
        match (was_pixels, look == Look::PixelArt) {
            (false, true) => self.size = 64,
            (true, false) => self.size = 1024,
            _ => {}
        }
    }

    pub fn usual_across(kind: TextureKind, look: Look) -> u32 {
        let across = kind.usual().0;
        let fewer = |share: f32| ((across as f32 * share).round() as u32).max(2);
        match look {
            Look::Realistic => across,
            Look::Stylized => fewer(0.75),
            Look::LowPoly => fewer(0.7),
            Look::PixelArt => fewer(0.55),
        }
    }

    /// The same with every number in its range.
    pub fn tidy(&self) -> Self {
        let share = |value: f32| {
            if value.is_finite() {
                value.clamp(0.0, 1.0)
            } else {
                0.0
            }
        };
        let within = |value: f32, low: f32, high: f32| match value.is_finite() {
            true => value.clamp(low, high),
            false => 1.0,
        };
        let pixels = self.look == Look::PixelArt;
        Self {
            size: match pixels {
                true => self.size.clamp(8, 256),
                false => self.size.clamp(32, Self::LARGEST),
            },
            across: self.across.clamp(1, Self::MOST_ACROSS),
            meters: within(self.meters, 0.05, 100.0),
            variety: share(self.variety),
            gaps: share(self.gaps),
            relief: within(self.relief, 0.0, 3.0),
            wear: share(self.wear),
            polish: within(self.polish, -1.0, 1.0),
            glow: within(self.glow, 0.0, 10.0),
            cover_amount: share(self.cover_amount),
            ..self.clone()
        }
    }

    pub fn palette(&self) -> [Vec3; 3] {
        self.colors
            .unwrap_or_else(|| self.kind.swatches().map(|swatch| swatch.color))
    }

    /// The same, small and quick to draw, to be looked at.
    pub fn small(&self, size: u32) -> Self {
        let mut recipe = self.clone();
        if self.look != Look::PixelArt {
            recipe.size = size.min(self.size);
        }
        recipe
    }
}
