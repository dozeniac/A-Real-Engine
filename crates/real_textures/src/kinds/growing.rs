use real_engine::glam::{Vec2, Vec3};

use super::Plan;
use crate::canvas::{Canvas, Spot};
use crate::noise::{chance, fbm, mix, smooth, swing};
use crate::scatter::{any_way, draw, spread, Thing};

fn earth(plan: &Plan, low: f32) -> Canvas {
    Canvas::paint(plan.size, |at| {
        let lumps = fbm(at, plan.cells(1.0), 5, plan.seed ^ 1);
        Spot {
            height: plan.part * (lumps * 0.15 - low),
            color: plan.colors[2] * (0.85 + lumps * 0.5),
            rough: 0.96,
            ..Spot::default()
        }
    })
}

pub fn grass(plan: &Plan) -> Canvas {
    let [blade, tip, _] = plan.colors;
    let part = plan.part;
    let mut canvas = earth(plan, 0.2);
    // Drawn grass has fewer and wider blades.
    let (times, wide, long) = match plan.look {
        crate::Look::Realistic => (4.6, 0.055, 1.05),
        crate::Look::Stylized => (2.6, 0.12, 1.0),
        _ => (1.6, 0.24, 1.15),
    };
    for layer in 0..3 {
        let lift = layer as f32 / 2.0;
        let count = plan.cells(times * (1.0 - 0.18 * layer as f32));
        let things = spread(count, plan.seed ^ (layer + 7), |id, at| {
            // Tufts lean the same way, and there is more of it in some places.
            let thick = fbm(at, plan.cells(0.4), 3, plan.seed ^ 2);
            if chance(id, 1) > 0.95 + thick - lift * 0.25 - plan.wear * 0.25 * (1.0 - lift * 0.5) {
                return None;
            }
            let lean = fbm(at, plan.cells(0.3), 2, plan.seed ^ 3) * 9.0;
            let way = Vec2::from_angle(lean + swing(id, 2) * 1.5);
            Some(Thing {
                id,
                at,
                reach: part * long * (0.55 + chance(id, 3) * 0.45),
                turned: way,
                base: part * (lift * 0.42 + chance(id, 4) * 0.12 + thick * 0.2),
            })
        });
        draw(&mut canvas, &things, |thing, at, _| {
            let id = thing.id;
            // From the root at -1 to the tip at 1, bent to one side.
            let along = (at.x + 1.0) * 0.5;
            let bow = swing(id, 5) * 0.34;
            let side = at.y - bow * (along * along - 0.35);
            let half = wide
                * (0.7 + chance(id, 6) * 0.6)
                * (1.0 - along).powf(0.55)
                * smooth(-0.05, 0.12, along);
            if side.abs() >= half || half < 1e-4 {
                return None;
            }
            let across = side / half;
            // A fold along the middle: one side is brighter.
            let fold = if plan.flat {
                across.signum() * 0.5
            } else {
                across
            };
            let rise = (along * 2.2).min(1.0) - (along - 0.55).max(0.0) * 0.8;
            let tone = chance(id, 7) * plan.variety;
            let cloud = fbm(thing.at, plan.cells(0.35), 3, plan.seed ^ 4) * plan.variety;
            let mut color = blade.lerp(
                tip,
                (tone * 0.75 + along * 0.42 + cloud - 0.08).clamp(0.0, 1.0),
            );
            color *= mix(0.42, 1.0, smooth(0.0, 0.55, along))
                * (0.80 + lift * 0.24)
                * (1.0 + fold * 0.10);
            if chance(id, 8) < plan.wear * 0.16 {
                color = color.lerp(Vec3::new(0.76, 0.66, 0.36), 0.7);
            }
            Some(Spot {
                height: thing.base + part * (rise * 0.38 - across.abs() * wide * 0.55),
                color,
                rough: 0.62,
                ..Spot::default()
            })
        });
    }
    canvas
}

/// A leaf with a point: how far inside a place is, and how far along.
fn leaf(at: Vec2, slim: f32) -> Option<(f32, f32)> {
    let along = (at.x + 1.0) * 0.5;
    let half =
        (along * std::f32::consts::PI).sin().max(0.0).powf(0.8) * slim * (1.15 - along * 0.35);
    let across = at.y.abs() / half.max(1e-4);
    (across < 1.0).then_some((1.0 - across, along))
}

pub fn clover(plan: &Plan) -> Canvas {
    let [leaves, young, _] = plan.colors;
    let part = plan.part;
    let mut canvas = earth(plan, 0.25);
    let layers = 4;
    for layer in 0..layers {
        let lift = layer as f32 / (layers - 1) as f32;
        let things = spread(
            plan.cells(1.45 - lift * 0.40),
            plan.seed ^ (layer + 40),
            |id, at| {
                (chance(id, 1) < 0.95 - lift * 0.25).then(|| Thing {
                    id,
                    at,
                    reach: part * (0.52 + chance(id, 2) * 0.26),
                    turned: any_way(id),
                    base: part * (lift * 0.30 + chance(id, 3) * 0.06),
                })
            },
        );
        draw(&mut canvas, &things, |thing, at, _| {
            let id = thing.id;
            // Three leaves around the middle, each shaped like a heart.
            let count = if chance(id, 9) < 0.02 { 4.0 } else { 3.0 };
            let turn = std::f32::consts::TAU / count;
            let way = at.to_angle();
            let which = (way / turn).round();
            let own = Vec2::from_angle(way - which * turn) * at.length();
            let from = own - Vec2::new(0.53, 0.0);
            let lobe = Vec2::new(from.x - 0.10, own.y.abs() - 0.17);
            let far = (lobe.length() / 0.29).min(Vec2::new(from.x + 0.13, own.y).length() / 0.27);
            // Pointed toward the middle.
            let wedge = own.y.abs() / (own.x * 0.62).max(1e-4);
            let far = if own.x < 0.42 {
                far.min(wedge.max(0.3))
            } else {
                far
            };
            if far >= 1.0 || own.x < 0.02 {
                return None;
            }
            let round = (1.0 - far * far).sqrt();
            let fold = own.y.abs();
            let vein = 1.0 - smooth(0.0, 0.035, fold);
            let mark = 1.0 - smooth(0.02, 0.09, (own.length() - 0.44).abs());
            let mut color = leaves.lerp(
                young,
                (chance(id, 4) * plan.variety * 1.2 + lift * 0.25).min(1.0),
            );
            color *= (0.52 + lift * 0.46)
                * (0.80 + round * 0.24)
                * (1.0 + swing(id, 10 + which.rem_euclid(count) as u32) * 0.10);
            if !plan.flat {
                color = color.lerp(young * 1.12, mark * 0.38 + vein * 0.22);
            }
            let lean = swing(id, 20 + which.rem_euclid(count) as u32);
            Some(Spot {
                height: thing.base
                    + part
                        * (round * 0.09 + fold * 0.16 + own.length() * 0.05 + lean * own.y * 0.16),
                color,
                rough: 0.55,
                ..Spot::default()
            })
        });
    }
    canvas
}

pub fn leaves(plan: &Plan) -> Canvas {
    let [one, other, _] = plan.colors;
    let part = plan.part;
    let mut canvas = earth(plan, 0.3);
    let layers = 4;
    for layer in 0..layers {
        let lift = layer as f32 / (layers - 1) as f32;
        let things = spread(
            plan.cells(1.5 - lift * 0.45),
            plan.seed ^ (layer + 50),
            |id, at| {
                (chance(id, 1) < 0.95 - lift * 0.40).then(|| Thing {
                    id,
                    at,
                    reach: part * (0.42 + chance(id, 2) * 0.32),
                    turned: any_way(id),
                    base: part * (lift * 0.26 + chance(id, 3) * 0.07),
                })
            },
        );
        draw(&mut canvas, &things, |thing, at, _| {
            let id = thing.id;
            let bow = swing(id, 5) * 0.16;
            let bowed = Vec2::new(at.x, at.y - bow * (1.0 - at.x * at.x));
            let stalk = bowed.y.abs() < 0.022 && at.x < -0.72;
            let shape = Vec2::new((bowed.x + 0.14) / 0.86, bowed.y);
            // Teeth along the edge.
            let teeth = 1.0
                - 0.09
                    * ((shape.x * 26.0).fract() - 0.5).abs()
                    * if plan.is_real() { 2.0 } else { 0.0 };
            let found = leaf(
                Vec2::new(shape.x, shape.y / teeth),
                0.46 + chance(id, 6) * 0.14,
            );
            if found.is_none() && !stalk {
                return None;
            }
            let (inside, along) = found.unwrap_or((0.4, 0.0));
            let veins = ((along * 7.0 - bowed.y.abs() * 5.5).fract() - 0.5).abs() * 2.0;
            let vein = smooth(0.84, 1.0, veins) * 0.55 + 1.0 - smooth(0.0, 0.035, bowed.y.abs());
            let place = thing.at + at * thing.reach;
            let blotch = fbm(place, plan.cells(4.0), 4, id) * if plan.flat { 0.0 } else { 1.0 };
            let mut color = one.lerp(
                other,
                (chance(id, 4) * plan.variety * 1.7 + blotch * 0.5).clamp(0.0, 1.0),
            );
            color *= 1.0 + swing(id, 7) * 0.4 * plan.variety;
            // Edges dry first.
            let brown = smooth(0.35, 0.0, inside + blotch * 0.5) * (0.25 + plan.wear * 0.7);
            color = color.lerp(color * Vec3::new(0.55, 0.42, 0.36), brown);
            color *= (0.56 + lift * 0.44)
                * (1.0
                    + (vein.min(1.0) * 0.16 + bowed.y.signum() * 0.06)
                        * if plan.flat { 0.4 } else { 1.0 });
            let curl = swing(id, 8);
            Some(Spot {
                height: thing.base
                    + part
                        * ((1.0 - inside) * curl * 0.07
                            + bowed.y.abs() * 0.12
                            + at.x * swing(id, 9) * 0.08
                            - vein.min(1.0) * 0.008
                            + 0.04),
                color,
                rough: 0.7,
                ..Spot::default()
            })
        });
    }
    canvas
}
