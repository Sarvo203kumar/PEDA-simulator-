use crate::geometry::Box2D;
use crate::database::Cell;
use crate::simulator::semiconductor::Grid2D;

/// Chemical-Mechanical Planarization (CMP) Dummy Metal Fill Configuration.
#[derive(Debug, Clone)]
pub struct FillConfig {
    pub tile_width_dbu: i64,      // Width of dummy metal tile (e.g. 1200 nm)
    pub tile_height_dbu: i64,     // Height of dummy metal tile (e.g. 1200 nm)
    pub tile_space_x_dbu: i64,    // Horizontal pitch spacing (e.g. 800 nm)
    pub tile_space_y_dbu: i64,    // Vertical pitch spacing (e.g. 800 nm)
    pub keepout_halo_dbu: i64,    // Clearance distance to active signal lines (e.g. 1000 nm)
    pub min_density_target: f64,  // Minimum allowable metal density (e.g. 0.20 = 20%)
    pub max_density_target: f64,  // Maximum allowable metal density (e.g. 0.70 = 70%)
    pub window_size_dbu: i64,     // Sliding inspection window size (e.g. 20000 nm = 20 um)
    pub window_step_dbu: i64,     // Sliding inspection step (e.g. 10000 nm = 10 um)
}

impl Default for FillConfig {
    fn default() -> Self {
        Self {
            tile_width_dbu: 1200,
            tile_height_dbu: 1200,
            tile_space_x_dbu: 800,
            tile_space_y_dbu: 800,
            keepout_halo_dbu: 1000,
            min_density_target: 0.20,
            max_density_target: 0.70,
            window_size_dbu: 20000,
            window_step_dbu: 10000,
        }
    }
}

/// CMP Dummy Fill Verification and Generation Report.
#[derive(Debug, Clone, Default)]
pub struct FillReport {
    pub tiles_generated: usize,
    pub total_fill_area_um2: f64,
    pub original_density_min: f64,
    pub original_density_max: f64,
    pub filled_density_min: f64,
    pub filled_density_max: f64,
    pub cmp_compliant: bool,
}

/// Automated Dummy Metal Fill & CMP Planarization Engine.
pub struct DummyMetalFillEngine {
    pub config: FillConfig,
}

impl DummyMetalFillEngine {
    pub fn new(config: FillConfig) -> Self {
        Self { config }
    }

    /// Computes spatial metal density map over sliding inspection windows.
    pub fn compute_density_grid(
        &self,
        boxes: &[Box2D],
        die_bbox: &Box2D,
    ) -> Grid2D<f64> {
        let win = self.config.window_size_dbu;
        let step = self.config.window_step_dbu.max(1000);
        let die_w = die_bbox.width();
        let die_h = die_bbox.height();

        let cols = ((die_w - win).max(0) / step + 1).max(1) as usize;
        let rows = ((die_h - win).max(0) / step + 1).max(1) as usize;

        let mut grid = Grid2D::new(cols, rows, step as f64 * 1e-9, step as f64 * 1e-9, 0.0f64);
        let _win_area = (win as f64) * (win as f64);

        for gy in 0..rows {
            let wy1 = die_bbox.min.y + (gy as i64) * step;
            let wy2 = (wy1 + win).min(die_bbox.max.y);
            let h_actual = (wy2 - wy1).max(1) as f64;

            for gx in 0..cols {
                let wx1 = die_bbox.min.x + (gx as i64) * step;
                let wx2 = (wx1 + win).min(die_bbox.max.x);
                let w_actual = (wx2 - wx1).max(1) as f64;
                let actual_area = w_actual * h_actual;

                let window_box = Box2D::from_coords(wx1, wy1, wx2, wy2);
                let mut metal_area = 0.0;

                for b in boxes {
                    if let Some(overlap) = b.intersection(&window_box) {
                        metal_area += (overlap.width() as f64) * (overlap.height() as f64);
                    }
                }

                let density = (metal_area / actual_area).clamp(0.0, 1.0);
                grid.set(gx, gy, density);
            }
        }

        grid
    }

    /// Synthesizes non-overlapping dummy metal fill tiles outside active signal keep-out zones.
    pub fn generate_fill(
        &self,
        cell: &Cell,
        layer_idx: usize,
        die_bbox: &Box2D,
    ) -> (Vec<Box2D>, FillReport) {
        // Collect active shapes
        let mut active_boxes = Vec::new();
        if let Some(store) = cell.layer_shapes.get(layer_idx) {
            for b in &store.boxes.boxes {
                active_boxes.push(*b);
            }
        }

        // Compute original density statistics
        let orig_grid = self.compute_density_grid(&active_boxes, die_bbox);
        let orig_min = orig_grid.data.iter().copied().fold(1.0f64, f64::min);
        let orig_max = orig_grid.data.iter().copied().fold(0.0f64, f64::max);

        // Build keep-out halos around active wires
        let halo = self.config.keepout_halo_dbu;
        let keepouts: Vec<Box2D> = active_boxes
            .iter()
            .map(|b| Box2D::from_coords(
                b.min.x - halo,
                b.min.y - halo,
                b.max.x + halo,
                b.max.y + halo,
            ))
            .collect();

        // Generate candidate dummy tiles
        let tw = self.config.tile_width_dbu;
        let th = self.config.tile_height_dbu;
        let pitch_x = tw + self.config.tile_space_x_dbu;
        let pitch_y = th + self.config.tile_space_y_dbu;

        let mut fill_tiles = Vec::new();
        let mut y = die_bbox.min.y + halo;

        while y + th <= die_bbox.max.y - halo {
            let mut x = die_bbox.min.x + halo;
            // Stagger alternate rows for optimal CMP slurry flow
            let row_offset = if ((y / pitch_y) % 2) == 1 { pitch_x / 2 } else { 0 };
            x += row_offset;

            while x + tw <= die_bbox.max.x - halo {
                let candidate = Box2D::from_coords(x, y, x + tw, y + th);
                let collides = keepouts.iter().any(|k| k.intersects(&candidate));
                if !collides {
                    fill_tiles.push(candidate);
                }
                x += pitch_x;
            }
            y += pitch_y;
        }

        // Evaluate post-fill density
        let mut combined_boxes = active_boxes.clone();
        combined_boxes.extend_from_slice(&fill_tiles);
        let filled_grid = self.compute_density_grid(&combined_boxes, die_bbox);
        let filled_min = filled_grid.data.iter().copied().fold(1.0f64, f64::min);
        let filled_max = filled_grid.data.iter().copied().fold(0.0f64, f64::max);

        let total_tile_area_dbu = (fill_tiles.len() as f64) * (tw as f64) * (th as f64);
        let total_tile_area_um2 = total_tile_area_dbu * 1e-6;

        let cmp_compliant = filled_min >= self.config.min_density_target
            && filled_max <= self.config.max_density_target;

        let report = FillReport {
            tiles_generated: fill_tiles.len(),
            total_fill_area_um2: total_tile_area_um2,
            original_density_min: orig_min,
            original_density_max: orig_max,
            filled_density_min: filled_min,
            filled_density_max: filled_max,
            cmp_compliant,
        };

        (fill_tiles, report)
    }
}
