//! What lies on top: moss, snow, dirt, sand, water and plaster.

use real_engine::glam::{IVec2, Vec3};

use crate::canvas::{blur, Canvas, Spot};
use crate::noise::{bent, cell, chance, fbm, layers, smooth};
use crate::recipe::{Cover, Look, TextureRecipe};

pub fn lay(recipe: &TextureRecipe, canvas: &mut Canvas) {
    let amount = recipe.cover_amount;
    if recipe.cover == Cover::None || amount <= 0.0 {
        return;
    }
    let color = recipe.cover_color.unwrap_or(recipe.cover.color());
    let seed = recipe.seed ^ 0xc0c0;
    let part = 1.0 / recipe.across as f32;
    let size = canvas.size;
    let heights = canvas.heights();
    let around = blur(&heights, size, part * 0.30);
    let mut sorted = heights.clone();
    sorted.sort_unstable_by(f32::total_cmp);
    let at_share = |share: f32| sorted[((sorted.len() - 1) as f32 * share) as usize];
    let (low, high) = (at_share(0.02), at_share(0.98));
    let span = (high - low).max(part * 0.04);
    let times = |x: f32| ((recipe.across as f32 * x).round() as u32).clamp(1, 256);
    let fine = match recipe.look {
        Look::Realistic => 1.0,
        Look::Stylized => 0.5,
        _ => 0.0,
    };
    let level = low + span * amount * 0.95;
    let cover = recipe.cover;
    canvas.each(|at, index, spot| {
        // How low a place lies next to what is around it, about -1 to 1.
        let hollow = ((around[index] - heights[index]) / span * 2.2).clamp(-1.0, 1.0);
        let cloud = fbm(at, times(0.6), 5, seed);
        let ragged = fbm(at, times(5.0), 4, seed ^ 1);
        *spot = match cover {
            Cover::None => *spot,
            Cover::Water => {
                let ripple = fbm(at, times(1.5), 3, seed ^ 2) * part * 0.002;
                let deep = (level - spot.height) / span;
                let wet = smooth(-0.16, 0.0, deep);
                let mut under = *spot;
                under.color *= 1.0 - wet * 0.38;
                under.rough += (0.35 - under.rough) * wet * 0.7;
                if deep <= 0.0 {
                    under
                } else {
                    let clear = (-deep * 3.2).exp();
                    Spot {
                        height: level + ripple,
                        color: color.lerp(under.color, clear * 0.85),
                        rough: 0.04,
                        glow: under.glow * clear,
                        ..Spot::default()
                    }
                }
            }
            Cover::Plaster => {
                // It breaks off in pieces with sharp edges.
                let bend = bent(at, times(1.2), part * 0.6, seed);
                let piece = cell(bend, IVec2::splat(times(2.2) as i32), 1.0, seed ^ 3);
                let border = cloud * 1.5 + (chance(piece.id, 1) - 0.5) * 0.30 + ragged * 0.12;
                let inside = border + (amount * 2.0 - 1.0) * 0.85;
                let on = smooth(0.0, 0.018, inside);
                let strokes = layers(
                    bend,
                    IVec2::new(times(2.0) as i32, times(6.0) as i32),
                    4,
                    0.5,
                    seed ^ 4,
                );
                let crack = (1.0 - smooth(0.0, 0.035, piece.border))
                    * smooth(0.55, 0.1, inside)
                    * recipe.wear.sqrt();
                let grain = fbm(at, times(20.0), 3, seed ^ 5) * fine;
                let edge = 1.0 - smooth(0.0, 0.09, inside);
                let shine = 1.0 + cloud * 0.18 + strokes * 0.14 + grain * 0.16 + edge * 0.10;
                let thick = part * 0.050;
                let plaster = Spot {
                    height: high + thick + part * (strokes * 0.020 + grain * 0.004 - crack * 0.03),
                    color: color * shine * (1.0 - crack * 0.5),
                    rough: 0.92,
                    ..Spot::default()
                };
                // The wall is darker right below the edge.
                let shadow = smooth(-0.10, 0.0, inside) * (1.0 - on);
                spot.color *= 1.0 - shadow * 0.45;
                spot.toward(plaster, on)
            }
            Cover::Moss => {
                let grows =
                    hollow * 0.62 + cloud * 1.5 + ragged * 0.45 + (amount * 2.0 - 1.0) * 1.05;
                let on = smooth(0.0, 0.16, grows);
                let tuft = fbm(at, times(14.0), 4, seed ^ 6);
                let cushion = fbm(at, times(4.0), 3, seed ^ 7);
                let light = 0.78
                    + tuft * 0.75 * fine.max(0.35)
                    + cushion * 0.55
                    + smooth(0.0, 0.7, grows) * 0.22;
                let yellow = Vec3::new(1.14, 1.05, 0.74);
                let green = color.lerp(color * yellow, smooth(-0.1, 0.5, cushion + cloud));
                let thick = part * 0.10 * smooth(0.0, 0.8, grows);
                let moss = Spot {
                    height: spot.height
                        + thick
                        + part * (tuft * 0.035 * fine.max(0.35) + cushion * 0.03),
                    color: green * light,
                    rough: 0.96,
                    ..Spot::default()
                };
                spot.toward(moss, on)
            }
            Cover::Snow | Cover::Sand | Cover::Dirt => {
                // Snow lies on what is high, the others gather where it is low.
                let side = if cover == Cover::Snow { -0.55 } else { 0.85 };
                let rises =
                    hollow * side + cloud * 1.3 + ragged * 0.12 + (amount * 2.0 - 1.0) * 1.2;
                let on = smooth(0.0, 0.10, rises);
                let soft = fbm(at, times(1.6), 4, seed ^ 8);
                let grain = fbm(at, times(24.0), 3, seed ^ 9) * fine;
                let (speck, thick) = match cover {
                    Cover::Snow => (0.05, 0.12),
                    Cover::Sand => (0.34, 0.05),
                    _ => (0.55, 0.05),
                };
                // Thick covers hide what is below them.
                let hides = smooth(0.0, 0.9, rises);
                let base = spot.height
                    + (around[index] - heights[index]) * recipe.relief.min(1.0) * hides * 0.8;
                let laid = Spot {
                    height: base
                        + part * (thick * smooth(0.0, 0.7, rises) + soft * 0.035 + grain * 0.008),
                    color: color * (1.0 + soft * 0.14 + grain * speck - (1.0 - hides) * 0.06),
                    rough: if cover == Cover::Snow { 0.7 } else { 0.96 },
                    ..Spot::default()
                };
                let mut under = *spot;
                under.glow *= 1.0 - on;
                under.toward(laid, on)
            }
        };
    });
}
