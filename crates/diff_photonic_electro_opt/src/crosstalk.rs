//! Spatial Thermal Cross-Talk Matrix & Multi-Heater Phase Modulation.
//!
//! Models inter-device thermal coupling in dense photonic integrated circuits
//! (e.g., MZI meshes, switch matrices, ring resonator filter banks)
//! and provides thermal crosstalk compensation inversion.

use serde::{Deserialize, Serialize};

/// 2D Cartesian position in micrometers ($\mu\text{m}$).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Position2D {
    pub x_um: f64,
    pub y_um: f64,
}

impl Position2D {
    pub fn new(x_um: f64, y_um: f64) -> Self {
        Self { x_um, y_um }
    }

    /// Euclidean distance in micrometers.
    pub fn distance_to(&self, other: &Self) -> f64 {
        let dx = self.x_um - other.x_um;
        let dy = self.y_um - other.y_um;
        (dx * dx + dy * dy).sqrt()
    }
}

/// Parameters for a thermo-optic phase shifter channel in an integrated array.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ThermalHeaterChannel {
    pub id: String,
    pub position: Position2D,
    pub active_length_m: f64,
    pub r_self_k_per_w: f64, // Self thermal resistance K/W
}

impl ThermalHeaterChannel {
    pub fn new(
        id: impl Into<String>,
        position: Position2D,
        active_length_m: f64,
        r_self_k_per_w: f64,
    ) -> Self {
        Self {
            id: id.into(),
            position,
            active_length_m,
            r_self_k_per_w,
        }
    }
}

/// Multi-heater spatial thermal crosstalk coupling engine.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ThermalCrosstalkEngine {
    pub channels: Vec<ThermalHeaterChannel>,
    pub ambient_temp_k: f64,
    pub dn_dt: f64,             // Thermo-optic coefficient (e.g. 1.86e-4 K^-1 for Si)
    pub decay_length_um: f64,   // Characteristic thermal decay length (e.g. 35.0 um)
    pub crosstalk_scale: f64,   // Cross-talk factor K0 relative to self-resistance
}

impl ThermalCrosstalkEngine {
    pub fn new(channels: Vec<ThermalHeaterChannel>) -> Self {
        Self {
            channels,
            ambient_temp_k: 300.0,
            dn_dt: 1.86e-4,       // Standard Silicon at 1550 nm
            decay_length_um: 35.0,// Typical SiO2/Si substrate diffusion length
            crosstalk_scale: 0.65,// Fraction of self R at zero distance limit
        }
    }

    /// Number of heater channels.
    pub fn num_channels(&self) -> usize {
        self.channels.len()
    }

    /// Construct the $M \times M$ thermal coupling matrix $\mathbf{K}$ where:
    /// $\Delta T_i = \sum_j K_{ij} P_j$.
    ///
    /// Diagonal: $K_{ii} = R_{\text{self}, i}$
    /// Off-diagonal: $K_{ij} = K_0 \exp(-d_{ij} / L_{\text{decay}})$
    pub fn coupling_matrix(&self) -> Vec<Vec<f64>> {
        let n = self.channels.len();
        let mut k_mat = vec![vec![0.0; n]; n];

        for i in 0..n {
            for j in 0..n {
                if i == j {
                    k_mat[i][j] = self.channels[i].r_self_k_per_w;
                } else {
                    let dist = self.channels[i].position.distance_to(&self.channels[j].position);
                    let k0 = self.channels[j].r_self_k_per_w * self.crosstalk_scale;
                    k_mat[i][j] = k0 * (-dist / self.decay_length_um).exp();
                }
            }
        }

        k_mat
    }

    /// Evaluate temperature vector $\mathbf{T}$ given applied heater powers $\mathbf{P}$ (Watts).
    pub fn evaluate_temperatures(&self, powers_w: &[f64]) -> Vec<f64> {
        assert_eq!(
            powers_w.len(),
            self.channels.len(),
            "Power slice length must match channel count"
        );
        let n = self.channels.len();
        let k_mat = self.coupling_matrix();
        let mut temps = Vec::with_capacity(n);

        for i in 0..n {
            let mut delta_t = 0.0;
            for j in 0..n {
                delta_t += k_mat[i][j] * powers_w[j];
            }
            temps.push(self.ambient_temp_k + delta_t);
        }

        temps
    }

    /// Evaluate induced thermo-optic optical phase shift $\Delta\phi_i$ (radians)
    /// across all channels at operating wavelength $\lambda_0$:
    /// $\Delta\phi_i = \frac{2\pi}{\lambda_0} \frac{dn}{dT} L_i \Delta T_i$.
    pub fn evaluate_phase_shifts(&self, powers_w: &[f64], wavelength_m: f64) -> Vec<f64> {
        let temps = self.evaluate_temperatures(powers_w);
        let k0 = 2.0 * std::f64::consts::PI / wavelength_m;

        temps
            .iter()
            .enumerate()
            .map(|(i, &temp)| {
                let delta_t = temp - self.ambient_temp_k;
                k0 * self.dn_dt * self.channels[i].active_length_m * delta_t
            })
            .collect()
    }

    /// Solve inverse problem: Compute required heater powers $\mathbf{P}$ (Watts)
    /// to achieve target phase shifts $\mathbf{\phi}^*$, compensating for thermal crosstalk.
    ///
    /// Uses Gaussian elimination with partial pivoting on the coupling matrix $\mathbf{K}$.
    pub fn synthesize_heater_powers(
        &self,
        target_phases_rad: &[f64],
        wavelength_m: f64,
    ) -> Result<Vec<f64>, String> {
        let n = self.channels.len();
        if target_phases_rad.len() != n {
            return Err("Target phases length does not match channel count".into());
        }

        // Required Delta T_i = Delta phi_i / (k0 * dn/dT * L_i)
        let k0 = 2.0 * std::f64::consts::PI / wavelength_m;
        let mut target_delta_t = vec![0.0; n];
        for i in 0..n {
            let scale = k0 * self.dn_dt * self.channels[i].active_length_m;
            if scale.abs() < 1e-15 {
                return Err(format!("Channel {} active length is near zero", i));
            }
            target_delta_t[i] = target_phases_rad[i] / scale;
        }

        // Solve K * P = target_delta_t
        let mut a = self.coupling_matrix();
        let mut b = target_delta_t;

        // Gaussian elimination with partial pivoting
        for col in 0..n {
            let mut max_row = col;
            let mut max_val = a[col][col].abs();
            for row in (col + 1)..n {
                if a[row][col].abs() > max_val {
                    max_val = a[row][col].abs();
                    max_row = row;
                }
            }

            if max_val < 1e-12 {
                return Err("Thermal coupling matrix is singular or ill-conditioned".into());
            }

            if max_row != col {
                a.swap(col, max_row);
                b.swap(col, max_row);
            }

            let pivot = a[col][col];
            for row in (col + 1)..n {
                let factor = a[row][col] / pivot;
                for c in col..n {
                    a[row][c] -= factor * a[col][c];
                }
                b[row] -= factor * b[col];
            }
        }

        // Back substitution
        let mut p_solution = vec![0.0; n];
        for i in (0..n).rev() {
            let mut sum = b[i];
            for j in (i + 1)..n {
                sum -= a[i][j] * p_solution[j];
            }
            p_solution[i] = sum / a[i][i];
        }

        Ok(p_solution)
    }
}
