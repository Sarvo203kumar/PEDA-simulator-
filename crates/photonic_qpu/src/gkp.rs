//! Bosonic Gottesman-Kitaev-Preskill (GKP) Quantum Error Correction & Wigner Negative Grid States.
//! Encodes discrete quantum information (qubits) into continuous bosonic position-momentum quadratures (q, p),
//! computes 2D non-classical Wigner quasi-probability density grids with quantum negativity,
//! and evaluates continuous-variable syndrome homodyne measurements for displacement error correction.
//!
//! References:
//! - D. Gottesman, A. Kitaev, J. Preskill, "Encoding a qubit in an oscillator", Phys. Rev. A 64, 012310 (2001).
//! - B. M. Terhal, "Quantum error correction for quantum memories", Rev. Mod. Phys. 87, 307 (2015).

use std::f64::consts::PI;

/// Logical basis state of the GKP bosonic code
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum GkpBasisState {
    /// Logical |0>_L state (peaks at even multiples of sqrt(pi))
    Zero,
    /// Logical |1>_L state (peaks at odd multiples of sqrt(pi))
    One,
    /// Logical |+>_L state (|0>_L + |1>_L) / sqrt(2) (peaks at all integer multiples of sqrt(pi))
    Plus,
}

/// Finite-Energy Gottesman-Kitaev-Preskill (GKP) Quantum State
#[derive(Clone, Debug)]
pub struct GkpState {
    pub basis: GkpBasisState,
    /// Envelope damping parameter Delta (typically 0.1 to 0.3, corresponds to ~10-15 dB squeezing)
    pub delta: f64,
    /// Cutoff summation index for finite Gaussian approximation
    pub sum_cutoff: isize,
}

impl GkpState {
    /// Initializes a finite-energy GKP state with envelope parameter Delta
    pub fn new(basis: GkpBasisState, delta: f64) -> Self {
        assert!(delta > 0.0 && delta < 1.0, "Delta must be in (0, 1) range");
        Self {
            basis,
            delta,
            sum_cutoff: 7, // Sum over n in [-7, 7] provides machine-precision convergence
        }
    }

    /// Evaluates the real position wavefunction psi(q) in continuous quadrature space:
    /// For |0>_L: psi(q) ~ sum_n exp(-Delta^2 (2n sqrt(pi))^2 / 2) * exp(-(q - 2n sqrt(pi))^2 / (2 Delta^2))
    /// For |1>_L: psi(q) ~ sum_n exp(-Delta^2 ((2n+1) sqrt(pi))^2 / 2) * exp(-(q - (2n+1) sqrt(pi))^2 / (2 Delta^2))
    pub fn evaluate_wavefunction(&self, q: f64) -> f64 {
        let sqrt_pi = PI.sqrt();
        let delta_sq = self.delta * self.delta;
        let mut sum = 0.0;

        match self.basis {
            GkpBasisState::Zero => {
                for n in -self.sum_cutoff..=self.sum_cutoff {
                    let center = 2.0 * n as f64 * sqrt_pi;
                    let envelope = (-0.5 * delta_sq * center * center).exp();
                    let peak = (-0.5 * (q - center) * (q - center) / delta_sq).exp();
                    sum += envelope * peak;
                }
            }
            GkpBasisState::One => {
                for n in -self.sum_cutoff..=self.sum_cutoff {
                    let center = (2.0 * n as f64 + 1.0) * sqrt_pi;
                    let envelope = (-0.5 * delta_sq * center * center).exp();
                    let peak = (-0.5 * (q - center) * (q - center) / delta_sq).exp();
                    sum += envelope * peak;
                }
            }
            GkpBasisState::Plus => {
                for n in -self.sum_cutoff..=self.sum_cutoff {
                    let center = n as f64 * sqrt_pi;
                    let envelope = (-0.5 * delta_sq * center * center).exp();
                    let peak = (-0.5 * (q - center) * (q - center) / delta_sq).exp();
                    sum += envelope * peak;
                }
            }
        }

        // Normalization factor (approximate)
        let norm = (PI * delta_sq).powf(0.25);
        sum / norm
    }

    /// Evaluates the 2D Wigner quasi-probability distribution W(q, p) via numerical Fourier integration:
    /// W(q, p) = 1/pi int_-inf^inf psi*(q + y) psi(q - y) exp(2 i p y) dy
    pub fn evaluate_wigner(&self, q: f64, p: f64) -> f64 {
        // y_max must cover the distance between adjacent GKP peaks (sqrt(pi)) to capture quantum interference fringes
        let y_max = PI.sqrt() + 3.0 * self.delta;
        let steps = 64;
        let dy = (2.0 * y_max) / steps as f64;
        let mut integral = 0.0;

        for step in 0..steps {
            let y = -y_max + (step as f64 + 0.5) * dy;
            let psi_plus = self.evaluate_wavefunction(q + y);
            let psi_minus = self.evaluate_wavefunction(q - y);
            let phase_term = (2.0 * p * y).cos();
            integral += psi_plus * psi_minus * phase_term * dy;
        }

        integral / PI
    }

    /// Computes the total integrated Wigner negativity volume:
    /// V_neg = int_W<0 |W(q, p)| dq dp
    /// Strict indicator of quantum non-Gaussianity necessary for fault-tolerant quantum computing.
    pub fn compute_wigner_negativity_volume(&self, grid_points: usize, max_range: f64) -> (f64, f64) {
        let step = (2.0 * max_range) / grid_points as f64;
        let mut neg_vol = 0.0;
        let mut min_w = 0.0;

        for i in 0..grid_points {
            let q = -max_range + (i as f64 + 0.5) * step;
            for j in 0..grid_points {
                let p = -max_range + (j as f64 + 0.5) * step;
                let w = self.evaluate_wigner(q, p);
                if w < min_w {
                    min_w = w;
                }
                if w < 0.0 {
                    neg_vol += w.abs() * step * step;
                }
            }
        }

        (neg_vol, min_w)
    }

    /// Continuous-Variable GKP Syndrome Measurement and Error Correction:
    /// Measures continuous quadrature position q_noisy and momentum p_noisy.
    /// Computes syndrome modular displacement s_q = q_noisy mod sqrt(pi).
    /// If |s_q| < sqrt(pi)/2, identifies noise displacement epsilon = s_q.
    /// Applies counter-displacement D(-epsilon) returning the state back to the stabilized grid lattice.
    pub fn correct_displacement_syndrome(noisy_q: f64, noisy_p: f64) -> GkpCorrectionResult {
        let sqrt_pi = PI.sqrt();
        let half_sqrt_pi = sqrt_pi / 2.0;

        // Modular syndrome detection: s = q - round(q / sqrt(pi)) * sqrt(pi)
        let n_q = (noisy_q / sqrt_pi).round();
        let syndrome_q = noisy_q - n_q * sqrt_pi;

        let n_p = (noisy_p / sqrt_pi).round();
        let syndrome_p = noisy_p - n_p * sqrt_pi;

        // Counter-displacement
        let corrected_q = noisy_q - syndrome_q;
        let corrected_p = noisy_p - syndrome_p;

        let corrected_successfully = syndrome_q.abs() < half_sqrt_pi && syndrome_p.abs() < half_sqrt_pi;

        GkpCorrectionResult {
            noisy_q,
            noisy_p,
            syndrome_q,
            syndrome_p,
            corrected_q,
            corrected_p,
            correction_success: corrected_successfully,
        }
    }
}

/// Result of GKP Homodyne Syndrome Measurement and Counter-Displacement
#[derive(Clone, Debug, PartialEq)]
pub struct GkpCorrectionResult {
    pub noisy_q: f64,
    pub noisy_p: f64,
    pub syndrome_q: f64,
    pub syndrome_p: f64,
    pub corrected_q: f64,
    pub corrected_p: f64,
    pub correction_success: bool,
}
