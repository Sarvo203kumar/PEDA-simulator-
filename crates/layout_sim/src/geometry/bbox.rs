use super::point::Point;

/// Axis-Aligned Bounding Box (AABB) in integer Database Units (DBU).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Box2D {
    pub min: Point,
    pub max: Point,
}

impl Box2D {
    #[inline]
    pub fn new(p1: Point, p2: Point) -> Self {
        Self {
            min: Point::new(p1.x.min(p2.x), p1.y.min(p2.y)),
            max: Point::new(p1.x.max(p2.x), p1.y.max(p2.y)),
        }
    }

    #[inline]
    pub fn from_coords(x1: i64, y1: i64, x2: i64, y2: i64) -> Self {
        Self::new(Point::new(x1, y1), Point::new(x2, y2))
    }

    #[inline]
    pub fn width(&self) -> i64 {
        self.max.x - self.min.x
    }

    #[inline]
    pub fn height(&self) -> i64 {
        self.max.y - self.min.y
    }

    #[inline]
    pub fn area(&self) -> i64 {
        self.width().max(0) * self.height().max(0)
    }

    #[inline]
    pub fn contains_point(&self, p: &Point) -> bool {
        p.x >= self.min.x && p.x <= self.max.x && p.y >= self.min.y && p.y <= self.max.y
    }

    #[inline]
    pub fn intersects(&self, other: &Box2D) -> bool {
        self.min.x <= other.max.x
            && self.max.x >= other.min.x
            && self.min.y <= other.max.y
            && self.max.y >= other.min.y
    }

    #[inline]
    pub fn intersection(&self, other: &Box2D) -> Option<Box2D> {
        let ix1 = self.min.x.max(other.min.x);
        let iy1 = self.min.y.max(other.min.y);
        let ix2 = self.max.x.min(other.max.x);
        let iy2 = self.max.y.min(other.max.y);
        if ix1 <= ix2 && iy1 <= iy2 {
            Some(Box2D::from_coords(ix1, iy1, ix2, iy2))
        } else {
            None
        }
    }

    #[inline]
    pub fn union(&self, other: &Box2D) -> Box2D {
        Box2D {
            min: Point::new(self.min.x.min(other.min.x), self.min.y.min(other.min.y)),
            max: Point::new(self.max.x.max(other.max.x), self.max.y.max(other.max.y)),
        }
    }

    #[inline]
    pub fn include_point(&mut self, p: &Point) {
        self.min.x = self.min.x.min(p.x);
        self.min.y = self.min.y.min(p.y);
        self.max.x = self.max.x.max(p.x);
        self.max.y = self.max.y.max(p.y);
    }
}
