use super::semiconductor::Grid2D;
use crate::geometry::{Point, Box2D};

/// A Macro or Sub-block on the die floorplan
#[derive(Debug, Clone)]
pub struct MacroBlock {
    pub name: String,
    pub bbox: Box2D,
    pub gate_count: u64,
    pub pins: Vec<Point>,
}

impl MacroBlock {
    pub fn new(name: impl Into<String>, bbox: Box2D, gate_count: u64) -> Self {
        Self {
            name: name.into(),
            bbox,
            gate_count,
            pins: Vec::new(),
        }
    }

    #[inline]
    pub fn area(&self) -> i64 {
        self.bbox.area()
    }

    #[inline]
    pub fn aspect_ratio(&self) -> f64 {
        let w = self.bbox.width() as f64;
        let h = self.bbox.height() as f64;
        if h > 0.0 { w / h } else { 1.0 }
    }
}

/// Floorplan Interconnect Net
#[derive(Debug, Clone)]
pub struct Net {
    pub name: String,
    pub pins: Vec<Point>,
}

impl Net {
    pub fn new(name: impl Into<String>, pins: Vec<Point>) -> Self {
        Self { name: name.into(), pins }
    }

    /// Computes Bounding Box of the net.
    pub fn bbox(&self) -> Box2D {
        if self.pins.is_empty() {
            return Box2D::default();
        }
        let mut b = Box2D::new(self.pins[0], self.pins[0]);
        for p in &self.pins[1..] {
            b.include_point(p);
        }
        b
    }

    /// Computes Half-Perimeter Wire Length (HPWL) with multi-pin scaling factor.
    pub fn hpwl(&self) -> f64 {
        let b = self.bbox();
        let raw_hpwl = (b.width() + b.height()) as f64;
        let k = self.pins.len();

        // Multi-pin scaling factor to prevent wirelength underestimation
        let scale = match k {
            0..=3 => 1.0,
            4 => 1.08,
            5 => 1.15,
            6..=10 => 1.30,
            _ => (k as f64).ln() * 0.5 + 0.5,
        };

        raw_hpwl * scale
    }
}

/// Floorplan Congestion and Architecture Simulator
pub struct FloorplanSimulator {
    pub die_bbox: Box2D,
    pub rent_k: f64, // Rent's average pin factor (typically 3.0 .. 4.5)
    pub rent_p: f64, // Rent's exponent (typically 0.5 .. 0.75)
    pub horizontal_track_pitch_dbu: i64,
    pub vertical_track_pitch_dbu: i64,
}

impl Default for FloorplanSimulator {
    fn default() -> Self {
        Self {
            die_bbox: Box2D::from_coords(0, 0, 10_000_000, 10_000_000), // 10mm x 10mm at 1nm DBU
            rent_k: 3.5,
            rent_p: 0.65,
            horizontal_track_pitch_dbu: 100, // 100 nm pitch
            vertical_track_pitch_dbu: 100,
        }
    }
}

impl FloorplanSimulator {
    /// Estimates expected interconnect pin demand using Rent's Rule: N_pins = k * G^p
    pub fn estimate_rent_pins(&self, gate_count: u64) -> f64 {
        self.rent_k * (gate_count as f64).powf(self.rent_p)
    }

    /// Generates direction-aware routing congestion density map across die grid.
    /// Separates horizontal (H) and vertical (V) routing demands and calculates capacity utilization.
    pub fn compute_congestion_map(
        &self,
        nets: &[Net],
        grid_cols: usize,
        grid_rows: usize,
    ) -> Grid2D<f64> {
        let dx = (self.die_bbox.width() as f64) / (grid_cols as f64);
        let dy = (self.die_bbox.height() as f64) / (grid_rows as f64);

        // Theoretical routing track capacity per tile
        let h_capacity = (dy / self.horizontal_track_pitch_dbu as f64).max(1.0);
        let v_capacity = (dx / self.vertical_track_pitch_dbu as f64).max(1.0);
        let total_capacity = (h_capacity + v_capacity) * 0.5;

        let mut demand_grid = Grid2D::new(grid_cols, grid_rows, dx, dy, 0.0f64);

        for net in nets {
            let b = net.bbox();
            let gx_min = (((b.min.x - self.die_bbox.min.x) as f64 / dx).floor() as isize).clamp(0, grid_cols as isize - 1) as usize;
            let gx_max = (((b.max.x - self.die_bbox.min.x) as f64 / dx).ceil() as isize).clamp(0, grid_cols as isize - 1) as usize;
            let gy_min = (((b.min.y - self.die_bbox.min.y) as f64 / dy).floor() as isize).clamp(0, grid_rows as isize - 1) as usize;
            let gy_max = (((b.max.y - self.die_bbox.min.y) as f64 / dy).ceil() as isize).clamp(0, grid_rows as isize - 1) as usize;

            let span_x = (gx_max - gx_min + 1) as f64;
            let span_y = (gy_max - gy_min + 1) as f64;

            // Bounding box routing demand distribution
            let h_demand = 1.0 / span_y.max(1.0);
            let v_demand = 1.0 / span_x.max(1.0);
            let net_tile_demand = (h_demand + v_demand) * 0.5;

            for y in gy_min..=gy_max {
                for x in gx_min..=gx_max {
                    let cur = *demand_grid.get(x, y);
                    demand_grid.set(x, y, cur + net_tile_demand);
                }
            }
        }

        // Normalize demand by tile track capacity to get congestion ratio (1.0 = 100% capacity)
        let mut congestion_map = Grid2D::new(grid_cols, grid_rows, dx, dy, 0.0f64);
        for i in 0..demand_grid.data.len() {
            congestion_map.data[i] = demand_grid.data[i] / total_capacity;
        }

        congestion_map
    }
}
