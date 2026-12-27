use real_engine::glam::{IVec2, Vec2, Vec3};

use super::made::pebble;
use super::Plan;
use crate::canvas::{Canvas, Spot};
use crate::laid::in_cells;
use crate::noise::{bent, chance, fbm, layers, mix, ridges, smooth, swing};
use crate::scatter::{any_way, draw, spread, Thing};

fn stones(plan: &Plan, across: u32, share: f32, low: f32, high: f32, turn: u32) -> Vec<Thing> {
    let wide = 1.0 / across as f32;
    spread(across, plan.seed ^ turn, |id, at| {
        (chance(id, 1) < share).then(|| Thing {
            id,
            at,
            reach: wide * (low + chance(id, 2).powf(1.7) * (high - low)),
            turned: any_way(id),
            base: 0.0,
        })
    })
}

/// A stone that lies in something, `sunk` by a share of its size.
fn stone(plan: &Plan, thing: &Thing, at: Vec2, color: Vec3, sunk: f32) -> Option<Spot> {
    let far = pebble(thing.id, at);
    if far >= 1.0 {
        return None;
    }
    let place = thing.at + at * thing.reach;
    let mut round = (1.0 - far * far).sqrt();
    if plan.flat {
        let planes = (0..5).map(|index| {
            let way = Vec2::from_angle(chance(thing.id, 30 + index) * std::f32::consts::TAU);
            1.0 + chance(thing.id, 40 + index) * 0.2 - at.dot(way) * 0.7
        });
        round = planes.fold(1.0f32, f32::min).max(0.0) * (1.0 - far).min(0.3) / 0.3;
    }
    let grain = fbm(place, plan.cells(6.0), 4, thing.id) * if plan.flat { 0.0 } else { 1.0 };
    let light = 1.0 + swing(thing.id, 3) * 0.35 * plan.variety;
    Some(Spot {
        height: thing.base + thing.reach * (round * 0.75 - sunk + grain * 0.10),
        color: color * light * (1.0 + grain * 0.35 * plan.fine.max(0.4)) * (0.72 + 0.32 * round),
        rough: 0.8,
        ..Spot::default()
    })
}

pub fn dirt(plan: &Plan) -> Canvas {
    let [earth, dry, pebbles] = plan.colors;
    let (seed, part) = (plan.seed, plan.part);
    let mut canvas = Canvas::paint(plan.size, |at| {
        let bend = bent(at, plan.cells(0.5), part * 0.4, seed);
        let clod = ridges(bend, plan.cells(0.8), 5, seed ^ 1);
        let mound = fbm(at, plan.cells(0.35), 5, seed ^ 2);
        let fine = fbm(at, plan.cells(9.0), 4, seed ^ 3);
        let height = mound * 0.9 + (0.55 - clod) * 0.9 + fine * 0.22 * plan.fine.max(0.35);
        let tone = 0.42 + mound * 0.8 + (0.55 - clod) * 0.8 + fine * 0.4 * plan.fine;
        let mut color = earth.lerp(dry, (tone * plan.variety * 1.6).clamp(0.0, 1.0));
        color *= 1.0 + fine * 0.5 * plan.fine.max(0.25) - (clod - 0.5) * 0.4;
        Spot {
            height: height * part * 0.30,
            color,
            rough: 0.96,
            ..Spot::default()
        }
    });
    let sizes: &[(f32, f32)] = if plan.is_real() {
        &[(1.1, 0.35), (3.0, 0.32), (7.0, 0.45)]
    } else {
        &[(1.0, 0.30), (2.2, 0.25)]
    };
    for (turn, (times, share)) in sizes.iter().enumerate() {
        let things = stones(
            plan,
            plan.cells(*times),
            *share,
            0.14,
            0.42,
            20 + turn as u32,
        );
        draw(&mut canvas, &things, |thing, at, below| {
            let mut spot = stone(
                plan,
                thing,
                at,
                pebbles.lerp(earth, chance(thing.id, 5) * 0.6),
                0.12,
            )?;
            spot.height += below.height * 0.6;
            Some(spot)
        });
    }
    canvas
}

pub fn gravel(plan: &Plan) -> Canvas {
    let [one, other, below] = plan.colors;
    let mut canvas = Canvas::paint(plan.size, |at| Spot {
        height: fbm(at, plan.cells(3.0), 3, plan.seed) * plan.part * 0.06 - plan.part * 0.35,
        color: below * (1.0 + fbm(at, plan.cells(8.0), 3, plan.seed) * 0.5),
        rough: 0.95,
        ..Spot::default()
    });
    for (turn, times, share, sunk) in [
        (1, 1.9, 1.0, 0.75),
        (2, 1.25, 1.0, 0.35),
        (3, 0.9, 0.75, 0.05),
    ] {
        let things = stones(plan, plan.cells(times), share, 0.42, 0.72, 30 + turn);
        draw(&mut canvas, &things, |thing, at, _| {
            let color = one.lerp(other, chance(thing.id, 4) * plan.variety * 1.6);
            let warm = swing(thing.id, 6) * 0.08 * plan.variety;
            stone(plan, thing, at, color + Vec3::new(warm, 0.0, -warm), sunk)
        });
    }
    canvas
}

pub fn sand(plan: &Plan) -> Canvas {
    let [sand, light, shade] = plan.colors;
    let (seed, part) = (plan.seed, plan.part);
    let mut canvas = Canvas::paint(plan.size, |at| {
        // Ripples from the wind: a slow rise and a steep fall, that split and join.
        let bend = layers(at, IVec2::new(2, plan.cells(0.35) as i32), 2, 0.4, seed) * 1.5;
        let wave = (at.y * plan.across as f32 + bend).rem_euclid(1.0);
        let hill = if wave < 0.68 {
            smooth(0.0, 0.68, wave)
        } else {
            1.0 - smooth(0.68, 1.0, wave)
        };
        let strong = smooth(-0.55, 0.25, fbm(at, 3, 3, seed ^ 1));
        let grain = fbm(at, plan.cells(28.0), 2, seed ^ 2) * plan.fine;
        let cloud = fbm(at, 3, 5, seed ^ 3);
        let height = hill * strong * 0.17 + fbm(at, 3, 2, seed ^ 3) * 0.30 + grain * 0.02;
        let mut color = shade.lerp(
            sand,
            smooth(0.0, 0.45, hill * strong + 0.2 * (1.0 - strong)),
        );
        color = color.lerp(
            light,
            smooth(0.6, 1.0, hill) * strong * 0.75 + cloud.max(0.0) * plan.variety * 0.5,
        );
        color *= 1.0 + grain * 0.35 + cloud * 0.12;
        Spot {
            height: height * part,
            color,
            rough: 0.93,
            ..Spot::default()
        }
    });
    // Broken shells and small stones, where it is worn.
    let things = stones(plan, plan.cells(1.3), 0.08 + plan.wear * 0.2, 0.08, 0.24, 8);
    draw(&mut canvas, &things, |thing, at, below| {
        let mut spot = stone(
            plan,
            thing,
            at,
            shade.lerp(light, chance(thing.id, 5)) * 0.92,
            0.2,
        )?;
        spot.height += below.height;
        Some(spot)
    });
    canvas
}

pub fn cracked(plan: &Plan) -> Canvas {
    let [earth, dry, deep] = plan.colors;
    let (seed, part) = (plan.seed, plan.part);
    Canvas::paint(plan.size, |at| {
        let bend = plan.bend(at, 2.0, 0.14, 0);
        let plate = in_cells(bend, plan.across, 0.95, seed ^ 1);
        let small = in_cells(bend, plan.cells(2.6), 1.0, seed ^ 2);
        let nibble =
            fbm(at, plan.cells(8.0), 3, seed ^ 3) * part * 0.03 * if plan.flat { 0.0 } else { 1.0 };
        let gap = part * 0.13 * plan.gaps * (0.6 + chance(plate.id, 1) * 0.8);
        let edge = plate.edge - gap + nibble;
        let wall = smooth(-part * 0.02, part * 0.035, edge);
        // Plates curl up at their edges as they dry.
        let curl = (1.0 - smooth(0.0, part * 0.22, edge)) * 0.30;
        let grain = fbm(at, plan.cells(5.0), 5, seed ^ 4);
        let has = smooth(0.35, 0.65, chance(plate.id, 2) + plan.wear * 0.7 - 0.2);
        let split =
            (1.0 - smooth(part * 0.002, part * 0.018, small.edge + nibble * 0.3)) * has * wall;
        let detail = if plan.flat { 0.0 } else { plan.fine.max(0.35) };
        let height = wall * (0.55 + curl + swing(plate.id, 3) * 0.10)
            + grain * 0.10 * detail * wall
            - split * 0.22;
        let mut color = earth.lerp(
            dry,
            (chance(plate.id, 4) * plan.variety + curl * 1.4 + grain * 0.4).clamp(0.0, 1.0),
        );
        color *= 1.0 + grain * 0.45 * detail - split * 0.40;
        color = deep.lerp(color, wall);
        Spot {
            height: height * part * 0.22,
            color,
            rough: 0.92,
            ..Spot::default()
        }
    })
}

pub fn snow(plan: &Plan) -> Canvas {
    let [snow, fresh, shade] = plan.colors;
    let (seed, part) = (plan.seed, plan.part);
    Canvas::paint(plan.size, |at| {
        let bend = bent(at, plan.across, part * 0.3, seed);
        let drift = layers(
            bend,
            IVec2::new(plan.cells(0.6) as i32, plan.cells(1.0) as i32),
            2,
            0.35,
            seed ^ 1,
        );
        let lumps = fbm(bend, plan.cells(3.5), 2, seed ^ 2);
        let crumbs = fbm(at, plan.cells(24.0), 3, seed ^ 3);
        let detail = plan.fine.max(0.25);
        let height = drift * 0.50 + lumps * 0.07 + crumbs * 0.012 * detail;
        // Hollows are bluer, because only the sky lights them.
        let high = smooth(-0.45, 0.45, drift + lumps * 0.5);
        let mut color = shade
            .lerp(snow, 0.25 + high * 0.75)
            .lerp(fresh, smooth(0.55, 1.0, high));
        color *= 1.0 + crumbs * 0.05 * detail;
        // Single flakes that catch the sun.
        let flake = chance(
            crate::noise::hash((at.x * 900.0) as i32, (at.y * 900.0) as i32, seed),
            1,
        );
        let glint = if flake > 0.9965 && plan.is_real() {
            1.0
        } else {
            0.0
        };
        Spot {
            height: height * part * 0.42,
            color: color + glint * 0.06,
            rough: mix(0.72 + lumps * 0.12, 0.12, glint),
            ..Spot::default()
        }
    })
}

pub fn ice(plan: &Plan) -> Canvas {
    let [ice, white, deep] = plan.colors;
    let (seed, part) = (plan.seed, plan.part);
    Canvas::paint(plan.size, |at| {
        let bend = plan.bend(at, 1.5, 0.22, 0);
        let big = in_cells(bend, plan.across, 1.0, seed ^ 1);
        let small = in_cells(plan.bend(at, 3.0, 0.10, 2), plan.cells(2.4), 1.0, seed ^ 3);
        let cloud = fbm(at, plan.cells(0.7), 5, seed ^ 4);
        let frost = fbm(bend, plan.cells(3.0), 5, seed ^ 5);
        // Each piece broke a little differently, so its depth shows another blue.
        let tone = 0.5
            + cloud * 1.1
            + swing(big.id, 1) * 0.35 * plan.variety
            + swing(small.id, 1) * 0.16 * plan.variety;
        let mut color = deep.lerp(ice, tone.clamp(0.0, 1.0));
        let wide = 0.35 + plan.gaps;
        let line = 1.0
            - smooth(
                0.0,
                part * 0.020 * wide * (0.7 + chance(big.id, 2)),
                big.edge,
            );
        let thin = (1.0 - smooth(0.0, part * 0.007 * wide, small.edge))
            * smooth(0.25, 0.6, chance(small.id, 2) + plan.wear * 0.5);
        // White planes go down from the cracks into the ice.
        let plane = (1.0 - smooth(0.0, part * 0.20, big.edge))
            * 0.55
            * smooth(0.2, 0.8, chance(big.id, 3))
            * (0.6 + frost);
        let veil = if plan.flat { 0.0 } else { 1.0 }
            * smooth(0.15, 0.6, frost + plan.wear * 0.35 - 0.05)
            * 0.40;
        let bubble = crate::noise::cell(at, IVec2::splat(plan.cells(9.0) as i32), 1.0, seed ^ 6);
        let is_bubble = chance(bubble.id, 1) < 0.12
            && matches!(plan.look, crate::Look::Realistic | crate::Look::Stylized);
        let radius = 0.05 + chance(bubble.id, 2) * 0.13;
        let ring = if is_bubble {
            smooth(radius * 0.5, radius, bubble.from_middle.length())
                * (1.0 - smooth(radius, radius * 1.12, bubble.from_middle.length()))
        } else {
            0.0
        };
        let bright = (plane + veil + line * 0.9 + thin * 0.55 + ring * 0.4).min(1.0);
        color = color.lerp(white, bright);
        Spot {
            height: part
                * (cloud * 0.05 + swing(big.id, 4) * 0.012 - line * 0.03 - thin * 0.010
                    + frost * 0.010 * plan.fine.max(0.3)),
            color,
            rough: (0.07 + veil * 0.45 + line * 0.35 + thin * 0.2).min(1.0),
            ..Spot::default()
        }
    })
}

pub fn lava(plan: &Plan) -> Canvas {
    let [crust, embers, glow] = plan.colors;
    let (seed, part) = (plan.seed, plan.part);
    // From the edge of the light to its hottest place.
    let hot = (glow + Vec3::new(0.25, 0.42, 0.10)).min(Vec3::ONE);
    Canvas::paint(plan.size, |at| {
        let bend = plan.bend(at, 1.6, 0.30, 0);
        let plate = in_cells(bend, plan.across, 0.95, seed ^ 1);
        let small = in_cells(bend, plan.cells(2.3), 1.0, seed ^ 2);
        let nibble =
            fbm(at, plan.cells(6.0), 4, seed ^ 3) * part * 0.05 * if plan.flat { 0.0 } else { 1.0 };
        let gap = part * (0.05 + 0.22 * plan.gaps) * (0.5 + chance(plate.id, 1) * 0.7);
        let edge = plate.edge - gap * 0.5 + nibble;
        let bank = smooth(-part * 0.01, part * 0.06, edge);
        let folds = ridges(
            bent(at, plan.cells(2.0), part * 0.25, seed ^ 4),
            plan.cells(2.2),
            4,
            seed ^ 5,
        );
        let grain = fbm(at, plan.cells(9.0), 4, seed ^ 6);
        let split = (1.0 - smooth(0.0, part * 0.022, small.edge + nibble * 0.4))
            * smooth(0.45, 0.7, chance(small.id, 1) + plan.wear * 0.5)
            * bank;
        let detail = if plan.flat { 0.0 } else { plan.fine.max(0.4) };
        let height = bank * (0.62 + swing(plate.id, 2) * 0.12)
            + (folds - 0.5) * 0.26 * detail * bank
            + grain * 0.12 * detail * bank
            - split * 0.18;
        let mut color = crust.lerp(
            embers,
            (chance(plate.id, 3) * plan.variety * 0.8 + (folds - 0.4) * 0.6 * detail)
                .clamp(0.0, 1.0),
        );
        color *= 1.0 + grain * 0.5 * detail;
        // It flows in the gaps: bright in the middle, darker at the banks, with skin on it.
        let flow = fbm(bend, plan.cells(2.4), 4, seed ^ 7);
        let heat = (1.0 - bank) * (0.72 + flow * 0.9 + smooth(0.0, gap.max(1e-4), -edge) * 0.35);
        let near = (1.0 - smooth(0.0, part * 0.16, edge)) * bank * 0.30;
        let heat = (heat + split * 0.55).clamp(0.0, 1.2);
        let light = glow.lerp(hot, smooth(0.55, 1.1, heat)) * smooth(0.0, 0.7, heat)
            + glow * Vec3::new(1.0, 0.6, 0.4) * near;
        Spot {
            height: height * part * 0.24,
            color: color.lerp(glow * 0.6, (1.0 - bank).max(split * 0.6)),
            rough: mix(0.92, 0.45, 1.0 - bank),
            glow: light * plan.glow.min(1.0),
            ..Spot::default()
        }
    })
}
