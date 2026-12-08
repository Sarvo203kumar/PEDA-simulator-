use crate::geometry::{Point, Box2D, Transform};

/// Single cell instance reference (corresponding to GDSII SREF).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Instance {
    pub cell_index: usize,
    pub transform: Transform,
}

impl Instance {
    #[inline]
    pub fn new(cell_index: usize, transform: Transform) -> Self {
        Self { cell_index, transform }
    }
}

/// Regular Array cell instance reference (corresponding to GDSII AREF).
/// Avoids unrolling millions of regular memory bitcells into individual instances.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ArrayInstance {
    pub cell_index: usize,
    pub transform: Transform,
    pub columns: u32,
    pub rows: u32,
    pub col_step: Point,
    pub row_step: Point,
}

impl ArrayInstance {
    #[inline]
    pub fn new(
        cell_index: usize,
        transform: Transform,
        columns: u32,
        rows: u32,
        col_step: Point,
        row_step: Point,
    ) -> Self {
        Self {
            cell_index,
            transform,
            columns,
            rows,
            col_step,
            row_step,
        }
    }

    /// Computes the bounding box of the array reference given the base cell bounding box.
    pub fn compute_bbox(&self, cell_bbox: &Box2D) -> Box2D {
        let t_bbox = self.transform.apply_bbox(*cell_bbox);
        if self.columns <= 1 && self.rows <= 1 {
            return t_bbox;
        }

        let mut out = t_bbox;
        // Bounding box of the grid extremes
        let c_max = (self.columns.saturating_sub(1)) as i64;
        let r_max = (self.rows.saturating_sub(1)) as i64;

        let corners = [
            Point::new(0, 0),
            Point::new(c_max * self.col_step.x, c_max * self.col_step.y),
            Point::new(r_max * self.row_step.x, r_max * self.row_step.y),
            Point::new(
                c_max * self.col_step.x + r_max * self.row_step.x,
                c_max * self.col_step.y + r_max * self.row_step.y,
            ),
        ];

        for &corner in &corners {
            out.include_point(&(t_bbox.min + corner));
            out.include_point(&(t_bbox.max + corner));
        }

        out
    }
}
