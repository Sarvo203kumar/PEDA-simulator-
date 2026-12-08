use super::point::Point;
use super::bbox::Box2D;

/// Standard orthogonal layout orientations (rotations in multiples of 90 degrees and mirroring).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Orientation {
    #[default]
    R0,     // 0 deg
    R90,    // 90 deg counter-clockwise
    R180,   // 180 deg
    R270,   // 270 deg
    M0,     // Mirrored along X axis (y -> -y)
    M90,    // Mirrored along X then rotated 90
    M180,   // Mirrored along X then rotated 180
    M270,   // Mirrored along X then rotated 270
}

/// 2D Affine Transformation for layout instances.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Transform {
    pub displacement: Point,
    pub orientation: Orientation,
    pub magnification: i64, // Scaling numerator (default 1)
}

impl Transform {
    #[inline]
    pub fn new(dx: i64, dy: i64, orientation: Orientation) -> Self {
        Self {
            displacement: Point::new(dx, dy),
            orientation,
            magnification: 1,
        }
    }

    #[inline]
    pub fn translation(dx: i64, dy: i64) -> Self {
        Self::new(dx, dy, Orientation::R0)
    }

    /// Transforms a point using integer arithmetic.
    #[inline]
    pub fn apply_point(&self, p: Point) -> Point {
        let (x, y) = (p.x * self.magnification, p.y * self.magnification);
        let (rx, ry) = match self.orientation {
            Orientation::R0 => (x, y),
            Orientation::R90 => (-y, x),
            Orientation::R180 => (-x, -y),
            Orientation::R270 => (y, -x),
            Orientation::M0 => (x, -y),
            Orientation::M90 => (-y, -x),
            Orientation::M180 => (-x, y),
            Orientation::M270 => (y, x),
        };
        Point::new(rx + self.displacement.x, ry + self.displacement.y)
    }

    /// Transforms an AABB.
    #[inline]
    pub fn apply_bbox(&self, b: Box2D) -> Box2D {
        let p1 = self.apply_point(b.min);
        let p2 = self.apply_point(Point::new(b.max.x, b.min.y));
        let p3 = self.apply_point(b.max);
        let p4 = self.apply_point(Point::new(b.min.x, b.max.y));

        let mut out = Box2D::new(p1, p1);
        out.include_point(&p2);
        out.include_point(&p3);
        out.include_point(&p4);
        out
    }
}
