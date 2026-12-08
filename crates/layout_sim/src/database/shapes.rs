use crate::geometry::{Point, Box2D, Polygon};

/// Handle to a box stored in the contiguous BoxContainer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct BoxId(pub u32);

/// Handle to a polygon stored in the PolygonContainer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct PolygonId(pub u32);

/// Unified shape identifier within a layer shape store.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ShapeId {
    Box(BoxId),
    Polygon(PolygonId),
}

/// Contiguous POD Box Arena: 16 bytes per box (x1, y1, x2, y2).
/// Zero pointer indirection and maximum L1/L2 cache locality for millions of IC rectangles.
#[derive(Debug, Clone, Default)]
pub struct BoxContainer {
    pub boxes: Vec<Box2D>,
}

impl BoxContainer {
    #[inline]
    pub fn new() -> Self {
        Self { boxes: Vec::new() }
    }

    #[inline]
    pub fn with_capacity(capacity: usize) -> Self {
        Self { boxes: Vec::with_capacity(capacity) }
    }

    #[inline]
    pub fn insert(&mut self, b: Box2D) -> BoxId {
        let id = self.boxes.len() as u32;
        self.boxes.push(b);
        BoxId(id)
    }

    #[inline]
    pub fn get(&self, id: BoxId) -> Option<&Box2D> {
        self.boxes.get(id.0 as usize)
    }

    #[inline]
    pub fn len(&self) -> usize {
        self.boxes.len()
    }

    #[inline]
    pub fn is_empty(&self) -> bool {
        self.boxes.is_empty()
    }
}

/// Contiguous Polygon Coordinate Pool with zero-allocation slice handles.
#[derive(Debug, Clone, Default)]
pub struct PolygonContainer {
    pub vertex_pool: Vec<Point>,
    pub polygon_slices: Vec<PolygonSlice>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PolygonSlice {
    pub offset: u32,
    pub len: u32,
    pub bbox: Box2D,
}

impl PolygonContainer {
    #[inline]
    pub fn new() -> Self {
        Self {
            vertex_pool: Vec::new(),
            polygon_slices: Vec::new(),
        }
    }

    pub fn insert(&mut self, poly: &Polygon) -> PolygonId {
        let offset = self.vertex_pool.len() as u32;
        let len = poly.vertices.len() as u32;
        let bbox = poly.bbox();

        self.vertex_pool.extend_from_slice(&poly.vertices);
        let id = self.polygon_slices.len() as u32;
        self.polygon_slices.push(PolygonSlice { offset, len, bbox });
        PolygonId(id)
    }

    pub fn get_vertices(&self, id: PolygonId) -> Option<&[Point]> {
        let slice = self.polygon_slices.get(id.0 as usize)?;
        let start = slice.offset as usize;
        let end = start + slice.len as usize;
        Some(&self.vertex_pool[start..end])
    }

    #[inline]
    pub fn get_bbox(&self, id: PolygonId) -> Option<Box2D> {
        self.polygon_slices.get(id.0 as usize).map(|s| s.bbox)
    }

    #[inline]
    pub fn len(&self) -> usize {
        self.polygon_slices.len()
    }

    #[inline]
    pub fn is_empty(&self) -> bool {
        self.polygon_slices.is_empty()
    }
}

/// High-performance Typed Shape Store per layer.
#[derive(Debug, Clone, Default)]
pub struct ShapeStore {
    pub boxes: BoxContainer,
    pub polygons: PolygonContainer,
}

impl ShapeStore {
    pub fn new() -> Self {
        Self::default()
    }

    #[inline]
    pub fn insert_box(&mut self, b: Box2D) -> ShapeId {
        ShapeId::Box(self.boxes.insert(b))
    }

    #[inline]
    pub fn insert_polygon(&mut self, p: &Polygon) -> ShapeId {
        ShapeId::Polygon(self.polygons.insert(p))
    }

    pub fn compute_bbox(&self) -> Box2D {
        let mut bbox = Box2D::default();
        let mut first = true;

        for b in &self.boxes.boxes {
            if first {
                bbox = *b;
                first = false;
            } else {
                bbox = bbox.union(b);
            }
        }

        for slice in self.polygon_slices() {
            if first {
                bbox = slice.bbox;
                first = false;
            } else {
                bbox = bbox.union(&slice.bbox);
            }
        }

        bbox
    }

    #[inline]
    pub fn polygon_slices(&self) -> &[PolygonSlice] {
        &self.polygons.polygon_slices
    }

    #[inline]
    pub fn total_shapes(&self) -> usize {
        self.boxes.len() + self.polygons.len()
    }
}
