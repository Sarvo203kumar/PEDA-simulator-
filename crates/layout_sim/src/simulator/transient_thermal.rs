use super::semiconductor::Grid2D;

/// Results of a transient electro-thermal simulation over time.
#[derive(Debug, Clone)]
pub struct TransientThermalResults {
    pub time_points_s: Vec<f64>,
    pub peak_temperature_history_k: Vec<f64>,
    pub avg_temperature_history_k: Vec<f64>,
    pub final_temperature_grid: Grid2D<f64>,
    pub max_temp_k: f64,
    pub thermal_time_constant_ms: f64,
}

/// Dynamic Transient Heat Diffusion Solver:
/// C_v * dT(x, y, t)/dt = div(k * grad T) + Q(x, y, t) - h_sink * (T - T_ambient)
pub struct TransientThermalSimulator {
    pub ambient_temp_k: f64,
    pub substrate_thickness_m: f64,
    pub heatsink_htc_w_m2k: f64, // Effective convective heat transfer coefficient (e.g. 25000 W/m^2*K for package/heatsink)
    pub k_copper: f64,          // ~385 W/(m*K)
    pub k_silicon: f64,         // ~148 W/(m*K)
    pub cv_copper: f64,         // ~3.45e6 J/(m^3*K) (rho * cp)
    pub cv_silicon: f64,        // ~1.63e6 J/(m^3*K) (rho * cp)
}

impl Default for TransientThermalSimulator {
    fn default() -> Self {
        Self {
            ambient_temp_k: 300.0,
            substrate_thickness_m: 100e-6, // 100 um bulk silicon substrate
            heatsink_htc_w_m2k: 25000.0,
            k_copper: 385.0,
            k_silicon: 148.0,
            cv_copper: 3.45e6,
            cv_silicon: 1.63e6,
        }
    }
}

impl TransientThermalSimulator {
    pub fn new(ambient_temp_k: f64) -> Self {
        Self {
            ambient_temp_k,
            ..Default::default()
        }
    }

    /// Computes effective volumetric heat capacity C_v (J / (m^3 * K)) based on local metal density.
    #[inline]
    fn effective_heat_capacity(&self, metal_frac: f64) -> f64 {
        metal_frac * self.cv_copper + (1.0 - metal_frac) * self.cv_silicon
    }

    /// Computes effective thermal conductivity k (W / (m * K)).
    #[inline]
    fn effective_thermal_conductivity(&self, metal_frac: f64) -> f64 {
        metal_frac * self.k_copper + (1.0 - metal_frac) * self.k_silicon
    }

    /// Harmonic mean interface conductance between two adjacent cells.
    #[inline]
    fn interface_k(k1: f64, k2: f64) -> f64 {
        if k1 + k2 <= 1e-12 {
            1e-6
        } else {
            2.0 * k1 * k2 / (k1 + k2)
        }
    }

    /// Simulates transient thermal evolution given a spatial power distribution and a time series of activity scaling factors.
    /// - `metal_density`: Local metal fill fraction [0.0, 1.0]
    /// - `base_power_density_w_m3`: Base volumetric power generation map Q(x, y) in W/m^3
    /// - `toggle_activity`: Time-varying power multiplier (e.g. from QuestaSim cycle toggle rates)
    /// - `dt_step_s`: Time step per activity sample in seconds
    pub fn simulate_transient(
        &self,
        metal_density: &Grid2D<f64>,
        base_power_density_w_m3: &Grid2D<f64>,
        toggle_activity: &[f64],
        dt_step_s: f64,
    ) -> TransientThermalResults {
        let (w, h) = (metal_density.width, metal_density.height);
        let dx_m = if metal_density.dx > 1e-3 { metal_density.dx * 1e-9 } else { metal_density.dx };
        let dy_m = if metal_density.dy > 1e-3 { metal_density.dy * 1e-9 } else { metal_density.dy };
        let dx2 = dx_m * dx_m;
        let dy2 = dy_m * dy_m;

        // Precompute material properties per grid cell
        let mut k_grid = Grid2D::new(w, h, dx_m, dy_m, 0.0f64);
        let mut cv_grid = Grid2D::new(w, h, dx_m, dy_m, 0.0f64);
        let mut min_cv = f64::MAX;
        let mut max_k = 0.0f64;

        for y in 0..h {
            for x in 0..w {
                let rho = *metal_density.get(x, y);
                let k_eff = self.effective_thermal_conductivity(rho);
                let cv_eff = self.effective_heat_capacity(rho);
                k_grid.set(x, y, k_eff);
                cv_grid.set(x, y, cv_eff);

                if cv_eff < min_cv {
                    min_cv = cv_eff;
                }
                if k_eff > max_k {
                    max_k = k_eff;
                }
            }
        }

        // Numerical stability (CFL limit for explicit Euler 2D heat diffusion):
        // dt <= min(cv) * min(dx^2, dy^2) / (4 * max(k))
        let min_d2 = dx2.min(dy2);
        let max_stable_dt = 0.40 * (min_cv * min_d2 / (4.0 * max_k.max(1.0)));
        // Sub-stepping if dt_step_s exceeds max_stable_dt, capped for execution speed
        let num_substeps = ((dt_step_s / max_stable_dt).ceil() as usize).clamp(1, 100);
        let sub_dt = dt_step_s / (num_substeps as f64);
        // Numerical damping factor if sub_dt exceeds theoretical explicit CFL limit
        let flux_stability_factor = (max_stable_dt / sub_dt).min(1.0);

        // Initial condition: uniform ambient temperature
        let mut t_current = Grid2D::new(w, h, dx_m, dy_m, self.ambient_temp_k);
        let mut t_next = Grid2D::new(w, h, dx_m, dy_m, self.ambient_temp_k);

        let mut time_points = Vec::with_capacity(toggle_activity.len() + 1);
        let mut peak_history = Vec::with_capacity(toggle_activity.len() + 1);
        let mut avg_history = Vec::with_capacity(toggle_activity.len() + 1);

        time_points.push(0.0);
        peak_history.push(self.ambient_temp_k);
        avg_history.push(self.ambient_temp_k);

        let mut current_time = 0.0;
        let h_sink_volumetric = self.heatsink_htc_w_m2k / self.substrate_thickness_m;

        for &activity_scale in toggle_activity {
            for _sub in 0..num_substeps {
                for y in 0..h {
                    for x in 0..w {
                        let t_c = *t_current.get(x, y);
                        let k_c = *k_grid.get(x, y);
                        let cv = *cv_grid.get(x, y);

                        // Conduction from 4 neighbors with harmonic mean conductivities
                        let flux_left = if x > 0 {
                            let k_int = Self::interface_k(k_c, *k_grid.get(x - 1, y));
                            k_int * (*t_current.get(x - 1, y) - t_c) / dx2
                        } else {
                            0.0 // Adiabatic boundary at die edge
                        };

                        let flux_right = if x + 1 < w {
                            let k_int = Self::interface_k(k_c, *k_grid.get(x + 1, y));
                            k_int * (*t_current.get(x + 1, y) - t_c) / dx2
                        } else {
                            0.0
                        };

                        let flux_bottom = if y > 0 {
                            let k_int = Self::interface_k(k_c, *k_grid.get(x, y - 1));
                            k_int * (*t_current.get(x, y - 1) - t_c) / dy2
                        } else {
                            0.0
                        };

                        let flux_top = if y + 1 < h {
                            let k_int = Self::interface_k(k_c, *k_grid.get(x, y + 1));
                            k_int * (*t_current.get(x, y + 1) - t_c) / dy2
                        } else {
                            0.0
                        };

                        let conduction_flux = flux_left + flux_right + flux_bottom + flux_top;

                        // Power generation Q(t) = Q_base * activity_scale
                        let q_gen = *base_power_density_w_m3.get(x, y) * activity_scale;

                        // Heat dissipation to substrate / heatsink
                        let q_sink = h_sink_volumetric * (t_c - self.ambient_temp_k);

                        // Explicit Euler time update with unconditional numerical damping
                        let dt_dt = (conduction_flux * flux_stability_factor + q_gen - q_sink) / cv;
                        let t_new = t_c + sub_dt * dt_dt;
                        t_next.set(x, y, t_new);
                    }
                }
                std::mem::swap(&mut t_current, &mut t_next);
            }

            current_time += dt_step_s;

            // Track statistics at the end of each external time step
            let mut peak_t = 0.0f64;
            let mut sum_t = 0.0f64;
            let total_nodes = (w * h) as f64;

            for y in 0..h {
                for x in 0..w {
                    let t = *t_current.get(x, y);
                    if t > peak_t {
                        peak_t = t;
                    }
                    sum_t += t;
                }
            }

            time_points.push(current_time);
            peak_history.push(peak_t);
            avg_history.push(sum_t / total_nodes);
        }

        let max_temp = *peak_history.iter().max_by(|a, b| a.partial_cmp(b).unwrap()).unwrap_or(&self.ambient_temp_k);
        let max_rise = max_temp - self.ambient_temp_k;

        // Estimate thermal time constant tau: time to reach 63.2% of peak rise
        let target_rise = 0.632 * max_rise;
        let mut time_constant_ms = 0.0;
        for (i, &peak) in peak_history.iter().enumerate() {
            if peak - self.ambient_temp_k >= target_rise {
                time_constant_ms = time_points[i] * 1000.0;
                break;
            }
        }

        TransientThermalResults {
            time_points_s: time_points,
            peak_temperature_history_k: peak_history,
            avg_temperature_history_k: avg_history,
            final_temperature_grid: t_current,
            max_temp_k: max_temp,
            thermal_time_constant_ms: time_constant_ms,
        }
    }
}
