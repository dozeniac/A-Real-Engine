//! Parts that are laid next to each other: bricks, stones, planks.

use real_engine::glam::{IVec2, Vec2};

use crate::noise::{cell, chance, hash, swing};

/// The part at a place.
#[derive(Debug, Clone, Copy)]
pub struct Part {
    pub id: u32,
    /// To the middle of the gap around it, in widths of the picture.
    pub edge: f32,
    /// From -1 to 1 over the part, with y down.
    pub inside: Vec2,
    /// Half of its size.
    pub half: Vec2,
}

fn of_box(id: u32, from_middle: Vec2, half: Vec2, round: f32) -> Part {
    // Corners are round by this share of the shorter side.
    let radius = half.min_element() * round;
    let out = from_middle.abs() - half + radius;
    let far = out.max(Vec2::ZERO).length() + out.max_element().min(0.0) - radius;
    Part {
        id,
        edge: (-far).max(0.0),
        inside: from_middle / half,
        half,
    }
}

/// Rows of `across` parts, each `long` times as wide as high. Every other row is moved by
/// `shift` parts, and the length differs by `uneven`.
pub fn in_rows(
    at: Vec2,
    across: u32,
    long: f32,
    shift: f32,
    uneven: f32,
    round: f32,
    seed: u32,
) -> Part {
    let across = across.max(1);
    let mut rows = (across as f32 * long).round().max(1.0) as i32;
    if shift != 0.0 {
        // Without a seam, the last row has to be moved differently than the first one.
        rows = (rows + 1) / 2 * 2;
    }
    let y = at.y.rem_euclid(1.0) * rows as f32;
    let row = (y as i32).min(rows - 1);
    let of_row = hash(row, 5, seed);
    let more = uneven > 0.0 && across > 2;
    let count = match more {
        true => (across as i32 + (chance(of_row, 1) * 3.0) as i32 - 1).max(2),
        false => across as i32,
    };
    let moved = match uneven > 0.0 {
        true => chance(of_row, 2),
        false => shift * (row % 2) as f32,
    };
    let x = at.x * count as f32 - moved;
    let border = |index: i32| {
        let id = hash(index.rem_euclid(count), row, seed ^ 0xb0);
        index as f32 + swing(id, 3) * 0.42 * uneven
    };
    let mut column = x.floor() as i32;
    if x < border(column) {
        column -= 1;
    } else if x >= border(column + 1) {
        column += 1;
    }
    let (left, right) = (border(column), border(column + 1));
    let half = Vec2::new((right - left) * 0.5 / count as f32, 0.5 / rows as f32);
    let from_middle = Vec2::new(
        (x - (left + right) * 0.5) / count as f32,
        (y - row as f32 - 0.5) / rows as f32,
    );
    of_box(
        hash(column.rem_euclid(count), row, seed),
        from_middle,
        half,
        round,
    )
}

/// Stones without rows.
pub fn in_cells(at: Vec2, across: u32, loose: f32, seed: u32) -> Part {
    let across = across.max(2) as i32;
    let cell = cell(at, IVec2::splat(across), loose, seed);
    let wide = 1.0 / across as f32;
    Part {
        id: cell.id,
        edge: cell.border * wide,
        inside: cell.from_middle * 2.0,
        half: Vec2::splat(wide * 0.5),
    }
}
