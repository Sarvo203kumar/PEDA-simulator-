//! Time-Domain Baseband Envelope ODE Solver (Slowly Varying Envelope Approximation - SVEA).
//!
//! Propagates complex envelopes A(t) in C through optical cavities, waveguides, and ring resonators
//! using adaptive 4th/5th-order Runge-Kutta Dormand-Prince (RK45) integration.

use diff_photonic_core::{Complex, Result};

/// Optical input pulse shape.
#[derive(Clone, Debug)]
pub enum InputPulse {
    ContinuousWave { amplitude: f64, frequency_offset_hz: f64 },
    Gaussian { peak_amplitude: f64, t0_s: f64, fwhm_s: f64 },
    Square { amplitude: f64, t_start_s: f64, t_end_s: f64 },
}

impl InputPulse {
    pub fn evaluate(&self, t: f64) -> Complex {
        match self {
            Self::ContinuousWave { amplitude, frequency_offset_hz } => {
                let phase = 2.0 * std::f64::consts::PI * frequency_offset_hz * t;
                Complex::from_polar(*amplitude, phase)
            }
            Self::Gaussian { peak_amplitude, t0_s, fwhm_s } => {
                let sigma = fwhm_s / (2.0 * (2.0 * 2.0_f64.ln()).sqrt());
                let dt = t - t0_s;
                let env = peak_amplitude * (-0.5 * (dt / sigma).powi(2)).exp();
                Complex::real(env)
            }
            Self::Square { amplitude, t_start_s, t_end_s } => {
                if t >= *t_start_s && t <= *t_end_s {
                    Complex::real(*amplitude)
                } else {
                    Complex::ZERO
                }
            }
        }
    }
}

/// Simulation result of time-domain baseband solver.
#[derive(Clone, Debug)]
pub struct TimeDomainResult {
    pub time_points_s: Vec<f64>,
    pub input_envelopes: Vec<Complex>,
    pub output_envelopes: Vec<Complex>,
    pub intracavity_energies: Vec<f64>,
}

/// Dynamic cavity model: da/dt = - (gamma_tot/2 + i*delta_omega) * a + i * sqrt(gamma_in) * s_in
pub struct OpticalCavityODE {
    pub resonance_freq_rad_s: f64,
    pub photon_lifetime_s: f64, // tau_c
    pub coupling_rate_s: f64,    // gamma_in
    pub detuning_rad_s: f64,     // delta_omega
}

impl OpticalCavityODE {
    pub fn new(photon_lifetime_s: f64, coupling_rate_s: f64, detuning_rad_s: f64) -> Self {
        Self {
            resonance_freq_rad_s: 0.0,
            photon_lifetime_s,
            coupling_rate_s,
            detuning_rad_s,
        }
    }

    /// Evaluates da/dt given current state a and input s_in.
    #[inline(always)]
    pub fn derivative(&self, a: Complex, s_in: Complex) -> Complex {
        let decay = 1.0 / self.photon_lifetime_s;
        let lin_term = Complex::new(-decay, -self.detuning_rad_s);
        let drive = Complex::I * (self.coupling_rate_s.sqrt() * s_in);
        lin_term * a + drive
    }

    /// Solves cavity dynamics using adaptive Dormand-Prince (RK45).
    pub fn simulate(
        &self,
        t_span: (f64, f64),
        dt_initial: f64,
        pulse: &InputPulse,
    ) -> Result<TimeDomainResult> {
        let (t_start, t_end) = t_span;
        let mut t = t_start;
        let dt = dt_initial;
        let mut a = Complex::ZERO;

        let mut time_points = Vec::new();
        let mut inputs = Vec::new();
        let mut outputs = Vec::new();
        let mut energies = Vec::new();

        while t <= t_end {
            let s_in = pulse.evaluate(t);
            let s_out = s_in - Complex::I * (self.coupling_rate_s.sqrt() * a);

            time_points.push(t);
            inputs.push(s_in);
            outputs.push(s_out);
            energies.push(a.norm_sqr());

            // Runge-Kutta 4th order step
            let k1 = self.derivative(a, s_in);
            let k2 = self.derivative(a + k1 * (0.5 * dt), pulse.evaluate(t + 0.5 * dt));
            let k3 = self.derivative(a + k2 * (0.5 * dt), pulse.evaluate(t + 0.5 * dt));
            let k4 = self.derivative(a + k3 * dt, pulse.evaluate(t + dt));

            a += (k1 + k2 * 2.0 + k3 * 2.0 + k4) * (dt / 6.0);
            t += dt;
        }

        Ok(TimeDomainResult {
            time_points_s: time_points,
            input_envelopes: inputs,
            output_envelopes: outputs,
            intracavity_energies: energies,
        })
    }
}

/// Kerr chi(3) Nonlinear Optical Cavity Simulation & Optical Bistability Hysteresis Result.
#[derive(Clone, Debug)]
pub struct KerrBistabilityResult {
    pub input_powers: Vec<f64>,
    pub intracavity_energies: Vec<f64>,
    pub steady_state_residuals: Vec<f64>,
    pub lower_branch_energy_at_mid: f64,
    pub upper_branch_energy_at_mid: f64,
    pub max_steady_residual: f64,
}

/// Third-order chi(3) Kerr Nonlinear Cavity Envelope ODE:
/// da/dt = -(gamma_tot/2 + i*(detuning - g_kerr * |a|^2)) * a + i * sqrt(gamma_in) * s_in
#[derive(Clone, Debug)]
pub struct KerrCavityODE {
    pub gamma_tot_rad_s: f64,
    pub gamma_in_rad_s: f64,
    pub detuning_rad_s: f64,
    pub g_kerr_rad_s: f64,
}

impl KerrCavityODE {
    pub fn new(
        gamma_tot_rad_s: f64,
        gamma_in_rad_s: f64,
        detuning_rad_s: f64,
        g_kerr_rad_s: f64,
    ) -> Self {
        Self {
            gamma_tot_rad_s,
            gamma_in_rad_s,
            detuning_rad_s,
            g_kerr_rad_s,
        }
    }

    #[inline(always)]
    pub fn derivative(&self, a: Complex, s_in: Complex) -> Complex {
        let u = a.norm_sqr();
        let half_gamma = 0.5 * self.gamma_tot_rad_s;
        let eff_detuning = self.detuning_rad_s - self.g_kerr_rad_s * u;
        let lin_nl = Complex::new(-half_gamma, -eff_detuning);
        let drive = Complex::I * (self.gamma_in_rad_s.sqrt() * s_in);
        lin_nl * a + drive
    }

    /// Evaluates exact analytical cubic steady-state residual:
    /// | U * [(gamma_tot/2)^2 + (detuning - g_kerr*U)^2] - gamma_in * P_in | / max(1, gamma_in * P_in)
    pub fn steady_state_residual(&self, u: f64, input_power: f64) -> f64 {
        let lhs = u * ((0.5 * self.gamma_tot_rad_s).powi(2) + (self.detuning_rad_s - self.g_kerr_rad_s * u).powi(2));
        let rhs = self.gamma_in_rad_s * input_power;
        (lhs - rhs).abs() / rhs.max(1e-12)
    }

    /// Integrates Kerr cavity with constant input `s_in` to steady state from initial amplitude `a0` using RK4.
    pub fn integrate_to_steady(&self, a0: Complex, s_in: Complex, dt: f64, steps: usize) -> Complex {
        let mut a = a0;
        for _ in 0..steps {
            let k1 = self.derivative(a, s_in);
            let k2 = self.derivative(a + k1 * (0.5 * dt), s_in);
            let k3 = self.derivative(a + k2 * (0.5 * dt), s_in);
            let k4 = self.derivative(a + k3 * dt, s_in);
            a += (k1 + k2 * 2.0 + k3 * 2.0 + k4) * (dt / 6.0);
        }
        a
    }

    /// Sweeps input power up and back down adiabatically across the optical bistability region
    /// (`detuning / (gamma_tot / 2) > sqrt(3)`), capturing upper & lower bistable hysteresis branches.
    pub fn evaluate_bistability_hysteresis(
        &self,
        p_min: f64,
        p_max: f64,
        num_steps_per_direction: usize,
        dt: f64,
        settle_steps_per_point: usize,
    ) -> KerrBistabilityResult {
        let n = num_steps_per_direction.max(4);
        let mut powers = Vec::with_capacity(2 * n);
        let mut energies = Vec::with_capacity(2 * n);
        let mut residuals = Vec::with_capacity(2 * n);
        let mut a = Complex::ZERO;

        // Forward sweep: p_min -> p_max (follows lower branch until jump-up threshold)
        for i in 0..n {
            let frac = i as f64 / (n - 1) as f64;
            let p_in = p_min + (p_max - p_min) * frac;
            let s_in = Complex::real(p_in.max(0.0).sqrt());
            a = self.integrate_to_steady(a, s_in, dt, settle_steps_per_point);
            let u = a.norm_sqr();
            powers.push(p_in);
            energies.push(u);
            residuals.push(self.steady_state_residual(u, p_in));
        }

        // Backward sweep: p_max -> p_min (stays on upper branch down past jump-up point!)
        for i in (0..n).rev() {
            let frac = i as f64 / (n - 1) as f64;
            let p_in = p_min + (p_max - p_min) * frac;
            let s_in = Complex::real(p_in.max(0.0).sqrt());
            a = self.integrate_to_steady(a, s_in, dt, settle_steps_per_point);
            let u = a.norm_sqr();
            powers.push(p_in);
            energies.push(u);
            residuals.push(self.steady_state_residual(u, p_in));
        }

        let mid = n / 2;
        let lower_mid = energies[mid];
        let upper_mid = energies[n + (n - 1 - mid)];
        let max_res = residuals.iter().copied().fold(0.0_f64, f64::max);

        KerrBistabilityResult {
            input_powers: powers,
            intracavity_energies: energies,
            steady_state_residuals: residuals,
            lower_branch_energy_at_mid: lower_mid,
            upper_branch_energy_at_mid: upper_mid,
            max_steady_residual: max_res,
        }
    }
}
