use crate::geometry::{Box2D, Polygon};
use super::Region;

/// Fundamental 2D Planar Boolean Operators.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BooleanOp {
    /// Intersection: (A AND B) - Area common to both regions.
    And,
    /// Union: (A OR B) - Combined area of both regions.
    Or,
    /// Difference: (A NOT B) - Area of A outside B.
    Not,
    /// Symmetric Difference: (A XOR B) - Area in A or B, but not both.
    Xor,
}

/// 1D Interval representation [x0, x1] along a scanline.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Interval {
    x0: i64,
    x1: i64,
}

impl Interval {
    #[inline]
    fn new(x0: i64, x1: i64) -> Self {
        Self {
            x0: x0.min(x1),
            x1: x0.max(x1),
        }
    }
}

/// Exact Scanline Plane-Sweep Boolean Engine for VLSI Layout Regions.
pub struct ScanlineBooleanEngine;

impl ScanlineBooleanEngine {
    /// Computes Boolean operation (AND, OR, NOT, XOR) between two Box2D shapes.
    pub fn box_op(a: &Box2D, b: &Box2D, op: BooleanOp) -> Vec<Box2D> {
        match op {
            BooleanOp::And => {
                if let Some(inter) = Self::box_intersection(a, b) {
                    vec![inter]
                } else {
                    Vec::new()
                }
            }
            BooleanOp::Or => {
                if !a.intersects(b) {
                    vec![*a, *b]
                } else {
                    // Decomposition into non-overlapping boxes: A + (B NOT A)
                    let mut res = vec![*a];
                    res.extend(Self::box_difference(b, a));
                    res
                }
            }
            BooleanOp::Not => Self::box_difference(a, b),
            BooleanOp::Xor => {
                let mut res = Self::box_difference(a, b);
                res.extend(Self::box_difference(b, a));
                res
            }
        }
    }

    /// Exact rectangle intersection.
    #[inline]
    pub fn box_intersection(a: &Box2D, b: &Box2D) -> Option<Box2D> {
        let x0 = a.min.x.max(b.min.x);
        let y0 = a.min.y.max(b.min.y);
        let x1 = a.max.x.min(b.max.x);
        let y1 = a.max.y.min(b.max.y);

        if x1 > x0 && y1 > y0 {
            Some(Box2D::from_coords(x0, y0, x1, y1))
        } else {
            None
        }
    }

    /// Slices rectangle `a` by subtracting rectangle `b`, returning up to 4 non-overlapping boxes.
    pub fn box_difference(a: &Box2D, b: &Box2D) -> Vec<Box2D> {
        if !a.intersects(b) {
            return vec![*a];
        }

        let mut pieces = Vec::with_capacity(4);

        // Top piece
        if a.max.y > b.max.y {
            let y_bot = a.min.y.max(b.max.y);
            pieces.push(Box2D::from_coords(a.min.x, y_bot, a.max.x, a.max.y));
        }

        // Bottom piece
        if a.min.y < b.min.y {
            let y_top = a.max.y.min(b.min.y);
            pieces.push(Box2D::from_coords(a.min.x, a.min.y, a.max.x, y_top));
        }

        let mid_y0 = a.min.y.max(b.min.y);
        let mid_y1 = a.max.y.min(b.max.y);

        if mid_y1 > mid_y0 {
            // Left piece
            if a.min.x < b.min.x {
                let x_right = a.max.x.min(b.min.x);
                pieces.push(Box2D::from_coords(a.min.x, mid_y0, x_right, mid_y1));
            }

            // Right piece
            if a.max.x > b.max.x {
                let x_left = a.min.x.max(b.max.x);
                pieces.push(Box2D::from_coords(x_left, mid_y0, a.max.x, mid_y1));
            }
        }

        pieces
    }

    /// Executes scanline boolean operation between two arbitrary regions.
    /// Operates via horizontal sweep-line band decomposition.
    pub fn region_op(reg_a: &Region, reg_b: &Region, op: BooleanOp) -> Region {
        let mut y_coords = Vec::new();

        // Collect all Y coordinates from polygons in A and B
        for poly in &reg_a.polygons {
            for v in &poly.vertices {
                y_coords.push(v.y);
            }
        }
        for poly in &reg_b.polygons {
            for v in &poly.vertices {
                y_coords.push(v.y);
            }
        }

        y_coords.sort_unstable();
        y_coords.dedup();

        if y_coords.len() < 2 {
            return Region::new();
        }

        let mut result_boxes = Vec::new();

        // Process horizontal slabs between adjacent Y-coordinates
        for w in y_coords.windows(2) {
            let y0 = w[0];
            let y1 = w[1];
            if y1 <= y0 {
                continue;
            }
            let y_mid = (y0 + y1) / 2;

            let intervals_a = Self::extract_band_intervals(&reg_a.polygons, y0, y1, y_mid);
            let intervals_b = Self::extract_band_intervals(&reg_b.polygons, y0, y1, y_mid);

            let merged_intervals = Self::boolean_1d_intervals(&intervals_a, &intervals_b, op);

            for iv in merged_intervals {
                if iv.x1 > iv.x0 {
                    result_boxes.push(Box2D::from_coords(iv.x0, y0, iv.x1, y1));
                }
            }
        }

        // Merge vertically adjacent boxes with identical X spans
        let merged_boxes = Self::merge_vertical_boxes(result_boxes);

        let mut out_region = Region::new();
        for b in merged_boxes {
            out_region.insert_box(&b);
        }

        out_region
    }

    /// Extracts active horizontal intervals [x0, x1] within a horizontal band [y0, y1].
    fn extract_band_intervals(polys: &[Polygon], _y0: i64, _y1: i64, y_mid: i64) -> Vec<Interval> {
        let mut raw_intervals = Vec::new();

        for p in polys {
            let bbox = p.bbox();
            if bbox.min.y >= y_mid || bbox.max.y <= y_mid {
                continue;
            }

            // Find all edge intersections with horizontal line y = y_mid
            let mut x_inters = Vec::new();
            let n = p.vertices.len();
            for i in 0..n {
                let p1 = p.vertices[i];
                let p2 = p.vertices[(i + 1) % n];

                if (p1.y <= y_mid && p2.y > y_mid) || (p2.y <= y_mid && p1.y > y_mid) {
                    let dy = (p2.y - p1.y) as f64;
                    let dx = (p2.x - p1.x) as f64;
                    let x_inter = p1.x as f64 + (y_mid - p1.y) as f64 * (dx / dy);
                    x_inters.push(x_inter.round() as i64);
                }
            }

            x_inters.sort_unstable();
            for pair in x_inters.chunks_exact(2) {
                if pair[1] > pair[0] {
                    raw_intervals.push(Interval::new(pair[0], pair[1]));
                }
            }
        }

        Self::flatten_intervals(raw_intervals)
    }

    /// Merges overlapping or adjacent 1D intervals.
    fn flatten_intervals(mut intervals: Vec<Interval>) -> Vec<Interval> {
        if intervals.is_empty() {
            return Vec::new();
        }
        intervals.sort_by_key(|iv| (iv.x0, iv.x1));

        let mut merged = Vec::with_capacity(intervals.len());
        let mut curr = intervals[0];

        for iv in &intervals[1..] {
            if iv.x0 <= curr.x1 {
                curr.x1 = curr.x1.max(iv.x1);
            } else {
                merged.push(curr);
                curr = *iv;
            }
        }
        merged.push(curr);
        merged
    }

    /// 1D Boolean operations between two sets of sorted disjoint intervals.
    fn boolean_1d_intervals(a: &[Interval], b: &[Interval], op: BooleanOp) -> Vec<Interval> {
        let mut events = Vec::new();
        for iv in a {
            events.push((iv.x0, true, true));
            events.push((iv.x1, false, true));
        }
        for iv in b {
            events.push((iv.x0, true, false));
            events.push((iv.x1, false, false));
        }

        // Sort events primarily by x
        events.sort_by(|e1, e2| {
            if e1.0 != e2.0 {
                e1.0.cmp(&e2.0)
            } else {
                // If same x, process ends before starts to avoid false gaps
                e1.1.cmp(&e2.1)
            }
        });

        let mut in_a = false;
        let mut in_b = false;
        let mut last_x = 0i64;
        let mut intervals = Vec::new();

        let eval_state = |ia: bool, ib: bool| -> bool {
            match op {
                BooleanOp::And => ia && ib,
                BooleanOp::Or => ia || ib,
                BooleanOp::Not => ia && !ib,
                BooleanOp::Xor => ia ^ ib,
            }
        };

        let mut active = false;

        for (x, is_start, from_a) in events {
            let next_in_a = if from_a { is_start } else { in_a };
            let next_in_b = if !from_a { is_start } else { in_b };
            let next_active = eval_state(next_in_a, next_in_b);

            if active != next_active {
                if active && x > last_x {
                    intervals.push(Interval::new(last_x, x));
                }
                last_x = x;
                active = next_active;
            }

            in_a = next_in_a;
            in_b = next_in_b;
        }

        Self::flatten_intervals(intervals)
    }

    /// Merges vertically adjacent boxes that share identical X intervals.
    fn merge_vertical_boxes(mut boxes: Vec<Box2D>) -> Vec<Box2D> {
        if boxes.len() <= 1 {
            return boxes;
        }

        // Sort by X0, X1, then Y0
        boxes.sort_by(|b1, b2| {
            (b1.min.x, b1.max.x, b1.min.y).cmp(&(b2.min.x, b2.max.x, b2.min.y))
        });

        let mut merged = Vec::with_capacity(boxes.len());
        let mut curr = boxes[0];

        for b in &boxes[1..] {
            if b.min.x == curr.min.x && b.max.x == curr.max.x && b.min.y == curr.max.y {
                // Extend vertical span
                curr.max.y = b.max.y;
            } else {
                merged.push(curr);
                curr = *b;
            }
        }
        merged.push(curr);
        merged
    }
}
