//! Closed-Loop Thermal PID Controller & Crosstalk Decoupling Engine.
//!
//! Provides real-time feedback stabilization of silicon photonic phase shifters,
//! micro-ring resonators, and Mach-Zehnder interferometers against ambient
//! thermal drift and inter-element thermal crosstalk.

use serde::{Deserialize, Serialize};
use crate::thermal_network::FosterThermalNetwork;

/// Configuration parameters for the Thermal PID Controller.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct ThermalPidConfig {
    /// Proportional gain $K_p$ (Watts / rad or Watts / K)
    pub kp: f64,
    /// Integral gain $K_i$ (Watts / (rad * s) or Watts / (K * s))
    pub ki: f64,
    /// Derivative gain $K_d$ (Watts * s / rad or Watts * s / K)
    pub kd: f64,
    /// Minimum heater power clamp (Watts, typically 0.0 W)
    pub p_min: f64,
    /// Maximum heater power clamp (Watts, e.g. 0.050 W = 50 mW)
    pub p_max: f64,
    /// Anti-windup threshold for integral accumulator
    pub integral_clamp: f64,
}

impl Default for ThermalPidConfig {
    fn default() -> Self {
        Self {
            kp: 0.05,
            ki: 50.0,
            kd: 1.0e-5,
            p_min: 0.0,
            p_max: 0.060, // 60 mW maximum drive
            integral_clamp: 0.050,
        }
    }
}

/// State of the PID Controller during closed-loop execution.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ThermalPidController {
    pub config: ThermalPidConfig,
    pub integral_accum: f64,
    pub prev_error: Option<f64>,
}

impl ThermalPidController {
    pub fn new(config: ThermalPidConfig) -> Self {
        Self {
            config,
            integral_accum: 0.0,
            prev_error: None,
        }
    }

    /// Resets the controller integral accumulator and state history.
    pub fn reset(&mut self) {
        self.integral_accum = 0.0;
        self.prev_error = None;
    }

    /// Computes one discrete PID control step:
    /// $u(t) = K_p e(t) + I(t) + K_d \frac{de(t)}{dt} - u_{\text{ff}}$
    /// with back-calculation anti-windup clamping to $[P_{\min}, P_{\max}]$.
    pub fn compute_step(&mut self, setpoint: f64, measured: f64, dt: f64, feedforward: f64) -> f64 {
        let error = setpoint - measured;

        // Proportional term
        let p_term = self.config.kp * error;

        // Derivative term with filtering
        let d_term = match self.prev_error {
            Some(prev) => {
                if dt > 1e-12 {
                    self.config.kd * (error - prev) / dt
                } else {
                    0.0
                }
            }
            None => 0.0,
        };
        self.prev_error = Some(error);

        // Update integrator state in units of Watts
        let delta_i = self.config.ki * error * dt;
        let tentative_i = self.integral_accum + delta_i;

        // Tentative total actuator output including feedforward
        let tentative_u = p_term + tentative_i + d_term - feedforward;

        // Anti-windup clamping on actual actuator saturation:
        if (tentative_u > self.config.p_max && error > 0.0)
            || (tentative_u < self.config.p_min && error < 0.0)
        {
            // Freeze integrator during saturation
        } else {
            self.integral_accum = tentative_i.clamp(self.config.p_min, self.config.p_max);
        }

        let raw_power = p_term + self.integral_accum + d_term - feedforward;
        raw_power.clamp(self.config.p_min, self.config.p_max)
    }
}

/// Simulation result of a closed-loop thermal stabilization run.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ClosedLoopSimulationResult {
    pub time_points: Vec<f64>,
    pub setpoint_phase: Vec<f64>,
    pub measured_phase: Vec<f64>,
    pub phase_error: Vec<f64>,
    pub heater_power_w: Vec<f64>,
    pub ambient_temp_k: Vec<f64>,
    pub max_steady_state_error: f64,
    pub settling_time_s: Option<f64>,
}

impl ClosedLoopSimulationResult {
    /// Computes the maximum absolute tracking error within a settled time interval $[t_{\text{start}}, t_{\text{end}}]$.
    pub fn max_error_in_range(&self, t_start: f64, t_end: f64) -> f64 {
        let mut max_err = 0.0;
        for (i, &t) in self.time_points.iter().enumerate() {
            if t >= t_start && t <= t_end {
                let err = self.phase_error[i].abs();
                if err > max_err {
                    max_err = err;
                }
            }
        }
        max_err
    }
}

/// Dynamic Thermo-Optic Phase Shifter with Closed-Loop Thermal Stabilization.
pub struct StabilizedPhaseShifter {
    pub thermal_network: FosterThermalNetwork,
    pub pid: ThermalPidController,
    pub thermo_optic_coeff_rad_per_k: f64, // dphi/dT in rad/K
    pub reference_temp_k: f64,              // Nominal baseline temperature (e.g. 300 K)
}

impl StabilizedPhaseShifter {
    pub fn new(
        thermal_network: FosterThermalNetwork,
        pid: ThermalPidController,
        thermo_optic_coeff_rad_per_k: f64,
        reference_temp_k: f64,
    ) -> Self {
        Self {
            thermal_network,
            pid,
            thermo_optic_coeff_rad_per_k,
            reference_temp_k,
        }
    }

    /// Default configuration for a 200 um silicon strip phase shifter.
    pub fn typical_silicon_shifter() -> Self {
        let net = FosterThermalNetwork::typical_silicon_microheater();
        // Thermo-optic coefficient: (2*pi / 1.55e-6) * 1.86e-4 * 200e-6 = 0.1508 rad/K
        let k_to = 0.1508;
        let mut pid_cfg = ThermalPidConfig::default();
        // Critically damped PI controller with feedforward decoupling
        pid_cfg.kp = 0.0015;
        pid_cfg.ki = 35.0;
        pid_cfg.kd = 0.0;
        pid_cfg.p_max = 0.080;
        pid_cfg.integral_clamp = 0.040;

        Self::new(net, ThermalPidController::new(pid_cfg), k_to, 300.0)
    }

    /// Runs dynamic closed-loop simulation under time-varying ambient temperature
    /// and neighbor heater thermal crosstalk disturbances.
    pub fn simulate_stabilization(
        &mut self,
        setpoint_phase_rad: f64,
        t_span: &[f64],
        ambient_profile_k: &[f64],
        crosstalk_power_profile_w: &[f64],
        crosstalk_gain_k_per_w: f64,
    ) -> ClosedLoopSimulationResult {
        let n = t_span.len();
        assert_eq!(n, ambient_profile_k.len());
        assert_eq!(n, crosstalk_power_profile_w.len());

        let num_stages = self.thermal_network.stages.len();
        let mut state = vec![0.0; num_stages]; // Delta T_k for each Foster branch
        self.pid.reset();

        let mut time_points = Vec::with_capacity(n);
        let mut setpoint_vec = Vec::with_capacity(n);
        let mut measured_phase_vec = Vec::with_capacity(n);
        let mut phase_error_vec = Vec::with_capacity(n);
        let mut heater_power_vec = Vec::with_capacity(n);
        let mut amb_vec = Vec::with_capacity(n);

        for i in 0..n {
            let t = t_span[i];
            let dt = if i > 0 { t - t_span[i - 1] } else { 1.0e-6 };
            let amb = ambient_profile_k[i];
            let p_cross = crosstalk_power_profile_w[i];

            // Local self-heating temperature rise from Foster network
            let delta_t_self: f64 = state.iter().sum();
            // Thermal crosstalk temperature rise
            let delta_t_cross = crosstalk_gain_k_per_w * p_cross;

            // Total waveguide core temperature
            let t_core = amb + delta_t_self + delta_t_cross;

            // Resulting optical phase shift relative to nominal reference
            let current_phase = self.thermo_optic_coeff_rad_per_k * (t_core - self.reference_temp_k);
            let error = setpoint_phase_rad - current_phase;

            // Feedforward crosstalk decoupling compensation:
            let r_tot = self.thermal_network.total_thermal_resistance();
            let p_ff = if r_tot > 0.0 {
                (crosstalk_gain_k_per_w / r_tot) * p_cross
            } else {
                0.0
            };

            // Closed-loop PID compute step with integrated feedforward
            let current_power = self.pid.compute_step(setpoint_phase_rad, current_phase, dt, p_ff);

            // Record telemetry
            time_points.push(t);
            setpoint_vec.push(setpoint_phase_rad);
            measured_phase_vec.push(current_phase);
            phase_error_vec.push(error);
            heater_power_vec.push(current_power);
            amb_vec.push(amb);

            // Advance thermal state using exact exponential decay transition per Foster branch:
            // d(dT_k)/dt = (P - dT_k / R_k) / C_k => dT_k(t + dt) = R_k * P + (dT_k(t) - R_k * P) * exp(-dt / tau_k)
            if i + 1 < n {
                let next_dt = t_span[i + 1] - t;
                for k in 0..num_stages {
                    let r = self.thermal_network.stages[k].r_th;
                    let tau = self.thermal_network.stages[k].tau();
                    let target_ss = r * current_power;
                    if tau > 1e-15 {
                        let exp_decay = (-next_dt / tau).exp();
                        state[k] = target_ss + (state[k] - target_ss) * exp_decay;
                    } else {
                        state[k] = target_ss;
                    }
                }
            }
        }

        // Evaluate steady-state error (last 30% of simulation window)
        let ss_start = (0.7 * n as f64) as usize;
        let max_ss_err = phase_error_vec[ss_start..]
            .iter()
            .map(|e| e.abs())
            .fold(0.0, f64::max);

        // Find settling time (first time after which error stays within 1e-3 rad)
        let tolerance = 1.0e-3;
        let mut settling_time = None;
        for i in 0..n {
            let remains_in_band = phase_error_vec[i..].iter().all(|e| e.abs() <= tolerance);
            if remains_in_band {
                settling_time = Some(time_points[i]);
                break;
            }
        }

        ClosedLoopSimulationResult {
            time_points,
            setpoint_phase: setpoint_vec,
            measured_phase: measured_phase_vec,
            phase_error: phase_error_vec,
            heater_power_w: heater_power_vec,
            ambient_temp_k: amb_vec,
            max_steady_state_error: max_ss_err,
            settling_time_s: settling_time,
        }
    }
}
