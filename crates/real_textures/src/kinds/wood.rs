use real_engine::glam::{IVec2, Vec2};

use super::{lay, Laying, Plan};
use crate::canvas::{Canvas, Spot};
use crate::laid::in_rows;
use crate::noise::{bent, cell, chance, layers, ridges, smooth, swing};

pub fn planks(plan: &Plan) -> Canvas {
    let how = Laying {
        high: 0.09,
        bevel: if plan.is_real() { 0.05 } else { 0.11 },
        gap: 0.12,
        coarse: 0.0,
        lean: 0.12,
        rough: 0.68,
        chips: 0.35,
    };
    let seed = plan.seed;
    // Planks run across, `across` of them above each other.
    let along = (plan.across / 5).max(1);
    let long = plan.across as f32 / along as f32;
    Canvas::paint(plan.size, |at| {
        let part = in_rows(
            at,
            along,
            long,
            0.0,
            if along > 1 { 0.6 } else { 0.35 },
            0.1,
            seed,
        );
        let mut spot = lay(plan, at, &part, &how);
        let on = smooth(
            0.0,
            part.half.y * 0.1,
            part.edge - how.gap * plan.gaps * part.half.y,
        );
        // Each was cut from another tree.
        let own = Vec2::new(chance(part.id, 1), chance(part.id, 2));
        let wide = part.half.y * 2.0;
        let place = at + own;
        let slow = layers(
            place,
            IVec2::new(2, plan.cells(1.0) as i32),
            3,
            0.5,
            seed ^ 1,
        );
        // A knot now and then, and the grain flows around it.
        let knot_at = Vec2::new(swing(part.id, 4) * 0.7, swing(part.id, 5) * 0.4);
        let has_knot = chance(part.id, 3) < 0.35 + plan.wear * 0.3;
        let from_knot = (part.inside - knot_at) * part.half / wide * Vec2::new(0.55, 1.0);
        let far = from_knot.length();
        let near = if has_knot { (-far * 5.5).exp() } else { 0.0 };
        let rings = (part.inside.y * 0.5 + own.y) * 4.0
            + slow * 2.6
            + near * 3.2 * from_knot.y.signum() * (1.0 - near);
        let count = if plan.is_real() { 2.4 } else { 1.3 };
        let ring = (rings * count).rem_euclid(1.0);
        let ring = smooth(0.0, 0.75, ring) * (1.0 - smooth(0.88, 1.0, ring));
        let fiber = layers(
            place,
            IVec2::new(5, plan.cells(26.0) as i32),
            3,
            0.6,
            seed ^ 2,
        );
        let pore = smooth(
            0.25,
            0.6,
            layers(
                place,
                IVec2::new(24, plan.cells(40.0) as i32),
                2,
                0.6,
                seed ^ 3,
            ),
        );
        let knot = if has_knot {
            1.0 - smooth(0.05, 0.11, far)
        } else {
            0.0
        };
        let split = smooth(
            0.93,
            0.99,
            ridges(
                Vec2::new(place.x * 1.0, place.y),
                plan.cells(0.8).max(3),
                1,
                seed ^ 5,
            ),
        ) * plan.wear
            * smooth(0.4, 1.0, part.inside.x.abs());
        let strength = if plan.flat { 0.0 } else { on };
        let detail = plan.fine.max(0.25);
        spot.color *= 1.0
            - strength
                * (ring * 0.26 + pore * 0.22 * detail - fiber * 0.22 * detail
                    + knot * 0.5
                    + split * 0.6);
        spot.height -=
            strength * wide * (ring * 0.010 + pore * 0.012 * detail + knot * 0.012 + split * 0.05);
        spot.height += strength * wide * fiber * 0.012 * detail;
        spot.rough = (spot.rough + strength * (ring * 0.08 + pore * 0.15)).min(1.0);
        spot
    })
}

pub fn bark(plan: &Plan) -> Canvas {
    let [bark, light, deep] = plan.colors;
    let (seed, part) = (plan.seed, plan.part);
    Canvas::paint(plan.size, |at| {
        let bend = bent(at, plan.cells(0.5), part * 0.9, seed);
        let cells = IVec2::new(plan.across as i32, (plan.across / 3).max(2) as i32);
        let plate = cell(bend, cells, 0.95, seed ^ 1);
        let small = cell(bend, cells * 3, 0.9, seed ^ 2);
        let rise = smooth(0.0, 0.32 + plan.gaps * 0.2, plate.border);
        let fiber = layers(
            bend,
            IVec2::new(plan.cells(8.0) as i32, plan.cells(1.0) as i32),
            4,
            0.6,
            seed ^ 3,
        );
        let ridge = ridges(bend, plan.cells(1.0), 4, seed ^ 4);
        let split = 1.0 - smooth(0.0, 0.16, small.border);
        let mut height = rise * (0.75 + chance(plate.id, 1) * 0.35)
            + (fiber * 0.22 + (ridge - 0.5) * 0.15) * plan.fine.max(0.35) * rise;
        height -= split * 0.16 * rise;
        let tone = chance(plate.id, 2) * plan.variety + fiber * 0.6;
        let mut color = deep.lerp(bark.lerp(light, tone.clamp(0.0, 1.0)), 0.12 + rise * 0.88);
        color *= 1.0 - split * 0.25 + fiber * 0.3 * plan.fine;
        Spot {
            height: height * part * 0.30,
            color,
            rough: 0.93,
            ..Spot::default()
        }
    })
}
