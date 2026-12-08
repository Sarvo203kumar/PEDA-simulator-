//! Multichannel Thermo-Optic Cross-Talk Decoupling & Active PID Stabilization.
//! Solves physical thermal diffusion across dense silicon photonic micro-heater arrays.
//! Inverts the thermal cross-talk matrix C^-1 to cancel parasitic phase shifts on adjacent waveguides,
//! and provides closed-loop PID control to suppress ambient environmental thermal drift.
//!
//! References:
//! - M. Milanizadeh et al., "Canceling Thermal Cross-Talk in Silicon Photonic Integrated Circuits", IEEE JLT (2019).
//! - D. A. B. Miller, "Self-configuring universal linear optical components", IEEE JSTQE (2018).

/// Physical Multichannel Thermal Diffusion Cross-Talk Model
#[derive(Clone, Debug)]
pub struct ThermalCrossTalkModel {
    pub num_channels: usize,
    /// Physical thermal coupling matrix C where Delta T = C * P_electrical
    pub coupling_matrix: Vec<Vec<f64>>,
    /// Inverted thermal decoupling matrix C^-1 where P_electrical = C^-1 * Delta T_target
    pub inverse_matrix: Vec<Vec<f64>>,
    /// Thermo-optic phase sensitivity kappa = dphi / dT (radians / Kelvin)
    pub kappa_rad_per_k: f64,
}

impl ThermalCrossTalkModel {
    /// Constructs a thermal model from physical waveguide pitch and thermal decay length.
    /// Coupling coefficient C_ij = C_0 * exp(-|i - j| * pitch / lambda_th).
    pub fn from_geometry(
        num_channels: usize,
        pitch_um: f64,
        thermal_decay_length_um: f64,
        self_heating_k_per_mw: f64,
        kappa_rad_per_k: f64,
    ) -> Result<Self, String> {
        assert!(num_channels >= 1, "Must have at least 1 channel");
        let mut c = vec![vec![0.0; num_channels]; num_channels];

        for i in 0..num_channels {
            for j in 0..num_channels {
                let dist_um = (i as isize - j as isize).abs() as f64 * pitch_um;
                c[i][j] = self_heating_k_per_mw * (-dist_um / thermal_decay_length_um).exp();
            }
        }

        let inv = invert_matrix(&c)?;

        Ok(Self {
            num_channels,
            coupling_matrix: c,
            inverse_matrix: inv,
            kappa_rad_per_k,
        })
    }

    /// Computes the actual resulting optical phase shifts when raw electrical powers are applied:
    /// phi_i = kappa * sum_j C_{ij} * P_j
    pub fn forward_phase_response(&self, powers_mw: &[f64]) -> Vec<f64> {
        assert_eq!(powers_mw.len(), self.num_channels);
        let mut phases = vec![0.0; self.num_channels];

        for i in 0..self.num_channels {
            let mut delta_t = 0.0;
            for j in 0..self.num_channels {
                delta_t += self.coupling_matrix[i][j] * powers_mw[j];
            }
            phases[i] = self.kappa_rad_per_k * delta_t;
        }

        phases
    }

    /// Computes the decoupled electrical drive powers required to produce exact target phase shifts:
    /// P_drive = C^-1 * (phi_target / kappa)
    pub fn solve_decoupled_powers(&self, target_phases_rad: &[f64]) -> Vec<f64> {
        assert_eq!(target_phases_rad.len(), self.num_channels);
        let target_delta_t: Vec<f64> = target_phases_rad
            .iter()
            .map(|&phi| phi / self.kappa_rad_per_k)
            .collect();

        let mut powers = vec![0.0; self.num_channels];
        for i in 0..self.num_channels {
            let mut p = 0.0;
            for j in 0..self.num_channels {
                p += self.inverse_matrix[i][j] * target_delta_t[j];
            }
            powers[i] = p;
        }

        powers
    }

    /// Measures maximum parasitic cross-talk error between uncompensated naive driving and decoupled driving
    pub fn evaluate_cross_talk_suppression(&self, target_phases: &[f64]) -> (f64, f64) {
        // 1. Naive driving: assume diagonal self-heating only (P_i = phi_i / (kappa * C_ii))
        let naive_powers: Vec<f64> = (0..self.num_channels)
            .map(|i| target_phases[i] / (self.kappa_rad_per_k * self.coupling_matrix[i][i]))
            .collect();
        let naive_actual_phases = self.forward_phase_response(&naive_powers);
        let naive_max_err = target_phases
            .iter()
            .zip(&naive_actual_phases)
            .map(|(&t, &a)| (t - a).abs())
            .fold(0.0, f64::max);

        // 2. Decoupled driving via C^-1
        let decoupled_powers = self.solve_decoupled_powers(target_phases);
        let decoupled_actual_phases = self.forward_phase_response(&decoupled_powers);
        let decoupled_max_err = target_phases
            .iter()
            .zip(&decoupled_actual_phases)
            .map(|(&t, &a)| (t - a).abs())
            .fold(0.0, f64::max);

        (naive_max_err, decoupled_max_err)
    }
}

/// Active Closed-Loop Proportional-Integral-Derivative (PID) Thermo-Optic Phase Stabilizer
#[derive(Clone, Debug)]
pub struct ThermalPidController {
    pub kp: f64,
    pub ki: f64,
    pub kd: f64,
    pub setpoint_phase_rad: f64,
    pub current_power_mw: f64,
    pub power_min_mw: f64,
    pub power_max_mw: f64,
    integral_error: f64,
    prev_error: f64,
}

impl ThermalPidController {
    pub fn new(kp: f64, ki: f64, kd: f64, setpoint_phase_rad: f64) -> Self {
        Self {
            kp,
            ki,
            kd,
            setpoint_phase_rad,
            current_power_mw: 0.0,
            power_min_mw: 0.0,
            power_max_mw: 100.0, // 100 mW maximum heater dissipation
            integral_error: 0.0,
            prev_error: 0.0,
        }
    }

    /// Steps the PID controller based on current measured optical phase and time step dt
    pub fn step(&mut self, measured_phase_rad: f64, dt_s: f64) -> f64 {
        let error = self.setpoint_phase_rad - measured_phase_rad;
        self.integral_error += error * dt_s;
        let derivative = if dt_s > 0.0 {
            (error - self.prev_error) / dt_s
        } else {
            0.0
        };

        // Parallel PID control output for heater power
        let control_power = self.kp * error + self.ki * self.integral_error + self.kd * derivative;
        self.current_power_mw = control_power.clamp(self.power_min_mw, self.power_max_mw);
        self.prev_error = error;

        self.current_power_mw
    }

    /// Simulates active closed-loop stabilization over a time series of external ambient thermal disturbances
    pub fn simulate_stabilization(
        &mut self,
        ambient_temp_drift_k: &[f64],
        heater_efficiency_k_per_mw: f64,
        kappa_rad_per_k: f64,
        dt_s: f64,
    ) -> Vec<(f64, f64, f64)> {
        let mut trace = Vec::with_capacity(ambient_temp_drift_k.len());

        for &t_ambient in ambient_temp_drift_k {
            // Optical phase = kappa * (T_ambient + P_heater * efficiency)
            let current_phase = kappa_rad_per_k * (t_ambient + self.current_power_mw * heater_efficiency_k_per_mw);
            let phase_error = (self.setpoint_phase_rad - current_phase).abs();
            trace.push((t_ambient, current_phase, phase_error));

            // Adjust power via closed-loop feedback
            self.step(current_phase, dt_s);
        }

        trace
    }
}

/// Exact Gauss-Jordan Matrix Inversion with Partial Pivoting
fn invert_matrix(a: &[Vec<f64>]) -> Result<Vec<Vec<f64>>, String> {
    let n = a.len();
    let mut aug = vec![vec![0.0; 2 * n]; n];

    for i in 0..n {
        for j in 0..n {
            aug[i][j] = a[i][j];
        }
        aug[i][n + i] = 1.0;
    }

    for col in 0..n {
        // Partial pivot
        let mut max_row = col;
        let mut max_val = aug[col][col].abs();
        for r in (col + 1)..n {
            if aug[r][col].abs() > max_val {
                max_val = aug[r][col].abs();
                max_row = r;
            }
        }

        if max_val < 1e-12 {
            return Err("Singular or ill-conditioned matrix in thermal inversion".to_string());
        }

        if max_row != col {
            aug.swap(col, max_row);
        }

        // Normalize pivot row
        let pivot = aug[col][col];
        for c in 0..(2 * n) {
            aug[col][c] /= pivot;
        }

        // Eliminate column entries in other rows
        for r in 0..n {
            if r != col {
                let factor = aug[r][col];
                for c in 0..(2 * n) {
                    aug[r][c] -= factor * aug[col][c];
                }
            }
        }
    }

    let mut inv = vec![vec![0.0; n]; n];
    for i in 0..n {
        for j in 0..n {
            inv[i][j] = aug[i][n + j];
        }
    }

    Ok(inv)
}
