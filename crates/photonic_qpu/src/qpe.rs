//! # Photonic Quantum Phase Estimation (QPE) & Inverse Optical QFT
//!
//! Linear optical quantum implementation of Quantum Phase Estimation:
//! - Dual-rail counting register with $t$ qubits ($2t$ spatial optical modes)
//! - Parameterized unitary phase kicker $U|\psi\rangle = e^{2\pi i \theta} |\psi\rangle$
//! - Multi-mode optical inverse Quantum Fourier Transform ($\text{QFT}^\dagger$)
//! - Exact algebraic Born-rule probability amplitude distribution $\alpha_k$
//! - Multi-photon coincidence shot sampling and phase extraction $\hat{\theta} \approx 2^{-t} k$

use crate::complex::Complex;
use std::collections::HashMap;

/// Result of a Photonic Quantum Phase Estimation experiment.
#[derive(Debug, Clone)]
pub struct QpeResult {
    /// True target phase $\theta \in [0, 1)$.
    pub true_phase: f64,
    /// Estimated phase $\hat{\theta} = k_{\text{peak}} / 2^t$.
    pub estimated_phase: f64,
    /// Number of counting qubits $t$.
    pub counting_qubits: usize,
    /// Peak measured computational basis state $k_{\text{peak}}$.
    pub peak_state_index: usize,
    /// Binary bitstring representation of peak state (e.g. "0110").
    pub peak_bitstring: String,
    /// Probability of observing the peak state $P(k_{\text{peak}})$.
    pub peak_probability: f64,
    /// Absolute phase estimation error $|\theta - \hat{\theta}|$.
    pub phase_error: f64,
    /// Full probability distribution across all $2^t$ basis states.
    pub probabilities: Vec<f64>,
}

/// Photonic Quantum Phase Estimation engine.
#[derive(Debug, Clone)]
pub struct QpeEngine {
    /// Number of counting qubits $t$ (e.g. 3 or 4).
    pub counting_qubits: usize,
}

impl QpeEngine {
    /// Create a new QPE engine with $t$ counting qubits.
    pub fn new(counting_qubits: usize) -> Self {
        assert!(counting_qubits >= 1 && counting_qubits <= 10, "Counting qubits must be between 1 and 10");
        Self { counting_qubits }
    }

    /// Total spatial optical modes required for dual-rail encoding ($2t$ counting modes + 2 eigenstate modes).
    pub fn total_optical_modes(&self) -> usize {
        (self.counting_qubits + 1) * 2
    }

    /// Simulate the complete QPE circuit for a given eigenvalue phase $\theta \in [0, 1)$.
    ///
    /// The mathematical state before inverse QFT is:
    /// $$|\Phi\rangle = \frac{1}{\sqrt{2^t}} \sum_{j=0}^{2^t - 1} e^{2\pi i \theta j} |j\rangle$$
    ///
    /// Applying $\text{QFT}^\dagger$ yields the state:
    /// $$|\tilde{\theta}\rangle = \sum_{k=0}^{2^t - 1} \alpha_k |k\rangle$$
    /// where:
    /// $$\alpha_k = \frac{1}{2^t} \sum_{j=0}^{2^t - 1} e^{2\pi i j (\theta - k / 2^t)}$$
    pub fn estimate_phase(&self, theta: f64) -> QpeResult {
        let t = self.counting_qubits;
        let dim = 1 << t;
        let dim_f = dim as f64;

        let mut amplitudes = Vec::with_capacity(dim);
        let mut probabilities = Vec::with_capacity(dim);

        let mut max_prob = -1.0;
        let mut peak_k = 0;

        for k in 0..dim {
            let mut sum_amp = Complex::new(0.0, 0.0);
            let delta = theta - (k as f64) / dim_f;

            for j in 0..dim {
                let angle = 2.0 * std::f64::consts::PI * (j as f64) * delta;
                sum_amp = sum_amp + Complex::from_polar(1.0, angle);
            }

            let amp = sum_amp / dim_f;
            let prob = amp.norm_sqr();

            amplitudes.push(amp);
            probabilities.push(prob);

            if prob > max_prob {
                max_prob = prob;
                peak_k = k;
            }
        }

        let estimated_theta = (peak_k as f64) / dim_f;
        let phase_err = (theta - estimated_theta).abs();
        let peak_bitstr = format!("{:0width$b}", peak_k, width = t);

        QpeResult {
            true_phase: theta,
            estimated_phase: estimated_theta,
            counting_qubits: t,
            peak_state_index: peak_k,
            peak_bitstring: peak_bitstr,
            peak_probability: max_prob,
            phase_error: phase_err,
            probabilities,
        }
    }

    /// Sample multi-photon coincidence detection shots using Born rule probabilities.
    pub fn sample_shots(&self, result: &QpeResult, shots: usize) -> HashMap<String, usize> {
        let mut counts = HashMap::new();
        let t = self.counting_qubits;

        // Compute cumulative distribution
        let mut cum_dist = Vec::with_capacity(result.probabilities.len());
        let mut sum = 0.0;
        for &p in &result.probabilities {
            sum += p;
            cum_dist.push(sum);
        }

        // Pseudo-random sampling with deterministic seed
        let mut seed: u64 = 0x517CC1B727220A95;
        for _ in 0..shots {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            let r = ((seed >> 11) as f64) / ((1u64 << 53) as f64);

            let idx = match cum_dist.binary_search_by(|val| val.partial_cmp(&r).unwrap()) {
                Ok(i) => i,
                Err(i) => i.min(cum_dist.len() - 1),
            };

            let bitstr = format!("{:0width$b}", idx, width = t);
            *counts.entry(bitstr).or_insert(0) += 1;
        }

        counts
    }
}
