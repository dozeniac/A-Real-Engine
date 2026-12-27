use real_engine::glam::{IVec2, Vec2, Vec3};

use super::{cracks, lay, Laying, Plan};
use crate::canvas::{Canvas, Spot};
use crate::laid::in_rows;
use crate::noise::{bent, chance, fbm, hash, layers, smooth, swing};
use crate::scatter::{any_way, draw, spread, Thing};

pub fn tiles(plan: &Plan) -> Canvas {
    let how = Laying {
        high: 0.045,
        bevel: if plan.is_real() { 0.035 } else { 0.07 },
        gap: 0.14,
        coarse: 0.05,
        lean: 0.25,
        rough: 0.22,
        chips: 0.35,
    };
    // Laid as on a chessboard, so an even number.
    let across = (plan.across / 2 * 2).max(2);
    Canvas::paint(plan.size, |at| {
        let part = in_rows(at, across, 1.0, 0.0, 0.0, 0.06, plan.seed);
        let mut spot = lay(plan, at, &part, &how);
        let cell = (at * across as f32).floor().as_ivec2();
        let other = (cell.x + cell.y).rem_euclid(2) == 1;
        let on = smooth(
            0.0,
            part.half.y * 0.05,
            part.edge - how.gap * plan.gaps * part.half.y,
        );
        let light = 1.0 + swing(part.id, 12) * 0.12 * plan.variety;
        let cloud = fbm(at + chance(part.id, 1), plan.cells(2.0), 4, plan.seed ^ 11);
        let color = plan.colors[other as usize] * light * (1.0 + cloud * 0.12);
        let dirt = smooth(0.35, 0.9, cloud + plan.wear * 0.6) * plan.wear;
        spot.color = spot.color.lerp(color * (1.0 - dirt * 0.35), on * 0.92);
        spot.rough += dirt * 0.4 * on;
        spot
    })
}

pub fn asphalt(plan: &Plan) -> Canvas {
    let [asphalt, stones, deep] = plan.colors;
    let (seed, part) = (plan.seed, plan.part);
    let mut canvas = Canvas::paint(plan.size, |at| {
        let fine = fbm(at, plan.cells(2.0), 4, seed);
        Spot {
            height: fine * part * 0.12,
            color: asphalt * (0.78 + fine * 0.4),
            rough: 0.95,
            ..Spot::default()
        }
    });
    let things = spread(plan.cells(1.6), seed ^ 1, |id, at| {
        Some(Thing {
            id,
            at,
            reach: part * (0.28 + chance(id, 1) * 0.34),
            turned: any_way(id),
            base: swing(id, 2) * part * 0.12,
        })
    });
    draw(&mut canvas, &things, |thing, at, _| {
        let far = pebble(thing.id, at);
        (far < 1.0).then(|| Spot {
            height: thing.base + thing.reach * 0.55 * (1.0 - far * far).sqrt(),
            color: asphalt.lerp(stones, chance(thing.id, 3).powi(3) * (0.4 + plan.variety))
                * (0.9 + chance(thing.id, 4) * 0.25),
            rough: 0.8,
            ..Spot::default()
        })
    });
    canvas.each(|at, _, spot| {
        let bend = bent(at, 4, 0.05, seed ^ 5);
        let cloud = fbm(at, 3, 5, seed ^ 4);
        let old = smooth(0.0, 0.35, cloud + plan.wear - 0.45);
        let crack =
            cracks(bend, 3, 0.022, seed ^ 6).max(cracks(bend, 8, 0.03, seed ^ 7) * old) * old;
        spot.height -= crack * part * 0.8;
        spot.color = (spot.color * (1.0 + cloud * 0.35)).lerp(deep, crack * 0.85);
    });
    canvas
}

/// How far a place is from the middle of a pebble, 1 at its edge.
pub fn pebble(id: u32, at: Vec2) -> f32 {
    let long = 1.0 + chance(id, 81) * 0.45;
    let way = at.to_angle();
    let bumps = (way * 2.0 + chance(id, 82) * 6.0).sin() * 0.07
        + (way * 3.0 + chance(id, 83) * 6.0).sin() * 0.06;
    Vec2::new(at.x, at.y * long).length() * (1.12 + bumps)
}

pub fn metal(plan: &Plan) -> Canvas {
    let [metal, worn, rust] = plan.colors;
    let (seed, part) = (plan.seed, plan.part);
    Canvas::paint(plan.size, |at| {
        let plate = in_rows(at, plan.across, 1.0, 0.0, 0.0, 0.08, seed);
        let gap = plan.gaps * part * 0.03;
        let edge = plate.edge - gap;
        let bevel = part * 0.02;
        let rise = (edge / bevel).clamp(0.0, 1.0);
        let rise = if plan.flat {
            rise
        } else {
            smooth(0.0, 1.0, rise)
        };
        let mut height = rise * part * 0.016;
        // Rivets along the edges.
        let from_edge = (Vec2::ONE - plate.inside.abs()) * plate.half;
        let line = part * 0.085;
        let step = part / 6.0;
        let along = |x: f32| ((x / step).fract() - 0.5) * step;
        let place = (plate.inside * 0.5 + 0.5) * part;
        let one = Vec2::new(from_edge.x - line, along(place.y));
        let two = Vec2::new(along(place.x), from_edge.y - line);
        let inside = from_edge.min_element() > line * 0.7;
        let far = if inside {
            one.length().min(two.length())
        } else {
            1.0
        };
        let radius = part * 0.022;
        let rivet = (1.0 - (far / radius).powi(2)).max(0.0).sqrt();
        height += rivet * radius * 0.75;
        let around = 1.0 - smooth(radius, radius * 1.7, far);

        let brushed = layers(
            at + chance(plate.id, 1),
            IVec2::new(plan.cells(2.0) as i32, plan.cells(60.0) as i32),
            3,
            0.6,
            seed ^ 1,
        );
        let cloud = fbm(at, plan.cells(2.0), 5, seed ^ 2);
        let light = 1.0 + swing(plate.id, 12) * 0.22 * plan.variety;
        let mut color = metal * light * (1.0 + brushed * 0.18 * plan.fine.max(0.2) + cloud * 0.12);
        let rubbed =
            smooth(0.1, 0.9, rise) * (1.0 - smooth(bevel, bevel * 3.0, edge)) + rivet * 0.7;
        color = color.lerp(worn, (rubbed * (0.5 + plan.wear * 0.5)).min(1.0));
        // Rust begins in the gaps and around rivets, and runs down.
        let low = 1.0 - smooth(0.0, part * 0.10, edge);
        let run = layers(
            at,
            IVec2::new(plan.cells(9.0) as i32, plan.cells(1.5) as i32),
            4,
            0.55,
            seed ^ 3,
        );
        let eaten = cloud * 0.9 + run * 0.5 + low * 0.28 + around * 0.22 - 0.72 + plan.wear * 0.95;
        let eaten = smooth(0.0, 0.22, eaten);
        let grain = fbm(at, plan.cells(24.0), 4, seed ^ 4);
        color = color.lerp(rust * (1.0 + grain * 0.7 + cloud * 0.4), eaten);
        height += eaten * grain * part * 0.006 * plan.fine.max(0.3);
        color *= 0.35 + 0.65 * smooth(-0.2, 0.5, edge / bevel);
        Spot {
            height,
            color,
            rough: (0.36 + brushed * 0.12 + eaten * 0.52).clamp(0.05, 1.0),
            metal: 1.0 - eaten,
            ..Spot::default()
        }
    })
}

pub fn roof(plan: &Plan) -> Canvas {
    let (seed, across) = (plan.seed, plan.across as i32);
    let rows = ((plan.across as f32 * 0.8).round() as i32 + 1) / 2 * 2;
    let rows = rows.max(2);
    let (wide, high) = (1.0 / across as f32, 1.0 / rows as f32);
    Canvas::paint(plan.size, |at| {
        // The rows lie on each other: the lowest end of a tile covers the next row.
        let mut spot = Spot {
            color: plan.colors[2],
            rough: 0.95,
            ..Spot::default()
        };
        for back in (0..3).rev() {
            // The next higher row comes last, because it lies on top.
            let row = (at.y * rows as f32).floor() as i32 - 1 + back;
            let row = row - 1;
            let down = at.y * rows as f32 - row as f32;
            let shift = 0.5 * row.rem_euclid(2) as f32;
            let x = at.x * across as f32 - shift;
            let id = hash(
                (x.floor() as i32).rem_euclid(across),
                row.rem_euclid(rows),
                seed,
            );
            let side = (x.fract() + (x < 0.0) as i32 as f32 - 0.5) * 2.0;
            let down = down + swing(id, 1) * 0.06 * (0.4 + plan.wear);
            // Round at the lower end.
            let end = 1.62 - 0.42 * (1.0 - (1.0 - side * side).max(0.0).sqrt());
            let rim = ((end - down) * high).min((1.0 - side.abs()) * wide * 0.5);
            let gap = wide * 0.03 * (0.3 + plan.gaps);
            if down < 0.0 || rim < gap {
                continue;
            }
            let bevel = wide * if plan.is_real() { 0.05 } else { 0.10 };
            let rise = ((rim - gap) / bevel).clamp(0.0, 1.0);
            let rise = if plan.flat {
                rise
            } else {
                (1.0 - (1.0 - rise).powi(2)).sqrt()
            };
            let place = at + Vec2::new(chance(id, 2), chance(id, 3));
            let grain = fbm(place, plan.cells(3.0), 5, seed ^ 1);
            let fine = fbm(place, plan.cells(18.0), 3, seed ^ 2) * plan.fine;
            let mut color = plan.tone(id);
            if !plan.flat {
                color *= 1.0 + grain * 0.35 + fine * 0.3;
            }
            color *= 0.80 + 0.22 * down;
            color *= 1.0 + 0.18 * (1.0 - smooth(bevel, bevel * 2.0, rim)) * rise;
            let bow = 1.0 - side * side;
            spot = Spot {
                height: wide
                    * (down * 0.15
                        + rise * 0.05
                        + bow * 0.05
                        + if plan.flat {
                            0.0
                        } else {
                            grain * 0.02 + fine * 0.012
                        }
                        + swing(id, 4) * 0.015),
                color,
                rough: 0.8 + fine * 0.1,
                ..Spot::default()
            };
        }
        spot
    })
}

pub fn fabric(plan: &Plan) -> Canvas {
    let (seed, part) = (plan.seed, plan.part);
    let count = (plan.across / 2 * 2).max(2);
    let part = part.min(1.0 / count as f32);
    Canvas::paint(plan.size, |at| {
        let bend = at + fbm(at, 4, 3, seed) * part * 0.35;
        let p = bend * count as f32;
        let cell = p.floor().as_ivec2();
        let f = p - p.floor() - 0.5;
        // Threads go over and under each other in turn.
        let over = (cell.x + cell.y).rem_euclid(2) == 0;
        let (along, side, id) = match over {
            true => (f.x, f.y, hash(cell.y.rem_euclid(count as i32), 1, seed)),
            false => (f.y, f.x, hash(cell.x.rem_euclid(count as i32), 2, seed)),
        };
        let round = (1.0 - (side / 0.46).powi(2)).max(0.0).sqrt();
        let bow = (along * std::f32::consts::PI * 0.92).cos().max(0.0).sqrt();
        let twist = ((along * 3.0 + side * 2.2) * std::f32::consts::TAU).sin();
        let hair = fbm(at, plan.cells(5.0), 3, seed ^ 3) * plan.fine.max(0.2);
        let height = round * bow;
        let thread = plan.colors[!over as usize].lerp(plan.colors[0], 0.35 * (1.0 - plan.variety));
        let color = thread
            * (1.0
                + swing(id, 1) * 0.16 * plan.variety
                + twist * 0.10 * plan.fine.max(0.3)
                + hair * 0.35);
        let worn = smooth(0.3, 0.8, fbm(at, 4, 4, seed ^ 4) + plan.wear * 0.5) * plan.wear;
        let color = color.lerp(Vec3::splat(color.element_sum() / 3.0) * 1.15, worn * 0.5);
        Spot {
            height: part * (height * 0.42 + twist * 0.03 * round * plan.fine.max(0.3)),
            color: plan.colors[2].lerp(color, smooth(0.05, 0.5, height)),
            rough: 0.95,
            ..Spot::default()
        }
    })
}
