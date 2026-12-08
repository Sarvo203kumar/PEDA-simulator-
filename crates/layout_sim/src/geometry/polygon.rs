use super::point::Point;
use super::bbox::Box2D;
use super::transform::Transform;

/// Arbitrary polygon with optional inner holes (cutouts).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Polygon {
    pub vertices: Vec<Point>,
    pub holes: Vec<Vec<Point>>,
}

impl Polygon {
    #[inline]
    pub fn new(vertices: Vec<Point>) -> Self {
        Self {
            vertices,
            holes: Vec::new(),
        }
    }

    #[inline]
    pub fn from_box(b: &Box2D) -> Self {
        Self::new(vec![
            b.min,
            Point::new(b.max.x, b.min.y),
            b.max,
            Point::new(b.min.x, b.max.y),
        ])
    }

    /// Computes the bounding box of the polygon.
    pub fn bbox(&self) -> Box2D {
        if self.vertices.is_empty() {
            return Box2D::default();
        }
        let mut b = Box2D::new(self.vertices[0], self.vertices[0]);
        for p in &self.vertices[1..] {
            b.include_point(p);
        }
        b
    }

    /// Computes the signed polygon area using the shoelace formula (doubled to stay in integer).
    pub fn signed_area_2x(&self) -> i64 {
        let n = self.vertices.len();
        if n < 3 {
            return 0;
        }
        let mut area = 0i64;
        for i in 0..n {
            let j = (i + 1) % n;
            area += self.vertices[i].x * self.vertices[j].y - self.vertices[j].x * self.vertices[i].y;
        }
        // Subtract holes
        for hole in &self.holes {
            let hn = hole.len();
            if hn >= 3 {
                let mut h_area = 0i64;
                for i in 0..hn {
                    let j = (i + 1) % hn;
                    h_area += hole[i].x * hole[j].y - hole[j].x * hole[i].y;
                }
                area -= h_area.abs();
            }
        }
        area
    }

    #[inline]
    pub fn area(&self) -> f64 {
        (self.signed_area_2x().abs() as f64) * 0.5
    }

    /// Point-in-polygon test using ray-casting algorithm.
    pub fn contains_point(&self, p: &Point) -> bool {
        let n = self.vertices.len();
        if n < 3 {
            return false;
        }
        let mut inside = false;
        let mut j = n - 1;
        for i in 0..n {
            let pi = self.vertices[i];
            let pj = self.vertices[j];

            if ((pi.y > p.y) != (pj.y > p.y))
                && (p.x < (pj.x - pi.x) * (p.y - pi.y) / (pj.y - pi.y).max(1) + pi.x)
            {
                inside = !inside;
            }
            j = i;
        }

        if !inside {
            return false;
        }

        // Check if inside any hole
        for hole in &self.holes {
            let hn = hole.len();
            if hn < 3 {
                continue;
            }
            let mut in_hole = false;
            let mut hj = hn - 1;
            for hi in 0..hn {
                let pi = hole[hi];
                let pj = hole[hj];
                if ((pi.y > p.y) != (pj.y > p.y))
                    && (p.x < (pj.x - pi.x) * (p.y - pi.y) / (pj.y - pi.y).max(1) + pi.x)
                {
                    in_hole = !in_hole;
                }
                hj = hi;
            }
            if in_hole {
                return false;
            }
        }

        true
    }

    /// Transforms the polygon by an affine transform.
    pub fn transformed(&self, t: &Transform) -> Self {
        Self {
            vertices: self.vertices.iter().map(|p| t.apply_point(*p)).collect(),
            holes: self.holes.iter().map(|h| h.iter().map(|p| t.apply_point(*p)).collect()).collect(),
        }
    }
}
