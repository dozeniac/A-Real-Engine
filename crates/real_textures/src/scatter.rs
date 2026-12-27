//! Many small things that lie on each other: blades, leaves, pebbles.

use real_engine::glam::{IVec2, Vec2};

use crate::canvas::{rows, Canvas, Spot};
use crate::noise::{chance, hash, swing};

/// A thing that is drawn once.
#[derive(Debug, Clone, Copy)]
pub struct Thing {
    pub id: u32,
    pub at: Vec2,
    /// Its half size, in widths of the picture. Nothing is drawn beyond.
    pub reach: f32,
    pub turned: Vec2,
    /// What it lies on.
    pub base: f32,
}

/// `across` by `across` things, spread by chance but evenly.
pub fn spread(across: u32, seed: u32, thing: impl Fn(u32, Vec2) -> Option<Thing>) -> Vec<Thing> {
    let each = (0..across as i32).flat_map(|y| (0..across as i32).map(move |x| IVec2::new(x, y)));
    let made = each.filter_map(|cell| {
        let id = hash(cell.x, cell.y, seed);
        let moved = Vec2::new(swing(id, 91), swing(id, 92)) * 0.5;
        let at = (cell.as_vec2() + 0.5 + moved) / across as f32;
        thing(id, at)
    });
    made.collect()
}

/// A direction by chance.
pub fn any_way(id: u32) -> Vec2 {
    Vec2::from_angle(chance(id, 93) * std::f32::consts::TAU)
}

/// Draws all things. `spot` gets a thing, a place in it from -1 to 1, and what is
/// there already, and answers with what it looks like. The highest one shows.
pub fn draw(
    canvas: &mut Canvas,
    things: &[Thing],
    spot: impl Fn(&Thing, Vec2, &Spot) -> Option<Spot> + Sync,
) {
    let size = canvas.size;
    // Which things touch a row.
    let mut lines: Vec<Vec<(u32, i32)>> = vec![Vec::new(); size];
    for (index, thing) in things.iter().enumerate() {
        let low = ((thing.at.y - thing.reach) * size as f32).floor() as i32;
        let high = ((thing.at.y + thing.reach) * size as f32).ceil() as i32;
        for y in low..=high.min(low + size as i32 - 1) {
            lines[y.rem_euclid(size as i32) as usize].push((index as u32, y));
        }
    }
    rows(&mut canvas.spots, size, |y, row| {
        for (index, y) in &lines[y] {
            let thing = &things[*index as usize];
            let dy = (*y as f32 + 0.5) / size as f32 - thing.at.y;
            let low = ((thing.at.x - thing.reach) * size as f32).floor() as i32;
            let high = ((thing.at.x + thing.reach) * size as f32).ceil() as i32;
            for x in low..=high.min(low + size as i32 - 1) {
                let dx = (x as f32 + 0.5) / size as f32 - thing.at.x;
                let inside = Vec2::new(dx, dy) / thing.reach;
                let turned = Vec2::new(inside.dot(thing.turned), inside.perp_dot(thing.turned));
                if turned.abs().max_element() > 1.0 {
                    continue;
                }
                let place = &mut row[x.rem_euclid(size as i32) as usize];
                if let Some(new) = spot(thing, turned, place) {
                    if new.height > place.height {
                        *place = new;
                    }
                }
            }
        }
    });
}
