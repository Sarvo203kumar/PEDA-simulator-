use crate::geometry::{Point, Box2D, Polygon};

pub mod boolean_ops;
pub use boolean_ops::{BooleanOp, ScanlineBooleanEngine};

/// A 2D Region representing a collection of planar polygons and rectangles.
#[derive(Debug, Clone, Default)]
pub struct Region {
    pub polygons: Vec<Polygon>,
}

impl Region {
    pub fn new() -> Self {
        Self { polygons: Vec::new() }
    }

    #[inline]
    pub fn insert_box(&mut self, b: &Box2D) {
        self.polygons.push(Polygon::from_box(b));
    }

    #[inline]
    pub fn insert_polygon(&mut self, p: Polygon) {
        self.polygons.push(p);
    }

    pub fn bbox(&self) -> Box2D {
        if self.polygons.is_empty() {
            return Box2D::default();
        }
        let mut b = self.polygons[0].bbox();
        for p in &self.polygons[1..] {
            b = b.union(&p.bbox());
        }
        b
    }

    pub fn total_area(&self) -> f64 {
        self.polygons.iter().map(|p| p.area()).sum()
    }

    /// Snaps all vertices in the region to an integer manufacturing grid.
    pub fn snap_to_grid(&mut self, grid_dbu: i64) {
        if grid_dbu <= 1 {
            return;
        }
        for poly in &mut self.polygons {
            for v in &mut poly.vertices {
                v.x = ((v.x + grid_dbu / 2) / grid_dbu) * grid_dbu;
                v.y = ((v.y + grid_dbu / 2) / grid_dbu) * grid_dbu;
            }
            for hole in &mut poly.holes {
                for v in hole {
                    v.x = ((v.x + grid_dbu / 2) / grid_dbu) * grid_dbu;
                    v.y = ((v.y + grid_dbu / 2) / grid_dbu) * grid_dbu;
                }
            }
        }
    }

    /// Sizing / biasing (grow or shrink each polygon outwards by `delta_dbu`).
    pub fn size(&mut self, delta_dbu: i64) {
        for poly in &mut self.polygons {
            let n = poly.vertices.len();
            if n < 3 {
                continue;
            }
            let mut new_verts = Vec::with_capacity(n);
            for i in 0..n {
                let prev = poly.vertices[(i + n - 1) % n];
                let curr = poly.vertices[i];
                let next = poly.vertices[(i + 1) % n];

                // Simple outward normal estimate
                let dx1 = curr.x - prev.x;
                let dy1 = curr.y - prev.y;
                let dx2 = next.x - curr.x;
                let dy2 = next.y - curr.y;

                let nx = -(dy1 + dy2);
                let ny = dx1 + dx2;
                let len = ((nx * nx + ny * ny) as f64).sqrt().max(1.0);

                let shift_x = ((nx as f64 / len) * delta_dbu as f64).round() as i64;
                let shift_y = ((ny as f64 / len) * delta_dbu as f64).round() as i64;

                new_verts.push(Point::new(curr.x + shift_x, curr.y + shift_y));
            }
            poly.vertices = new_verts;
        }
    }

    /// Boolean Union: Merges polygons from `other` into `self`.
    pub fn union_with(&mut self, other: &Region) {
        self.polygons.extend(other.polygons.iter().cloned());
    }

    /// Boolean Intersection against a rectangular window.
    pub fn intersect_box(&self, window: &Box2D) -> Region {
        let mut out = Region::new();
        for p in &self.polygons {
            let p_box = p.bbox();
            if !p_box.intersects(window) {
                continue;
            }
            // If polygon is fully contained in window
            if window.contains_point(&p_box.min) && window.contains_point(&p_box.max) {
                out.insert_polygon(p.clone());
            } else {
                // Approximate clipped box intersection
                let clipped = Box2D::new(
                    Point::new(p_box.min.x.max(window.min.x), p_box.min.y.max(window.min.y)),
                    Point::new(p_box.max.x.min(window.max.x), p_box.max.y.min(window.max.y)),
                );
                if clipped.width() > 0 && clipped.height() > 0 {
                    out.insert_box(&clipped);
                }
            }
        }
        out
    }

    /// Evaluates exact scanline Boolean operation between this region and another region.
    pub fn boolean_op(&self, other: &Region, op: BooleanOp) -> Region {
        ScanlineBooleanEngine::region_op(self, other, op)
    }

    /// Exact Boolean Intersection: A AND B
    pub fn and(&self, other: &Region) -> Region {
        self.boolean_op(other, BooleanOp::And)
    }

    /// Exact Boolean Union: A OR B
    pub fn or(&self, other: &Region) -> Region {
        self.boolean_op(other, BooleanOp::Or)
    }

    /// Exact Boolean Difference: A NOT B
    pub fn not(&self, other: &Region) -> Region {
        self.boolean_op(other, BooleanOp::Not)
    }

    /// Exact Boolean Symmetric Difference: A XOR B
    pub fn xor(&self, other: &Region) -> Region {
        self.boolean_op(other, BooleanOp::Xor)
    }
}
