//! Dynamic Foster and Cauer Multi-Stage Thermal RC Network Models.
//!
//! Provides dynamic thermal transient simulation for thermo-optic phase shifters,
//! laser self-heating, and silicon photonic integrated circuits.
//!
//! Mathematical formulation:
//! - Foster representation (multi-exponential):
//!   $Z_{\text{th}}(s) = \sum_{k=1}^M \frac{R_k}{1 + s \tau_k}, \quad \tau_k = R_k C_k$
//!   $\frac{dT_k}{dt} = \frac{P(t)}{C_k} - \frac{T_k - T_0}{R_k C_k}$
//! - Cauer ladder representation (physical diffusion layers):
//!   $C_k \frac{dT_k}{dt} = \frac{T_{k-1} - T_k}{R_{k-1}} - \frac{T_k - T_{k+1}}{R_k}$

use serde::{Deserialize, Serialize};

/// A single thermal RC stage with thermal resistance (K/W) and thermal capacitance (J/K).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct ThermalRcStage {
    pub r_th: f64, // Thermal resistance in K/W
    pub c_th: f64, // Thermal capacitance in J/K (W*s/K)
}

impl ThermalRcStage {
    pub fn new(r_th: f64, c_th: f64) -> Self {
        Self { r_th, c_th }
    }

    /// Thermal time constant $\tau = R \cdot C$ in seconds.
    pub fn tau(&self) -> f64 {
        self.r_th * self.c_th
    }
}

/// Multi-stage Foster thermal network (parallel RC branches in series).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FosterThermalNetwork {
    pub stages: Vec<ThermalRcStage>,
    pub ambient_temp_k: f64,
}

impl FosterThermalNetwork {
    pub fn new(stages: Vec<ThermalRcStage>, ambient_temp_k: f64) -> Self {
        Self {
            stages,
            ambient_temp_k,
        }
    }

    /// Canonical 3-stage thermal model for silicon strip waveguide micro-heater:
    /// - Stage 1 (Fast, local core heating): $\tau_1 \approx 2\,\mu\text{s}$
    /// - Stage 2 (Cladding diffusion): $\tau_2 \approx 15\,\mu\text{s}$
    /// - Stage 3 (Substrate dissipation): $\tau_3 \approx 150\,\mu\text{s}$
    pub fn typical_silicon_microheater() -> Self {
        Self::new(
            vec![
                ThermalRcStage::new(800.0, 2.5e-9),   // tau = 2.0 us
                ThermalRcStage::new(1200.0, 1.25e-8), // tau = 15.0 us
                ThermalRcStage::new(500.0, 3.0e-7),   // tau = 150.0 us
            ],
            300.0, // 300 K ambient
        )
    }

    /// Total steady-state thermal resistance $\sum R_k$ in K/W.
    pub fn total_thermal_resistance(&self) -> f64 {
        self.stages.iter().map(|s| s.r_th).sum()
    }

    /// Analytical step response at time $t$ for a constant input power step $P_0$ (Watts):
    /// $\Delta T(t) = \sum_{k=1}^M R_k P_0 (1 - e^{-t / \tau_k})$
    pub fn analytical_step_response(&self, power_watts: f64, t_seconds: f64) -> f64 {
        let mut delta_t = 0.0;
        for stage in &self.stages {
            let tau = stage.tau();
            let branch = if tau > 0.0 {
                stage.r_th * power_watts * (1.0 - (-t_seconds / tau).exp())
            } else {
                stage.r_th * power_watts
            };
            delta_t += branch;
        }
        self.ambient_temp_k + delta_t
    }

    /// Dynamic time-domain simulation using 4th-order Runge-Kutta (RK4) integration.
    ///
    /// Takes a time series of input power samples and time steps,
    /// returning the temperature trajectory $T(t)$.
    pub fn simulate_dynamic(
        &self,
        t_span: &[f64],
        power_profile: &[f64],
    ) -> Vec<f64> {
        assert_eq!(
            t_span.len(),
            power_profile.len(),
            "Time and power profile slices must match in length"
        );
        if t_span.is_empty() {
            return Vec::new();
        }

        let num_stages = self.stages.len();
        // State vector represents branch temperature rises Delta T_k
        let mut state = vec![0.0; num_stages];
        let mut result = Vec::with_capacity(t_span.len());

        let total_t = self.ambient_temp_k + state.iter().sum::<f64>();
        result.push(total_t);

        for i in 0..t_span.len() - 1 {
            let dt = t_span[i + 1] - t_span[i];
            let p_curr = power_profile[i];
            let p_next = power_profile[i + 1];
            let p_mid = 0.5 * (p_curr + p_next);

            // RK4 integration per uncoupled Foster stage:
            // d(dT_k)/dt = (P - dT_k / R_k) / C_k
            for k in 0..num_stages {
                let r = self.stages[k].r_th;
                let c = self.stages[k].c_th;

                let f = |p: f64, y: f64| -> f64 {
                    (p - y / r) / c
                };

                let y0 = state[k];
                let k1 = f(p_curr, y0);
                let k2 = f(p_mid, y0 + 0.5 * dt * k1);
                let k3 = f(p_mid, y0 + 0.5 * dt * k2);
                let k4 = f(p_next, y0 + dt * k3);

                state[k] += (dt / 6.0) * (k1 + 2.0 * k2 + 2.0 * k3 + k4);
            }

            let temp_total = self.ambient_temp_k + state.iter().sum::<f64>();
            result.push(temp_total);
        }

        result
    }
}

/// Multi-stage Cauer ladder thermal network (physical layer discretization).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CauerThermalNetwork {
    pub r_series: Vec<f64>,  // Thermal resistances between nodes (K/W)
    pub c_shunts: Vec<f64>,  // Thermal capacitances to ground at each node (J/K)
    pub ambient_temp_k: f64,
}

impl CauerThermalNetwork {
    pub fn new(r_series: Vec<f64>, c_shunts: Vec<f64>, ambient_temp_k: f64) -> Self {
        assert_eq!(
            r_series.len(),
            c_shunts.len(),
            "Cauer network must have equal number of series resistors and shunt capacitors"
        );
        Self {
            r_series,
            c_shunts,
            ambient_temp_k,
        }
    }

    /// Dynamic ODE evaluation of temperature time rates $dT/dt$.
    pub fn derivatives(&self, p_in: f64, delta_t_nodes: &[f64]) -> Vec<f64> {
        let n = self.c_shunts.len();
        let mut d_dt = vec![0.0; n];

        for i in 0..n {
            // Inflow heat flux from previous node (or heater input for node 0)
            let q_in = if i == 0 {
                p_in
            } else {
                (delta_t_nodes[i - 1] - delta_t_nodes[i]) / self.r_series[i - 1]
            };

            // Outflow heat flux to next node (or ambient ground for last node)
            let q_out = if i == n - 1 {
                delta_t_nodes[i] / self.r_series[i]
            } else {
                (delta_t_nodes[i] - delta_t_nodes[i + 1]) / self.r_series[i]
            };

            d_dt[i] = (q_in - q_out) / self.c_shunts[i];
        }

        d_dt
    }

    /// Simulate Cauer network dynamically using RK4.
    pub fn simulate_dynamic(&self, t_span: &[f64], power_profile: &[f64]) -> Vec<Vec<f64>> {
        let n = self.c_shunts.len();
        let mut state = vec![0.0; n];
        let mut history = Vec::with_capacity(t_span.len());

        let mut current_temps = state.iter().map(|&dt| self.ambient_temp_k + dt).collect();
        history.push(current_temps);

        for i in 0..t_span.len() - 1 {
            let dt = t_span[i + 1] - t_span[i];
            let p_curr = power_profile[i];
            let p_next = power_profile[i + 1];
            let p_mid = 0.5 * (p_curr + p_next);

            let k1 = self.derivatives(p_curr, &state);

            let s2: Vec<f64> = state.iter().zip(&k1).map(|(&y, &k)| y + 0.5 * dt * k).collect();
            let k2 = self.derivatives(p_mid, &s2);

            let s3: Vec<f64> = state.iter().zip(&k2).map(|(&y, &k)| y + 0.5 * dt * k).collect();
            let k3 = self.derivatives(p_mid, &s3);

            let s4: Vec<f64> = state.iter().zip(&k3).map(|(&y, &k)| y + dt * k).collect();
            let k4 = self.derivatives(p_next, &s4);

            for j in 0..n {
                state[j] += (dt / 6.0) * (k1[j] + 2.0 * k2[j] + 2.0 * k3[j] + k4[j]);
            }

            current_temps = state.iter().map(|&d| self.ambient_temp_k + d).collect();
            history.push(current_temps);
        }

        history
    }
}
