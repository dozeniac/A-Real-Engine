//! What makes a drawing look painted, cut or made of pixels.

use real_engine::glam::{Vec2, Vec3};

use crate::canvas::{blur, rows, Canvas, Spot};
use crate::noise::{hash, smooth, swing};
use crate::recipe::{Look, TextureKind, TextureRecipe};
use crate::Drawn;

pub fn finish(recipe: &TextureRecipe, mut canvas: Canvas) -> Drawn {
    let part = 1.0 / recipe.across as f32;
    match recipe.look {
        Look::Realistic => {}
        Look::Stylized => painted(&mut canvas, part, 1.0),
        Look::LowPoly => {
            if folds(recipe.kind) {
                faces(&mut canvas, recipe);
            }
        }
        Look::PixelArt => {
            painted(&mut canvas, part, 1.0);
            canvas = canvas.shrink(recipe.size as usize);
            lit(&mut canvas);
            few_colors(&mut canvas, 14);
        }
    }
    let shade = shade(&canvas, part);
    if recipe.look == Look::Realistic {
        // A little of the shade belongs into the color: dust in every hollow.
        canvas.each(|_, index, spot| spot.color *= 0.72 + 0.28 * shade[index]);
    }
    canvas.each(|_, _, spot| spot.color = spot.color.clamp(Vec3::ZERO, Vec3::ONE));
    Drawn::of(&canvas, &shade)
}

/// Ambient occlusion: how much of the sky a place sees, from near and from farther away.
fn shade(canvas: &Canvas, part: f32) -> Vec<f32> {
    let heights = canvas.heights();
    let near = blur(&heights, canvas.size, part * 0.03);
    let far = blur(&heights, canvas.size, part * 0.14);
    let each = heights
        .iter()
        .zip(&near)
        .zip(&far)
        .map(|((own, near), far)| {
            let small = ((near - own) / (part * 0.045)).max(0.0);
            let large = ((far - own) / (part * 0.13)).max(0.0);
            (1.0 / (1.0 + small * 0.7 + large * 1.5)).clamp(0.12, 1.0)
        });
    each.collect()
}

/// As if painted by hand: plain areas with crisp borders, light edges, and colored shade.
fn painted(canvas: &mut Canvas, part: f32, strength: f32) {
    let size = canvas.size;
    brush(canvas, ((part * 0.022 * size as f32) as i32).clamp(1, 5));
    let heights = canvas.heights();
    let near = blur(&heights, size, part * 0.035);
    let far = blur(&heights, size, part * 0.16);
    canvas.each(|_, index, spot| {
        let edge = (heights[index] - near[index]) / (part * 0.022);
        let form = (heights[index] - far[index]) / (part * 0.10);
        let light = (edge.max(0.0) * 0.30).min(0.34) + form.clamp(-1.0, 1.0) * 0.13;
        let dark = (-edge).clamp(0.0, 1.4) * 0.20 + (-form).clamp(0.0, 1.5) * 0.16;
        // Light is warmer and shade is cooler, which makes colors richer.
        let warm = Vec3::new(1.10, 1.03, 0.86);
        let cool = Vec3::new(0.52, 0.50, 0.72);
        let mut color = spot.color * (1.0 + light * strength);
        color = color.lerp(color * warm, light.max(0.0) * 1.2);
        color = color.lerp(color * cool, (dark * strength).min(0.85));
        let gray = color.element_sum() / 3.0;
        spot.color = (Vec3::splat(gray) + (color - gray) * 1.14).clamp(Vec3::ZERO, Vec3::ONE);
    });
}

/// Each place takes the mean of the calmest of the four squares around it, which leaves
/// strokes of a brush and keeps borders.
fn brush(canvas: &mut Canvas, radius: i32) {
    let size = canvas.size as i32;
    let colors: Vec<Vec3> = canvas.spots.iter().map(|spot| spot.color).collect();
    let mut painted = colors.clone();
    rows(&mut painted, canvas.size, |y, row| {
        for (x, place) in row.iter_mut().enumerate() {
            let mut best = (f32::MAX, *place);
            for (left, top) in [(-radius, -radius), (0, -radius), (-radius, 0), (0, 0)] {
                let (mut sum, mut squares, mut count) = (Vec3::ZERO, Vec3::ZERO, 0.0);
                for dy in top..=top + radius {
                    let line = (y as i32 + dy).rem_euclid(size) * size;
                    for dx in left..=left + radius {
                        let color = colors[(line + (x as i32 + dx).rem_euclid(size)) as usize];
                        sum += color;
                        squares += color * color;
                        count += 1.0;
                    }
                }
                let mean = sum / count;
                let restless = (squares / count - mean * mean).element_sum();
                if restless < best.0 {
                    best = (restless, mean);
                }
            }
            *place = best.1;
        }
    });
    for (spot, color) in canvas.spots.iter_mut().zip(painted) {
        spot.color = color;
    }
}

/// Whether low poly means folded paper here. The others are cut by themselves.
fn folds(kind: TextureKind) -> bool {
    use TextureKind::*;
    matches!(kind, Dirt | Sand | Snow | Plaster | Concrete | Rock | Bark)
}

/// Makes the picture of triangles, each with one color and one slope.
fn faces(canvas: &mut Canvas, recipe: &TextureRecipe) {
    let across = (recipe.across as i32 * 3).clamp(6, 64);
    let size = canvas.size;
    let read = |at: Vec2| {
        let place = |x: f32| ((x.rem_euclid(1.0) * size as f32) as usize).min(size - 1);
        canvas.spots[place(at.y) * size + place(at.x)]
    };
    // Corners move together with their neighbors on the other side of the picture.
    let corner = |x: i32, y: i32| {
        let id = hash(
            x.rem_euclid(across),
            y.rem_euclid(across),
            recipe.seed ^ 0xface,
        );
        (Vec2::new(x as f32, y as f32) + Vec2::new(swing(id, 1), swing(id, 2)) * 0.36)
            / across as f32
    };
    let mut spots = vec![Spot::default(); size * size];
    rows(&mut spots, size, |line, row| {
        for (column, place) in row.iter_mut().enumerate() {
            let at = (Vec2::new(column as f32, line as f32) + 0.5) / size as f32;
            let home = (at * across as f32).floor().as_ivec2();
            'found: for (dx, dy) in [
                (0, 0),
                (-1, 0),
                (1, 0),
                (0, -1),
                (0, 1),
                (-1, -1),
                (1, 1),
                (1, -1),
                (-1, 1),
            ] {
                let (x, y) = (home.x + dx, home.y + dy);
                let [a, b, c, d] = [
                    corner(x, y),
                    corner(x + 1, y),
                    corner(x + 1, y + 1),
                    corner(x, y + 1),
                ];
                let turned = hash(x.rem_euclid(across), y.rem_euclid(across), recipe.seed) & 1 == 0;
                let two = if turned {
                    [[a, b, c], [a, c, d]]
                } else {
                    [[a, b, d], [b, c, d]]
                };
                for [p, q, r] in two {
                    let whole = (q - p).perp_dot(r - p);
                    let u = (at - p).perp_dot(r - p) / whole;
                    let v = (q - p).perp_dot(at - p) / whole;
                    if u < -1e-4 || v < -1e-4 || u + v > 1.0002 {
                        continue;
                    }
                    let corners = [p, q, r].map(read);
                    let middle = read((p + q + r) / 3.0);
                    let [one, two, three] = corners.map(|corner| corner.height);
                    let slope_u = (two - one) / whole;
                    let slope_v = (three - one) / whole;
                    let dx = slope_u * (r - p).y - slope_v * (q - p).y;
                    let dy = slope_v * (q - p).x - slope_u * (r - p).x;
                    let mean = corners
                        .iter()
                        .fold(middle.color, |sum, corner| sum + corner.color)
                        * 0.25;
                    let light = 1.0 - (dx * 0.5 + dy * 0.8).clamp(-0.9, 0.9) * 0.45;
                    *place = Spot {
                        height: one + (two - one) * u + (three - one) * v,
                        color: mean * light,
                        ..middle
                    };
                    break 'found;
                }
            }
        }
    });
    canvas.spots = spots;
}

/// Pixel art brings its own light, from the top left.
fn lit(canvas: &mut Canvas) {
    let normals = canvas.normals();
    let toward = Vec3::new(-0.45, 0.65, 0.62).normalize();
    canvas.each(|_, index, spot| {
        let light = normals[index].dot(toward) - toward.z;
        spot.color *= 1.0 + (light * 0.55).clamp(-0.35, 0.30);
    });
}

/// Leaves the colors that say the most.
fn few_colors(canvas: &mut Canvas, count: usize) {
    let mut order: Vec<Vec3> = canvas.spots.iter().map(|spot| spot.color).collect();
    order.sort_by(|a, b| a.element_sum().total_cmp(&b.element_sum()));
    let mut middles: Vec<Vec3> = (0..count)
        .map(|at| order[(order.len() - 1) * (2 * at + 1) / (2 * count)])
        .collect();
    let nearest = |color: Vec3, middles: &[Vec3]| {
        let far = |index: &usize| middles[*index].distance_squared(color);
        (0..middles.len())
            .min_by(|a, b| far(a).total_cmp(&far(b)))
            .unwrap_or(0)
    };
    for _ in 0..8 {
        let mut sums = vec![(Vec3::ZERO, 0.0); count];
        for color in &order {
            let sum = &mut sums[nearest(*color, &middles)];
            sum.0 += *color;
            sum.1 += 1.0;
        }
        for (middle, (sum, found)) in middles.iter_mut().zip(sums) {
            if found > 0.0 {
                *middle = sum / found;
            }
        }
    }
    canvas.each(|_, _, spot| {
        spot.color = middles[nearest(spot.color, &middles)];
        // Light that shines comes in steps as well.
        let bright = spot.glow.max_element();
        if bright > 0.0 {
            spot.glow *= (smooth(0.0, 1.0, bright) * 4.0).round() / 4.0 / bright.max(0.01);
        }
    });
}
