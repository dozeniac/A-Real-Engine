use real_engine::glam::{IVec2, Vec2, Vec3};

use super::{cracks, lay, Laying, Plan};
use crate::canvas::{Canvas, Spot};
use crate::laid::{in_cells, in_rows};
use crate::noise::{bent, chance, fbm, layers, mix, ridges, smooth};

pub fn bricks(plan: &Plan) -> Canvas {
    let how = Laying {
        high: 0.16,
        bevel: if plan.is_real() { 0.11 } else { 0.2 },
        gap: 0.55,
        coarse: 0.42,
        lean: 0.10,
        rough: 0.86,
        chips: 1.0,
    };
    Canvas::paint(plan.size, |at| {
        let bent = plan.bend(at, 2.0, 0.012 * (1.0 + plan.wear), 0);
        let part = in_rows(bent, plan.across, 2.6, 0.5, 0.0, 0.25, plan.seed);
        let mut spot = lay(plan, at, &part, &how);
        // Some were burnt darker.
        if chance(part.id, 61) < 0.16 * plan.variety && part.edge > plan.gaps * 0.55 * part.half.y {
            spot.color *= 0.68;
        }
        spot
    })
}

pub fn blocks(plan: &Plan) -> Canvas {
    let how = Laying {
        high: 0.17,
        bevel: if plan.is_real() { 0.13 } else { 0.2 },
        gap: 0.22,
        coarse: 0.55,
        lean: 0.10,
        rough: 0.88,
        chips: 1.0,
    };
    Canvas::paint(plan.size, |at| {
        let bent = plan.bend(at, 2.0, 0.03, 0);
        let part = in_rows(bent, plan.across, 1.7, 0.5, 0.8, 0.3, plan.seed);
        lay(plan, at, &part, &how)
    })
}

pub fn cobbles(plan: &Plan) -> Canvas {
    let how = Laying {
        high: if plan.flat { 0.22 } else { 0.32 },
        bevel: 0.40,
        gap: 0.34,
        coarse: if plan.flat { 0.55 } else { 0.24 },
        lean: 0.10,
        rough: 0.74,
        chips: 0.5,
    };
    Canvas::paint(plan.size, |at| {
        let bent = plan.bend(at, 1.5, 0.05, 0);
        lay(
            plan,
            at,
            &in_cells(bent, plan.across, 0.62, plan.seed),
            &how,
        )
    })
}

pub fn paving(plan: &Plan) -> Canvas {
    let how = Laying {
        high: 0.09,
        bevel: if plan.is_real() { 0.06 } else { 0.1 },
        gap: 0.24,
        coarse: if plan.flat { 0.5 } else { 0.45 },
        lean: 0.10,
        rough: 0.82,
        chips: 0.8,
    };
    Canvas::paint(plan.size, |at| {
        let bent = plan.bend(at, 1.5, 0.05, 0);
        lay(plan, at, &in_cells(bent, plan.across, 0.9, plan.seed), &how)
    })
}

pub fn plaster(plan: &Plan) -> Canvas {
    let [plaster, light, stain] = plan.colors;
    let seed = plan.seed;
    let part = plan.part;
    Canvas::paint(plan.size, |at| {
        let bend = bent(at, plan.across, part * 0.5, seed);
        // Strokes of the trowel in two directions.
        let one = layers(
            bend,
            IVec2::new(plan.cells(1.0) as i32, plan.cells(5.0) as i32),
            4,
            0.55,
            seed ^ 1,
        );
        let two = layers(
            bend,
            IVec2::new(plan.cells(4.0) as i32, plan.cells(1.0) as i32),
            4,
            0.55,
            seed ^ 2,
        );
        let way = smooth(-0.2, 0.2, fbm(at, plan.cells(0.7), 3, seed ^ 3));
        let strokes = mix(one, two, way);
        let sand = fbm(at, plan.cells(24.0), 3, seed ^ 4) * plan.fine;
        let cloud = fbm(at, plan.cells(0.6), 5, seed ^ 5);
        let mut color = plaster.lerp(
            light,
            (0.45 + cloud * 1.6 * plan.variety + strokes * 0.6).clamp(0.0, 1.0),
        );
        let run = layers(
            at,
            IVec2::new(plan.cells(3.0) as i32, plan.cells(0.4) as i32),
            4,
            0.5,
            seed ^ 6,
        );
        let stains = smooth(
            0.62 - plan.wear * 0.7,
            1.1 - plan.wear * 0.5,
            run + cloud * 0.6 + 0.2,
        );
        color = color.lerp(stain, stains * 0.65);
        color *= 1.0 + sand * 0.22;
        let crack = cracks(bend, plan.cells(0.6), 0.035, seed ^ 7)
            * smooth(-0.1, 0.3, cloud + plan.wear - 0.45)
            * plan.wear.sqrt();
        color *= 1.0 - crack * 0.6;
        Spot {
            height: part * (strokes * 0.035 + sand * 0.008 - crack * 0.02),
            color,
            rough: 0.9 + sand * 0.1,
            ..Spot::default()
        }
    })
}

pub fn concrete(plan: &Plan) -> Canvas {
    let [concrete, light, stain] = plan.colors;
    let seed = plan.seed;
    let part = plan.part;
    Canvas::paint(plan.size, |at| {
        let cloud = fbm(at, plan.cells(1.5), 6, seed);
        let fine = fbm(at, plan.cells(40.0), 3, seed ^ 1) * plan.fine;
        let hole = crate::noise::cell(at, IVec2::splat(plan.cells(16.0) as i32), 1.0, seed ^ 2);
        let is_hole = chance(hole.id, 1) < 0.10 + plan.wear * 0.12;
        let wide = 0.06 + chance(hole.id, 2) * 0.16;
        let pit = if is_hole {
            1.0 - smooth(wide * 0.6, wide, hole.from_middle.length())
        } else {
            0.0
        };
        let mut color = concrete.lerp(light, (0.4 + cloud * 1.5 * plan.variety).clamp(0.0, 1.0));
        let run = layers(
            at,
            IVec2::new(plan.cells(6.0) as i32, plan.cells(1.0) as i32),
            5,
            0.55,
            seed ^ 3,
        );
        color = color.lerp(
            stain,
            smooth(0.5 - plan.wear * 0.5, 1.0, run + cloud * 0.7 + 0.25) * 0.75,
        );
        // The joints of the plates, and the holes of what held the mold.
        let plate = (at * plan.across as f32).fract();
        let near = plate.min(1.0 - plate).min_element() * part;
        let joint = 1.0 - smooth(0.0010, 0.0032, near);
        let corner = (plate - 0.5).abs() - 0.32;
        let far = corner.length() * part;
        let anchor = 1.0 - smooth(0.0095, 0.0115, far);
        let bend = bent(at, plan.cells(2.0), part * 0.15, seed ^ 5);
        let crack = cracks(bend, plan.cells(1.0), 0.018, seed ^ 4)
            * smooth(0.0, 0.25, cloud + plan.wear - 0.5);
        color *= 1.0 + fine * 0.25 - pit * 0.35 - joint * 0.45 - anchor * 0.35 - crack * 0.55;
        Spot {
            height: part * (cloud * 0.008 + fine * 0.0018 - pit * 0.007 - crack * 0.01)
                - joint * 0.004
                - anchor * 0.006,
            color,
            rough: 0.82 + cloud * 0.15,
            ..Spot::default()
        }
    })
}

pub fn rock(plan: &Plan) -> Canvas {
    let [rock, light, deep] = plan.colors;
    let seed = plan.seed;
    let part = plan.part;
    Canvas::paint(plan.size, |at| {
        let bend = bent(at, plan.across, part * 0.45, seed);
        // Broken pieces of several sizes, each a plane that leans its own way.
        let (mut height, mut tone, mut gap) = (0.0, 0.0, 0.0f32);
        for (turn, (times, strength)) in [(1.0, 1.0), (2.3, 0.42), (5.0, 0.16)]
            .into_iter()
            .enumerate()
        {
            let cells = IVec2::new(plan.cells(times) as i32, plan.cells(times * 1.5) as i32);
            let piece = crate::noise::cell(bend, cells, 0.95, seed ^ (turn as u32 + 9));
            let lean = Vec2::from_angle(chance(piece.id, 1) * std::f32::consts::TAU)
                * (0.25 + chance(piece.id, 2) * 0.55);
            height += (piece.from_middle.dot(lean) + chance(piece.id, 3) * 0.55) * strength * 0.42;
            tone += (chance(piece.id, 4) - 0.5) * strength;
            let crack = 1.0 - smooth(0.0, 0.035 + plan.gaps * 0.07, piece.border);
            gap = gap.max(crack * strength.sqrt() * smooth(0.25, 0.75, chance(piece.id, 5) + 0.35));
        }
        let rough = layers(
            bend,
            IVec2::new(plan.cells(3.0) as i32, plan.cells(7.0) as i32),
            6,
            0.55,
            seed ^ 1,
        );
        let sharp = ridges(bend, plan.cells(2.0), 5, seed ^ 2);
        height += rough * 0.10 + (sharp - 0.5) * 0.12 * plan.fine.max(0.25) - gap * 0.16;
        let cloud = fbm(at, plan.cells(1.0), 4, seed ^ 3);
        let mut color = rock.lerp(
            light,
            (0.35 + tone * 0.6 * plan.variety * 2.0 + cloud * 0.6 + height * 0.35).clamp(0.0, 1.0),
        );
        color *= 1.0 + rough * 0.45 * plan.fine.max(0.3);
        color = color.lerp(deep, gap * 0.75);
        // Rust-colored veins, where it is old.
        let vein = smooth(
            0.35,
            0.75,
            fbm(bend, plan.cells(1.4), 4, seed ^ 6) + plan.wear * 0.5,
        );
        color = color.lerp(color * Vec3::new(1.12, 0.93, 0.74), vein * plan.wear);
        Spot {
            height: height * part * 0.33,
            color,
            rough: 0.88 + rough * 0.1,
            ..Spot::default()
        }
    })
}
