//! Ornstein-Uhlenbeck Stochastic Phase Noise & Thermal Drift Trajectories.
//!
//! Models realistic physical decoherence on integrated photonic quantum circuits:
//! - Laser phase noise & optical path length fluctuations via exact discrete-time
//!   Ornstein-Uhlenbeck (OU) stationary Markov transitions.
//! - Multi-mode interferometer fidelity degradation under correlated/independent
//!   thermo-optic phase drift ensembles.

use diff_photonic_core::{Complex, MatrixC64};
use serde::{Deserialize, Serialize};
use std::f64::consts::PI;

/// Pure-Rust deterministic Xorshift64* PRNG with Box-Muller Normal(0, 1) variates.
#[derive(Clone, Debug)]
pub struct DeterministicRng {
    state: u64,
    spare: Option<f64>,
}

impl DeterministicRng {
    pub fn new(seed: u64) -> Self {
        Self {
            state: seed.max(0x9E37_79B9_7F4A_7C15),
            spare: None,
        }
    }

    #[inline]
    pub fn next_u64(&mut self) -> u64 {
        let mut x = self.state;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.state = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    #[inline]
    pub fn next_uniform(&mut self) -> f64 {
        // Uniform in (0, 1) strictly positive for safe ln()
        let v = (self.next_u64() >> 11) as f64 / ((1u64 << 53) as f64);
        v.clamp(1e-15, 1.0 - 1e-15)
    }

    /// Standard Normal(0, 1) via Box-Muller transform.
    pub fn next_normal(&mut self) -> f64 {
        if let Some(s) = self.spare.take() {
            return s;
        }
        let u1 = self.next_uniform();
        let u2 = self.next_uniform();
        let r = (-2.0 * u1.ln()).sqrt();
        let theta = 2.0 * PI * u2;
        self.spare = Some(r * theta.sin());
        r * theta.cos()
    }
}

/// Discrete-time exact Ornstein-Uhlenbeck stochastic process:
/// phi_{t+dt} = mu + (phi_t - mu)*exp(-dt/tau_c) + sigma*sqrt(1 - exp(-2*dt/tau_c)) * N(0, 1)
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct OrnsteinUhlenbeckNoise {
    pub tau_c_s: f64,
    pub sigma_rad: f64,
    pub mean_rad: f64,
}

impl OrnsteinUhlenbeckNoise {
    pub fn new(tau_c_s: f64, sigma_rad: f64) -> Self {
        Self {
            tau_c_s: tau_c_s.max(1e-15),
            sigma_rad: sigma_rad.max(0.0),
            mean_rad: 0.0,
        }
    }

    /// Creates an OU process approximating phase jitter from thermal drift bandwidth and RMS phase noise.
    pub fn from_bandwidth_hz(bandwidth_hz: f64, rms_phase_rad: f64) -> Self {
        let tau_c = 1.0 / (2.0 * PI * bandwidth_hz.max(1.0));
        Self::new(tau_c, rms_phase_rad)
    }

    /// Exact Markov transition for a single step `dt_s`.
    pub fn step(&self, current_phi: f64, dt_s: f64, rng: &mut DeterministicRng) -> f64 {
        let decay = (-dt_s / self.tau_c_s).exp();
        let diff_std = self.sigma_rad * (1.0 - (-2.0 * dt_s / self.tau_c_s).exp()).max(0.0).sqrt();
        self.mean_rad + (current_phi - self.mean_rad) * decay + diff_std * rng.next_normal()
    }

    /// Generates a full trajectory of `num_steps` samples starting from stationary distribution.
    pub fn sample_trajectory(&self, dt_s: f64, num_steps: usize, seed: u64) -> Vec<f64> {
        let mut rng = DeterministicRng::new(seed);
        let mut traj = Vec::with_capacity(num_steps);
        let mut phi = self.mean_rad + self.sigma_rad * rng.next_normal();
        for _ in 0..num_steps {
            traj.push(phi);
            phi = self.step(phi, dt_s, &mut rng);
        }
        traj
    }

    /// Evaluates Monte Carlo average unitary fidelity decay F = |Tr(U^H U_noisy)|^2 / M^2
    /// when each of the M optical modes experiences independent OU phase noise.
    pub fn evaluate_unitary_fidelity_decay(
        &self,
        target_u: &MatrixC64,
        num_trials: usize,
        dt_s: f64,
        steps_per_trial: usize,
        seed: u64,
    ) -> f64 {
        let m = target_u.rows;
        assert_eq!(target_u.cols, m);
        let mut rng = DeterministicRng::new(seed);
        let trials = num_trials.max(1);
        let mut total_fid = 0.0;

        for _ in 0..trials {
            let mut phis: Vec<f64> = (0..m)
                .map(|_| self.mean_rad + self.sigma_rad * rng.next_normal())
                .collect();
            for _ in 0..steps_per_trial {
                for p in &mut phis {
                    *p = self.step(*p, dt_s, &mut rng);
                }
            }

            // Noisy unitary: diag(exp(i * phi_k)) * U -> trace(U^H D U) = sum_{r,c} |U_{r,c}|^2 e^{i phi_r}
            let mut tr = Complex::ZERO;
            for r in 0..m {
                let phase_err = Complex::exp_i(phis[r]);
                let mut row_norm_sq = 0.0;
                for c in 0..m {
                    row_norm_sq += target_u.get(r, c).norm_sqr();
                }
                tr += phase_err * Complex::real(row_norm_sq);
            }
            let fid = tr.norm_sqr() / ((m * m) as f64);
            total_fid += fid;
        }

        total_fid / trials as f64
    }
}
