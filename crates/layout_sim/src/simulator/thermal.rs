use super::semiconductor::Grid2D;
use crate::database::Cell;
use crate::geometry::Box2D;

/// Physical Material Thermal Properties
#[derive(Debug, Clone)]
pub struct ThermalMaterial {
    pub k_metal: f64,        // e.g. Copper ~385.0 W/(m*K)
    pub k_dielectric: f64,   // e.g. SiO2 ~1.4 W/(m*K)
    pub alpha_metal: f64,    // e.g. Copper ~16.5e-6 1/K
    pub alpha_dielectric: f64, // e.g. SiO2 ~0.5e-6 1/K
    pub youngs_modulus: f64, // e.g. ~110 GPa (110e9 Pa)
    pub poisson_ratio: f64,  // e.g. ~0.34
}

impl Default for ThermalMaterial {
    fn default() -> Self {
        Self {
            k_metal: 385.0,
            k_dielectric: 1.4,
            alpha_metal: 16.5e-6,
            alpha_dielectric: 0.5e-6,
            youngs_modulus: 110e9,
            poisson_ratio: 0.34,
        }
    }
}

/// Thermal & Mechanical Stress Simulator for IC Layouts
pub struct ThermalSimulator {
    pub material: ThermalMaterial,
    pub ambient_temp_c: f64,
    pub max_iterations: usize,
    pub convergence_tolerance: f64,
    pub sor_omega: f64, // Over-relaxation factor (1.0 .. 1.95)
}

impl Default for ThermalSimulator {
    fn default() -> Self {
        Self {
            material: ThermalMaterial::default(),
            ambient_temp_c: 25.0,
            max_iterations: 1000,
            convergence_tolerance: 1e-4,
            sor_omega: 1.6, // Optimal SOR acceleration
        }
    }
}

impl ThermalSimulator {
    /// Extracts windowed 2D metal density matrix from a layout cell's metal layer.
    pub fn extract_metal_density(
        cell: &Cell,
        metal_layer_idx: usize,
        layout_bbox: &Box2D,
        grid_width: usize,
        grid_height: usize,
    ) -> Grid2D<f64> {
        let dx = (layout_bbox.width() as f64) / (grid_width as f64);
        let dy = (layout_bbox.height() as f64) / (grid_height as f64);
        let cell_area = (dx * dy).max(1.0);

        let mut density_grid = Grid2D::new(grid_width, grid_height, dx, dy, 0.0f64);

        if let Some(store) = cell.layer_shapes.get(metal_layer_idx) {
            // Accumulate box areas into grid cells
            for b in &store.boxes.boxes {
                let gx_start = (((b.min.x - layout_bbox.min.x) as f64 / dx).floor() as isize).clamp(0, grid_width as isize - 1) as usize;
                let gx_end = (((b.max.x - layout_bbox.min.x) as f64 / dx).ceil() as isize).clamp(0, grid_width as isize - 1) as usize;
                let gy_start = (((b.min.y - layout_bbox.min.y) as f64 / dy).floor() as isize).clamp(0, grid_height as isize - 1) as usize;
                let gy_end = (((b.max.y - layout_bbox.min.y) as f64 / dy).ceil() as isize).clamp(0, grid_height as isize - 1) as usize;

                let b_area = (b.area() as f64).max(0.0);
                let num_cells = ((gx_end - gx_start + 1) * (gy_end - gy_start + 1)) as f64;
                let area_per_cell = b_area / num_cells;

                for y in gy_start..=gy_end {
                    for x in gx_start..=gx_end {
                        let cur = *density_grid.get(x, y);
                        density_grid.set(x, y, (cur + area_per_cell / cell_area).min(1.0));
                    }
                }
            }
        }

        density_grid
    }

    /// Solves steady-state heat diffusion PDE with harmonic mean interface conductivity
    /// and Dirichlet heatsink boundary condition on substrate bottom face.
    pub fn solve_temperature(
        &self,
        metal_density: &Grid2D<f64>,
        power_dissipation_w: &Grid2D<f64>,
    ) -> Grid2D<f64> {
        let (w, h) = (metal_density.width, metal_density.height);
        let mut temp = Grid2D::new(w, h, metal_density.dx, metal_density.dy, self.ambient_temp_c);

        // Precompute effective cell thermal conductivities
        let mut k_eff = Grid2D::new(w, h, metal_density.dx, metal_density.dy, self.material.k_dielectric);
        for i in 0..metal_density.data.len() {
            let rho = metal_density.data[i];
            k_eff.data[i] = self.material.k_dielectric + rho * (self.material.k_metal - self.material.k_dielectric);
        }

        // Harmonic mean conductivity helper
        let harmonic_mean = |k1: f64, k2: f64| -> f64 {
            if k1 + k2 <= 1e-12 {
                0.0
            } else {
                2.0 * k1 * k2 / (k1 + k2)
            }
        };

        // Convert grid pitch to physical meters if given in DBU (nm)
        let dx_m = if metal_density.dx > 1e-3 { metal_density.dx * 1e-9 } else { metal_density.dx };
        let dy_m = if metal_density.dy > 1e-3 { metal_density.dy * 1e-9 } else { metal_density.dy };
        let h2 = (dx_m * dy_m).max(1e-18);

        // Red-Black Successive Over-Relaxation (SOR) Loop
        for _iter in 0..self.max_iterations {
            let mut max_diff = 0.0f64;

            for color in 0..2 {
                for y in 0..h {
                    for x in 0..w {
                        if (x + y) % 2 != color {
                            continue;
                        }

                        // Dirichlet Boundary Condition at bottom face (x, 0) attached to ideal silicon heatsink
                        if y == 0 {
                            temp.set(x, y, self.ambient_temp_c);
                            continue;
                        }

                        let k_c = *k_eff.get(x, y);

                        // Neighbor conductivities using conservative harmonic mean
                        let k_left = if x > 0 { harmonic_mean(k_c, *k_eff.get(x - 1, y)) } else { 0.0 };
                        let k_right = if x + 1 < w { harmonic_mean(k_c, *k_eff.get(x + 1, y)) } else { 0.0 };
                        let k_bottom = harmonic_mean(k_c, *k_eff.get(x, y - 1));
                        let k_top = if y + 1 < h { harmonic_mean(k_c, *k_eff.get(x, y + 1)) } else { 0.0 };

                        let sum_k = k_left + k_right + k_bottom + k_top;
                        if sum_k <= 0.0 {
                            continue;
                        }

                        let t_left = if x > 0 { *temp.get(x - 1, y) } else { *temp.get(x, y) };
                        let t_right = if x + 1 < w { *temp.get(x + 1, y) } else { *temp.get(x, y) };
                        let t_bottom = *temp.get(x, y - 1);
                        let t_top = if y + 1 < h { *temp.get(x, y + 1) } else { *temp.get(x, y) };

                        let q = *power_dissipation_w.get(x, y);
                        let t_target = (k_left * t_left + k_right * t_right + k_bottom * t_bottom + k_top * t_top + q * h2) / sum_k;

                        let t_old = *temp.get(x, y);
                        let t_new = t_old + self.sor_omega * (t_target - t_old);

                        let diff = (t_new - t_old).abs();
                        if diff > max_diff {
                            max_diff = diff;
                        }
                        temp.set(x, y, t_new);
                    }
                }
            }

            if max_diff < self.convergence_tolerance {
                break;
            }
        }

        temp
    }

    /// Computes Biaxial Plane-Strain Thermal Stress (in MPa) across the die.
    /// σ_eff = (E / (1 - ν)) * (α_metal - α_dielectric) * (T - T_ambient)
    pub fn compute_thermal_stress(&self, temperature: &Grid2D<f64>) -> Grid2D<f64> {
        let (w, h) = (temperature.width, temperature.height);
        let mut stress = Grid2D::new(w, h, temperature.dx, temperature.dy, 0.0f64);

        let biaxial_modulus = self.material.youngs_modulus / (1.0 - self.material.poisson_ratio);
        let delta_alpha = self.material.alpha_metal - self.material.alpha_dielectric;
        let stress_factor = biaxial_modulus * delta_alpha * 1e-6; // Convert to MPa

        for i in 0..temperature.data.len() {
            let delta_t = temperature.data[i] - self.ambient_temp_c;
            stress.data[i] = stress_factor * delta_t;
        }

        stress
    }
}
