//! Finds what a ray meets among many triangles.

use glam::Vec3;

/// So many triangles are not divided further.
const FEW: usize = 4;
const BINS: usize = 12;

#[derive(Clone, Copy, Debug)]
pub struct Triangle {
    pub corner: Vec3,
    pub one: Vec3,
    pub two: Vec3,
}

#[derive(Clone, Copy)]
struct Bounds {
    low: Vec3,
    high: Vec3,
}

impl Bounds {
    const NONE: Self = Self {
        low: Vec3::INFINITY,
        high: Vec3::NEG_INFINITY,
    };

    fn of(triangle: &Triangle) -> Self {
        let corners = [
            triangle.corner,
            triangle.corner + triangle.one,
            triangle.corner + triangle.two,
        ];
        corners.into_iter().fold(Self::NONE, Self::with)
    }

    fn with(self, place: Vec3) -> Self {
        Self {
            low: self.low.min(place),
            high: self.high.max(place),
        }
    }

    fn and(self, other: Self) -> Self {
        Self {
            low: self.low.min(other.low),
            high: self.high.max(other.high),
        }
    }

    fn area(self) -> f32 {
        let size = (self.high - self.low).max(Vec3::ZERO);
        size.x * size.y + size.y * size.z + size.z * size.x
    }

    /// How far away a ray gets in, or nothing if that is farther than `most`.
    fn enter(&self, from: Vec3, over: Vec3, most: f32) -> Option<f32> {
        let (a, b) = ((self.low - from) * over, (self.high - from) * over);
        let near = a.min(b).max_element().max(0.0);
        let far = a.max(b).min_element().min(most);
        (near <= far).then_some(near)
    }
}

struct Node {
    bounds: Bounds,
    /// The first triangle, or the second of two nodes. The first one follows.
    next: u32,
    /// How many triangles, or none if it has nodes.
    count: u32,
}

/// Triangles, sorted into boxes in boxes.
pub struct Boxes {
    nodes: Vec<Node>,
    triangles: Vec<Triangle>,
    /// Their numbers before they were sorted.
    numbers: Vec<u32>,
}

/// What a ray met.
#[derive(Clone, Copy, Debug)]
pub struct Hit {
    pub away: f32,
    pub triangle: u32,
    /// Shares of the second and third corner.
    pub across: f32,
    pub down: f32,
}

impl Boxes {
    pub fn new(triangles: &[Triangle]) -> Self {
        let bounds: Vec<Bounds> = triangles.iter().map(Bounds::of).collect();
        let mut numbers: Vec<u32> = (0..triangles.len() as u32).collect();
        let mut nodes = Vec::with_capacity(triangles.len());
        if !triangles.is_empty() {
            divide(&mut nodes, &bounds, &mut numbers, 0);
        }
        Self {
            nodes,
            triangles: numbers.iter().map(|&at| triangles[at as usize]).collect(),
            numbers,
        }
    }

    /// The nearest triangle on a ray. `counts` can let it through.
    pub fn first(
        &self,
        from: Vec3,
        way: Vec3,
        most: f32,
        counts: impl Fn(&Hit) -> bool,
    ) -> Option<Hit> {
        self.cast(from, way, most, false, counts)
    }

    /// Whether anything is on a ray.
    pub fn any(&self, from: Vec3, way: Vec3, most: f32, counts: impl Fn(&Hit) -> bool) -> bool {
        self.cast(from, way, most, true, counts).is_some()
    }

    fn cast(
        &self,
        from: Vec3,
        way: Vec3,
        mut most: f32,
        any: bool,
        counts: impl Fn(&Hit) -> bool,
    ) -> Option<Hit> {
        // Never zero, which would divide nothing by nothing.
        let over = Vec3::select(way.abs().cmplt(Vec3::splat(1e-9)), Vec3::splat(1e-9), way).recip();
        let mut found = None;
        let mut open = [0u32; 64];
        let mut left = 0;
        self.nodes.first()?.bounds.enter(from, over, most)?;
        let mut here = 0;
        loop {
            let node = &self.nodes[here];
            if node.count > 0 {
                let first = node.next as usize;
                for at in first..first + node.count as usize {
                    let Some(hit) = meet(&self.triangles[at], from, way, most) else {
                        continue;
                    };
                    let hit = Hit {
                        triangle: self.numbers[at],
                        ..hit
                    };
                    if counts(&hit) {
                        most = hit.away;
                        found = Some(hit);
                        if any {
                            return found;
                        }
                    }
                }
            } else {
                let (one, two) = (here + 1, node.next as usize);
                let near = self.nodes[one].bounds.enter(from, over, most);
                let far = self.nodes[two].bounds.enter(from, over, most);
                let next = match (near, far) {
                    (Some(a), Some(b)) => {
                        let (first, second) = if a <= b { (one, two) } else { (two, one) };
                        open[left] = second as u32;
                        left += 1;
                        Some(first)
                    }
                    (Some(_), None) => Some(one),
                    (None, Some(_)) => Some(two),
                    (None, None) => None,
                };
                if let Some(next) = next {
                    here = next;
                    continue;
                }
            }
            loop {
                if left == 0 {
                    return found;
                }
                left -= 1;
                here = open[left] as usize;
                // Something nearer may have been found since.
                if self.nodes[here].bounds.enter(from, over, most).is_some() {
                    break;
                }
            }
        }
    }
}

/// "Fast, Minimum Storage Ray/Triangle Intersection" by Möller and Trumbore.
fn meet(triangle: &Triangle, from: Vec3, way: Vec3, most: f32) -> Option<Hit> {
    let side = way.cross(triangle.two);
    let flat = triangle.one.dot(side);
    if flat == 0.0 {
        return None;
    }
    let over = 1.0 / flat;
    let apart = from - triangle.corner;
    let across = apart.dot(side) * over;
    let turned = apart.cross(triangle.one);
    let down = way.dot(turned) * over;
    let away = triangle.two.dot(turned) * over;
    let inside = across >= 0.0 && down >= 0.0 && across + down <= 1.0;
    (inside && away > 0.0 && away < most).then_some(Hit {
        away,
        triangle: 0,
        across,
        down,
    })
}

/// Halves are only divided at even counts from here on, which keeps the way down
/// shorter than what `cast` can remember.
const DEEP: usize = 30;

fn divide(nodes: &mut Vec<Node>, bounds: &[Bounds], numbers: &mut [u32], first: u32) {
    divide_at(nodes, bounds, numbers, first, 0);
}

fn divide_at(
    nodes: &mut Vec<Node>,
    bounds: &[Bounds],
    numbers: &mut [u32],
    first: u32,
    deep: usize,
) {
    let all = |numbers: &[u32]| {
        numbers
            .iter()
            .fold(Bounds::NONE, |all, &at| all.and(bounds[at as usize]))
    };
    let here = nodes.len();
    nodes.push(Node {
        bounds: all(numbers),
        next: first,
        count: numbers.len() as u32,
    });
    if numbers.len() <= FEW {
        return;
    }
    let middle = |at: u32| (bounds[at as usize].low + bounds[at as usize].high) * 0.5;
    let spread = numbers
        .iter()
        .fold(Bounds::NONE, |all, &at| all.with(middle(at)));
    let wide = spread.high - spread.low;
    let axis = (0..3)
        .max_by(|&a, &b| wide[a].total_cmp(&wide[b]))
        .unwrap_or(0);
    let mut half = numbers.len() / 2;
    let by_place = |a: &u32, b: &u32| middle(*a)[axis].total_cmp(&middle(*b)[axis]);
    if deep >= DEEP || wide[axis] <= 1e-6 {
        numbers.select_nth_unstable_by(half, by_place);
    } else {
        let scale = BINS as f32 / wide[axis];
        let bin =
            |at: u32| (((middle(at)[axis] - spread.low[axis]) * scale) as usize).min(BINS - 1);
        let mut bins = [(Bounds::NONE, 0usize); BINS];
        for &at in numbers.iter() {
            let bin = &mut bins[bin(at)];
            *bin = (bin.0.and(bounds[at as usize]), bin.1 + 1);
        }
        let join = |bins: &[(Bounds, usize)]| {
            let sum = bins.iter().fold((Bounds::NONE, 0), |all, bin| {
                (all.0.and(bin.0), all.1 + bin.1)
            });
            if sum.1 == 0 {
                0.0
            } else {
                sum.0.area() * sum.1 as f32
            }
        };
        let cost = |cut: usize| join(&bins[..cut]) + join(&bins[cut..]);
        let cut = (1..BINS)
            .min_by(|&a, &b| cost(a).total_cmp(&cost(b)))
            .unwrap_or(1);
        let mut low = 0;
        for at in 0..numbers.len() {
            if bin(numbers[at]) < cut {
                numbers.swap(at, low);
                low += 1;
            }
        }
        if low == 0 || low == numbers.len() {
            numbers.select_nth_unstable_by(half, by_place);
        } else {
            half = low;
        }
    }
    let (one, two) = numbers.split_at_mut(half);
    divide_at(nodes, bounds, one, first, deep + 1);
    nodes[here].count = 0;
    nodes[here].next = nodes.len() as u32;
    divide_at(nodes, bounds, two, first + half as u32, deep + 1);
}
