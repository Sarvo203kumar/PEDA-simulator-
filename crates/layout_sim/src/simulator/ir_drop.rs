use super::semiconductor::Grid2D;

/// Power Delivery Network (PDN) and IR-Drop Simulation Results.
#[derive(Debug, Clone)]
pub struct IrDropResults {
    pub voltage_grid: Grid2D<f64>,
    pub ir_drop_grid: Grid2D<f64>,       // In Volts
    pub current_density_grid: Grid2D<f64>, // In mA/um^2
    pub max_voltage_drop_mv: f64,        // In mV
    pub min_rail_voltage_v: f64,
    pub em_violations_count: usize,
}

/// Static and Dynamic Power Grid IR-Drop & Electromigration (EM) Solver
pub struct IrDropSimulator {
    pub nominal_vdd: f64,            // e.g. 1.0 V
    pub em_limit_ma_per_um2: f64,    // e.g. 1.5 mA/um^2
    pub metal_resistivity_ohm_m: f64,// Copper ~1.68e-8 Ohm*m
    pub metal_thickness_nm: f64,     // e.g. 120 nm
    pub max_iterations: usize,
    pub tolerance: f64,
}

impl Default for IrDropSimulator {
    fn default() -> Self {
        Self {
            nominal_vdd: 1.0,
            em_limit_ma_per_um2: 1.5,
            metal_resistivity_ohm_m: 1.7e-8,
            metal_thickness_nm: 120.0,
            max_iterations: 1500,
            tolerance: 1e-6,
        }
    }
}

impl IrDropSimulator {
    /// Solves the power distribution network (PDN) resistive mesh.
    /// - `metal_density`: Metal fill fraction rho(i, j) in [0.0, 1.0]
    /// - `current_draw_ma`: Nodal dynamic current sinks in mA from active logic gates
    /// - `power_pads`: Coordinates (x, y) where external VDD pads are connected
    pub fn solve_ir_drop(
        &self,
        metal_density: &Grid2D<f64>,
        current_draw_ma: &Grid2D<f64>,
        power_pads: &[(usize, usize)],
    ) -> IrDropResults {
        let (w, h) = (metal_density.width, metal_density.height);
        let mut v_grid = Grid2D::new(w, h, metal_density.dx, metal_density.dy, self.nominal_vdd);

        // Convert dimensions to physical units
        let dx_um = if metal_density.dx > 1e-3 { metal_density.dx * 1e-3 } else { metal_density.dx * 1e6 };
        let _dy_um = if metal_density.dy > 1e-3 { metal_density.dy * 1e-3 } else { metal_density.dy * 1e6 };
        let t_um = self.metal_thickness_nm * 1e-3;

        // Base sheet resistance: R_sq = rho / t
        let r_sheet = self.metal_resistivity_ohm_m / (self.metal_thickness_nm * 1e-9);

        // Conductance between neighboring grid cells
        let calc_g = |rho1: f64, rho2: f64| -> f64 {
            let avg_rho = (rho1 + rho2) * 0.5;
            if avg_rho < 1e-4 {
                1e-9 // High resistance isolation
            } else {
                let r = r_sheet / avg_rho;
                1.0 / r.max(1e-3)
            }
        };

        // Successive Over-Relaxation (SOR) iterative solver
        let omega = 1.6;
        for _iter in 0..self.max_iterations {
            let mut max_diff = 0.0f64;

            for y in 0..h {
                for x in 0..w {
                    // Fixed Dirichlet boundary condition at power pads
                    if power_pads.contains(&(x, y)) {
                        v_grid.set(x, y, self.nominal_vdd);
                        continue;
                    }

                    let rho_c = *metal_density.get(x, y);
                    if rho_c < 1e-4 {
                        continue;
                    }

                    let g_left = if x > 0 { calc_g(rho_c, *metal_density.get(x - 1, y)) } else { 0.0 };
                    let g_right = if x + 1 < w { calc_g(rho_c, *metal_density.get(x + 1, y)) } else { 0.0 };
                    let g_bottom = if y > 0 { calc_g(rho_c, *metal_density.get(x, y - 1)) } else { 0.0 };
                    let g_top = if y + 1 < h { calc_g(rho_c, *metal_density.get(x, y + 1)) } else { 0.0 };

                    let sum_g = g_left + g_right + g_bottom + g_top;
                    if sum_g <= 1e-9 {
                        continue;
                    }

                    let v_left = if x > 0 { *v_grid.get(x - 1, y) } else { self.nominal_vdd };
                    let v_right = if x + 1 < w { *v_grid.get(x + 1, y) } else { self.nominal_vdd };
                    let v_bottom = if y > 0 { *v_grid.get(x, y - 1) } else { self.nominal_vdd };
                    let v_top = if y + 1 < h { *v_grid.get(x, y + 1) } else { self.nominal_vdd };

                    // Current draw in Amperes
                    let i_sink = *current_draw_ma.get(x, y) * 1e-3;
                    let v_target = (g_left * v_left + g_right * v_right + g_bottom * v_bottom + g_top * v_top - i_sink) / sum_g;

                    let v_old = *v_grid.get(x, y);
                    let v_new = v_old + omega * (v_target - v_old);
                    let diff = (v_new - v_old).abs();
                    if diff > max_diff {
                        max_diff = diff;
                    }
                    v_grid.set(x, y, v_new);
                }
            }

            if max_diff < self.tolerance {
                break;
            }
        }

        // Post-process IR drop and Electromigration current density
        let mut ir_drop = Grid2D::new(w, h, metal_density.dx, metal_density.dy, 0.0f64);
        let mut em_density = Grid2D::new(w, h, metal_density.dx, metal_density.dy, 0.0f64);
        let mut max_drop_v = 0.0f64;
        let mut min_rail_v = self.nominal_vdd;
        let mut em_violations = 0;

        for y in 0..h {
            for x in 0..w {
                let v = *v_grid.get(x, y);
                let drop_v = (self.nominal_vdd - v).max(0.0);
                ir_drop.set(x, y, drop_v);

                if drop_v > max_drop_v {
                    max_drop_v = drop_v;
                }
                if v < min_rail_v {
                    min_rail_v = v;
                }

                // Current density J = I / Area
                let rho = *metal_density.get(x, y);
                if rho > 1e-4 {
                    let i_ma = *current_draw_ma.get(x, y);
                    let wire_w_um = dx_um * rho;
                    let cross_area_um2 = (wire_w_um * t_um).max(1e-6);
                    let j_ma_per_um2 = i_ma / cross_area_um2;
                    em_density.set(x, y, j_ma_per_um2);

                    if j_ma_per_um2 > self.em_limit_ma_per_um2 {
                        em_violations += 1;
                    }
                }
            }
        }

        IrDropResults {
            voltage_grid: v_grid,
            ir_drop_grid: ir_drop,
            current_density_grid: em_density,
            max_voltage_drop_mv: max_drop_v * 1e3,
            min_rail_voltage_v: min_rail_v,
            em_violations_count: em_violations,
        }
    }
}
