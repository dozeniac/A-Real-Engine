//! The picture while it is drawn.

use real_engine::glam::{Vec2, Vec3};

/// One place of a texture.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Spot {
    /// In widths of the picture.
    pub height: f32,
    /// As in image files, from 0 to 1.
    pub color: Vec3,
    pub rough: f32,
    pub metal: f32,
    pub glow: Vec3,
}

impl Default for Spot {
    fn default() -> Self {
        Self {
            height: 0.0,
            color: Vec3::splat(0.5),
            rough: 0.8,
            metal: 0.0,
            glow: Vec3::ZERO,
        }
    }
}

impl Spot {
    pub fn toward(self, other: Self, t: f32) -> Self {
        Self {
            height: self.height + (other.height - self.height) * t,
            color: self.color.lerp(other.color, t),
            rough: self.rough + (other.rough - self.rough) * t,
            metal: self.metal + (other.metal - self.metal) * t,
            glow: self.glow.lerp(other.glow, t),
        }
    }
}

pub struct Canvas {
    pub size: usize,
    pub spots: Vec<Spot>,
}

/// Fills rows on all processors. `row` gets the number of a row and its places.
pub fn rows<T: Send>(all: &mut [T], wide: usize, row: impl Fn(usize, &mut [T]) + Sync) {
    let high = all.len() / wide;
    let workers = std::thread::available_parallelism().map_or(1, |count| count.get().min(high));
    let next = std::sync::Mutex::new(all.chunks_mut(wide).enumerate());
    let work = || loop {
        let Some((y, places)) = next.lock().ok().and_then(|mut rows| rows.next()) else {
            return;
        };
        row(y, places);
    };
    if workers < 2 || cfg!(target_arch = "wasm32") {
        return work();
    }
    std::thread::scope(|scope| {
        for _ in 0..workers {
            scope.spawn(work);
        }
    });
}

impl Canvas {
    pub fn paint(size: usize, spot: impl Fn(Vec2) -> Spot + Sync) -> Self {
        let mut spots = vec![Spot::default(); size * size];
        rows(&mut spots, size, |y, row| {
            for (x, place) in row.iter_mut().enumerate() {
                *place = spot((Vec2::new(x as f32, y as f32) + 0.5) / size as f32);
            }
        });
        Self { size, spots }
    }

    /// Changes every place on its own.
    pub fn each(&mut self, change: impl Fn(Vec2, usize, &mut Spot) + Sync) {
        let size = self.size;
        rows(&mut self.spots, size, |y, row| {
            for (x, spot) in row.iter_mut().enumerate() {
                let at = (Vec2::new(x as f32, y as f32) + 0.5) / size as f32;
                change(at, y * size + x, spot);
            }
        });
    }

    pub fn heights(&self) -> Vec<f32> {
        self.spots.iter().map(|spot| spot.height).collect()
    }

    /// Where the surface faces, with y pointing up in the picture.
    pub fn normals(&self) -> Vec<Vec3> {
        let size = self.size;
        let height = |x: usize, y: usize| self.spots[(y % size) * size + x % size].height;
        let mut all = vec![Vec3::Z; size * size];
        rows(&mut all, size, |y, row| {
            for (x, normal) in row.iter_mut().enumerate() {
                let wide = size as f32 * 0.5;
                let dx = (height(x + 1, y) - height(x + size - 1, y)) * wide;
                let dy = (height(x, y + 1) - height(x, y + size - 1)) * wide;
                *normal = Vec3::new(-dx, dy, 1.0).normalize();
            }
        });
        all
    }

    pub fn shrink(&self, size: usize) -> Self {
        let step = self.size / size;
        let mut spots = Vec::with_capacity(size * size);
        for y in 0..size {
            for x in 0..size {
                let mut sum = Spot {
                    height: 0.0,
                    color: Vec3::ZERO,
                    rough: 0.0,
                    metal: 0.0,
                    glow: Vec3::ZERO,
                };
                for dy in 0..step {
                    for dx in 0..step {
                        let one = self.spots[(y * step + dy) * self.size + x * step + dx];
                        sum.height += one.height;
                        sum.color += one.color;
                        sum.rough += one.rough;
                        sum.metal += one.metal;
                        sum.glow += one.glow;
                    }
                }
                let share = 1.0 / (step * step) as f32;
                sum.height *= share;
                sum.color *= share;
                sum.rough *= share;
                sum.metal *= share;
                sum.glow *= share;
                spots.push(sum);
            }
        }
        Self { size, spots }
    }
}

/// Mixes every place with those around it, across the edges as well. `reach` is in
/// widths of the picture.
pub fn blur(from: &[f32], size: usize, reach: f32) -> Vec<f32> {
    let radius = ((reach * size as f32) as usize).clamp(1, size / 2 - 1);
    let across = |from: &[f32]| {
        let mut to = vec![0.0; from.len()];
        // Twice, which makes a soft hill of a hard box. Turned, so that the next round goes down.
        rows(&mut to, size, |y, row| {
            let line = &from[y * size..(y + 1) * size];
            let once = slide(line, radius);
            row.copy_from_slice(&slide(&once, radius));
        });
        let mut turned = vec![0.0; from.len()];
        rows(&mut turned, size, |y, row| {
            for (x, place) in row.iter_mut().enumerate() {
                *place = to[x * size + y];
            }
        });
        turned
    };
    across(&across(from))
}

fn slide(line: &[f32], radius: usize) -> Vec<f32> {
    let size = line.len();
    let mut sum: f64 = (0..2 * radius + 1)
        .map(|at| line[(at + size - radius) % size] as f64)
        .sum();
    let share = 1.0 / (2 * radius + 1) as f64;
    (0..size)
        .map(|at| {
            let mean = (sum * share) as f32;
            sum += line[(at + radius + 1) % size] as f64;
            sum -= line[(at + size - radius) % size] as f64;
            mean
        })
        .collect()
}
