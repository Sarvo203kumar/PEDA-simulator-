use crate::geometry::Box2D;

/// High-performance contiguous packed spatial index.
/// Flat, zero-pointer-indirection spatial cache for bounding box queries.
#[derive(Debug, Clone, Default)]
pub struct PackedSpatialIndex {
    pub entries: Vec<SpatialEntry>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SpatialEntry {
    pub bbox: Box2D,
    pub item_id: u32,
}

impl PackedSpatialIndex {
    pub fn new() -> Self {
        Self { entries: Vec::new() }
    }

    #[inline]
    pub fn insert(&mut self, bbox: Box2D, item_id: u32) {
        self.entries.push(SpatialEntry { bbox, item_id });
    }

    /// Sorts entries by spatial Morton/Hilbert-like coordinate for cache-friendly linear scans.
    pub fn build(&mut self) {
        self.entries.sort_unstable_by(|a, b| {
            a.bbox.min.x.cmp(&b.bbox.min.x)
                .then_with(|| a.bbox.min.y.cmp(&b.bbox.min.y))
        });
    }

    /// Queries all items whose bounding box intersects `query_box`.
    pub fn query_intersecting(&self, query_box: &Box2D) -> Vec<u32> {
        let mut results = Vec::new();
        for entry in &self.entries {
            if entry.bbox.intersects(query_box) {
                results.push(entry.item_id);
            }
        }
        results
    }
}
