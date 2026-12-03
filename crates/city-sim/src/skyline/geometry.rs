//! Points, lots and blocks, and the arithmetic of laying boxes out on them.

use super::GAP_M;
use crate::rng::mix;

pub(super) type Point = [f64; 2];

#[derive(Clone, Copy)]
pub(super) struct Lot {
    pub(super) centre: Point,
    pub(super) along: Point,
    pub(super) half_along: f64,
    pub(super) half_across: f64,
}

impl Lot {
    pub(super) fn square(centre: Point, along: Point, half: f64) -> Self {
        Self {
            centre,
            along,
            half_along: half,
            half_across: half,
        }
    }

    /// Where a point is from the middle of this lot, in metres along and across it.
    pub(super) fn local(&self, point: Point) -> [f64; 2] {
        let offset = [point[0] - self.centre[0], point[1] - self.centre[1]];
        [
            offset[0] * self.along[0] + offset[1] * self.along[1],
            offset[1] * self.along[0] - offset[0] * self.along[1],
        ]
    }

    /// A smaller lot with the same bearing, its centre moved by metres along and across this one.
    pub(super) fn at(&self, along_m: f64, across_m: f64, half_along: f64, half_across: f64) -> Self {
        Self {
            centre: [
                self.centre[0] + self.along[0] * along_m - self.along[1] * across_m,
                self.centre[1] + self.along[1] * along_m + self.along[0] * across_m,
            ],
            along: self.along,
            half_along,
            half_across,
        }
    }
}

/// A block's four corners, with repeatable dice of its own.
pub(super) struct Block {
    pub(super) corners: [Point; 4],
    /// How far the building line stands in from the west, east, north and south, as shares of the block.
    pub(super) inset: [f64; 4],
    pub(super) seed: u32,
    pub(super) index: u32,
}

impl Block {
    /// A repeatable number in 0..1 for one purpose.
    pub(super) fn roll(&self, salt: u32) -> f64 {
        f64::from(self.dice(salt)) / 4_294_967_296.0
    }

    pub(super) fn dice(&self, salt: u32) -> u32 {
        mix(self.seed, self.index, salt)
    }

    /// A point inside the building line, with `s` and `t` running 0..1 across the block.
    pub(super) fn within(&self, s: f64, t: f64) -> Point {
        bilinear(
            &self.corners,
            self.inset[0] + s * (1.0 - self.inset[0] - self.inset[1]),
            self.inset[2] + t * (1.0 - self.inset[2] - self.inset[3]),
        )
    }

    /// The whole block inside its building line.
    pub(super) fn ground(&self) -> [Point; 4] {
        self.patch([0.0, 1.0], [0.0, 1.0])
    }

    /// The corners of a part of the block, in the order the block's own are in.
    pub(super) fn patch(&self, s: [f64; 2], t: [f64; 2]) -> [Point; 4] {
        [
            self.within(s[0], t[0]),
            self.within(s[1], t[0]),
            self.within(s[0], t[1]),
            self.within(s[1], t[1]),
        ]
    }

    /// The largest upright box that fits one lot of a block that is not quite a rectangle.
    pub(super) fn lot(&self, s: [f64; 2], t: [f64; 2]) -> Lot {
        let mid = [f64::midpoint(s[0], s[1]), f64::midpoint(t[0], t[1])];
        let left = self.within(s[0], mid[1]);
        let right = self.within(s[1], mid[1]);
        let near = self.within(mid[0], t[0]);
        let far = self.within(mid[0], t[1]);

        // The lot's own long side is its axis, so sheds and roofs run the length of their plots
        // and a lean in the block costs as little of the lot as it can.
        let wide = [right[0] - left[0], right[1] - left[1]];
        let deep = [far[0] - near[0], far[1] - near[1]];
        let (long, short) = if wide[0].hypot(wide[1]) >= deep[0].hypot(deep[1]) {
            (wide, deep)
        } else {
            (deep, wide)
        };
        let span = long[0].hypot(long[1]);
        let along = [long[0] / span, long[1] / span];
        let across = (short[0] * -along[1] + short[1] * along[0]).abs();
        let skew = (short[0] * along[0] + short[1] * along[1]).abs();

        Lot {
            centre: self.within(mid[0], mid[1]),
            along,
            half_along: ((span - skew) / 2.0 - GAP_M).max(1.0),
            half_across: (across / 2.0 - GAP_M).max(1.0),
        }
    }
}

pub(super) fn push(out: &mut Vec<f32>, lot: &Lot, height: f64, base: f64, style: [f32; 4]) {
    out.extend_from_slice(&[
        lot.centre[0] as f32,
        lot.centre[1] as f32,
        lot.along[0] as f32,
        lot.along[1] as f32,
        lot.half_along as f32,
        lot.half_across as f32,
        height as f32,
        base as f32,
    ]);
    out.extend_from_slice(&style);
}

pub(super) fn pave(out: &mut Vec<f32>, corners: [Point; 4], style: [f32; 4]) {
    out.extend(corners.iter().flatten().map(|&value| value as f32));
    out.extend_from_slice(&style);
}

/// The corner of the block closest to `point`, as a node of the street network.
pub(super) fn nearest(corners: &[Point; 4], nodes: [u16; 4], point: Point) -> u16 {
    let mut best = 0;
    for corner in 1..4 {
        if distance(corners[corner], point) < distance(corners[best], point) {
            best = corner;
        }
    }
    nodes[best]
}

pub(super) fn bilinear(corners: &[Point; 4], s: f64, t: f64) -> Point {
    let mix = |axis: usize| {
        (1.0 - s) * (1.0 - t) * corners[0][axis]
            + s * (1.0 - t) * corners[1][axis]
            + (1.0 - s) * t * corners[2][axis]
            + s * t * corners[3][axis]
    };
    [mix(0), mix(1)]
}

pub(super) fn midpoint(a: Point, b: Point) -> Point {
    [f64::midpoint(a[0], b[0]), f64::midpoint(a[1], b[1])]
}

/// The way from one point to another, a metre long.
pub(super) fn heading(from: Point, to: Point) -> Point {
    let span = distance(from, to);
    [(to[0] - from[0]) / span, (to[1] - from[1]) / span]
}

pub(super) fn distance(a: Point, b: Point) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

/// How far a point is from the nearest part of a straight line between two others.
pub(super) fn from_line(from: Point, to: Point, point: Point) -> f64 {
    let run = [to[0] - from[0], to[1] - from[1]];
    let along = ((point[0] - from[0]) * run[0] + (point[1] - from[1]) * run[1]) / (run[0] * run[0] + run[1] * run[1]);
    let along = along.clamp(0.0, 1.0);
    distance([from[0] + run[0] * along, from[1] + run[1] * along], point)
}

/// A triangle with each side moved in by so many metres: the side from its first corner to its
/// second, then from the second to the third, then from the third back to the first.
pub(super) fn inset(triangle: [Point; 3], by: [f64; 3]) -> [Point; 3] {
    let middle = [
        (triangle[0][0] + triangle[1][0] + triangle[2][0]) / 3.0,
        (triangle[0][1] + triangle[1][1] + triangle[2][1]) / 3.0,
    ];
    // Each side as a point on it once moved, and the way it runs.
    let moved = |side: usize| {
        let (from, to) = (triangle[side], triangle[(side + 1) % 3]);
        let run = heading(from, to);
        let mut inward = [-run[1], run[0]];
        if (middle[0] - from[0]) * inward[0] + (middle[1] - from[1]) * inward[1] < 0.0 {
            inward = [run[1], -run[0]];
        }
        ([from[0] + inward[0] * by[side], from[1] + inward[1] * by[side]], run)
    };
    let meet = |first: usize, second: usize| {
        let ((p, r), (q, s)) = (moved(first), moved(second));
        let along = ((q[0] - p[0]) * s[1] - (q[1] - p[1]) * s[0]) / (r[0] * s[1] - r[1] * s[0]);
        [p[0] + r[0] * along, p[1] + r[1] * along]
    };
    [meet(2, 0), meet(0, 1), meet(1, 2)]
}

/// Whether a point lies inside a triangle.
pub(super) fn inside(triangle: &[Point; 3], point: Point) -> bool {
    let turn =
        |from: Point, to: Point| (to[0] - from[0]) * (point[1] - from[1]) - (to[1] - from[1]) * (point[0] - from[0]);
    let turns = [
        turn(triangle[0], triangle[1]),
        turn(triangle[1], triangle[2]),
        turn(triangle[2], triangle[0]),
    ];
    turns.iter().all(|&turn| turn >= 0.0) || turns.iter().all(|&turn| turn <= 0.0)
}
