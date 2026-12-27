//! Chance that repeats: everything here is the same again after a whole
//! picture, so that no seam shows. `at` goes from 0 to 1 over the picture.

use real_engine::glam::{IVec2, Vec2};

pub fn hash(x: i32, y: i32, seed: u32) -> u32 {
    let mut h = seed ^ 0x9e37_79b9;
    for part in [x as u32, y as u32] {
        h = (h ^ part).wrapping_mul(0x85eb_ca6b);
        h ^= h >> 15;
        h = h.wrapping_mul(0xc2b2_ae35);
        h ^= h >> 13;
    }
    h
}

/// From 0 to 1. Each `turn` gives another number for the same thing.
pub fn chance(id: u32, turn: u32) -> f32 {
    (hash(id as i32, turn as i32, 77) >> 8) as f32 / 16_777_216.0
}

/// From -1 to 1.
pub fn swing(id: u32, turn: u32) -> f32 {
    chance(id, turn) * 2.0 - 1.0
}

pub fn smooth(low: f32, high: f32, x: f32) -> f32 {
    let t = ((x - low) / (high - low)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

pub fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// Soft waves around 0, about -1 to 1, with `across` by `down` cells in the picture.
pub fn waves(at: Vec2, cells: IVec2, seed: u32) -> f32 {
    let cells = cells.max(IVec2::ONE);
    let p = at * cells.as_vec2();
    let low = p.floor();
    let f = p - low;
    let cell = low.as_ivec2();
    let slope = |dx: i32, dy: i32| {
        let c = (cell + IVec2::new(dx, dy)).rem_euclid(cells);
        let h = hash(c.x, c.y, seed);
        // Eight directions are enough, and cost no sine.
        let (x, y) = match h & 7 {
            0 => (1.0, 0.0),
            1 => (-1.0, 0.0),
            2 => (0.0, 1.0),
            3 => (0.0, -1.0),
            4 => (0.707, 0.707),
            5 => (-0.707, 0.707),
            6 => (0.707, -0.707),
            _ => (-0.707, -0.707),
        };
        x * (f.x - dx as f32) + y * (f.y - dy as f32)
    };
    let u = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
    let top = mix(slope(0, 0), slope(1, 0), u.x);
    let bottom = mix(slope(0, 1), slope(1, 1), u.x);
    mix(top, bottom, u.y) * 1.5
}

/// Waves on waves, each layer half as large and `keep` as strong. Around 0.
pub fn layers(at: Vec2, cells: IVec2, count: u32, keep: f32, seed: u32) -> f32 {
    let (mut sum, mut strength, mut all) = (0.0, 1.0, 0.0);
    for layer in 0..count {
        sum += waves(at, cells * (1 << layer), seed.wrapping_add(layer * 131)) * strength;
        all += strength;
        strength *= keep;
    }
    sum / all
}

pub fn fbm(at: Vec2, cells: u32, count: u32, seed: u32) -> f32 {
    layers(at, IVec2::splat(cells as i32), count, 0.5, seed)
}

/// Sharp ridges, from 0 to 1.
pub fn ridges(at: Vec2, cells: u32, count: u32, seed: u32) -> f32 {
    let (mut sum, mut strength, mut all) = (0.0, 1.0, 0.0);
    for layer in 0..count {
        let cells = IVec2::splat((cells << layer) as i32);
        let wave = waves(at, cells, seed.wrapping_add(layer * 71));
        let ridge = 1.0 - wave.abs().min(1.0);
        sum += ridge * ridge * strength;
        all += strength;
        strength *= 0.5;
    }
    sum / all
}

/// Moves a place a little, so that straight things bend. `far` is in widths of the picture.
pub fn bent(at: Vec2, cells: u32, far: f32, seed: u32) -> Vec2 {
    at + Vec2::new(fbm(at, cells, 3, seed), fbm(at, cells, 3, seed ^ 0x55aa)) * far
}

/// Where a place lies among cells that grow around points.
pub struct Cell {
    pub id: u32,
    /// From the point of the cell to the place, in cells.
    pub from_middle: Vec2,
    /// To the border with the next cell, in cells.
    pub border: f32,
}

/// `loose` is how far points are from an even grid, from 0 to 1.
pub fn cell(at: Vec2, cells: IVec2, loose: f32, seed: u32) -> Cell {
    let cells = cells.max(IVec2::splat(2));
    let p = at * cells.as_vec2();
    let base = p.floor().as_ivec2();
    let point = |cell: IVec2| {
        let c = cell.rem_euclid(cells);
        let id = hash(c.x, c.y, seed);
        let moved = Vec2::new(swing(id, 1), swing(id, 2)) * 0.5 * loose;
        (id, cell.as_vec2() + 0.5 + moved)
    };
    let mut best = (f32::MAX, 0, Vec2::ZERO, base);
    for y in -2..=2 {
        for x in -2..=2 {
            let c = base + IVec2::new(x, y);
            let (id, q) = point(c);
            let far = q.distance_squared(p);
            if far < best.0 {
                best = (far, id, q, c);
            }
        }
    }
    let (_, id, middle, home) = best;
    let mut border = f32::MAX;
    for y in -2..=2 {
        for x in -2..=2 {
            if (x, y) == (0, 0) {
                continue;
            }
            let (_, q) = point(home + IVec2::new(x, y));
            let way = q - middle;
            let far = ((middle + q) * 0.5 - p).dot(way.normalize_or_zero());
            border = border.min(far);
        }
    }
    Cell {
        id,
        from_middle: p - middle,
        border: border.max(0.0),
    }
}
