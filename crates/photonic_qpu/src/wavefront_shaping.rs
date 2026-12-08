//! # Wavefront Shaping & Transmission Matrix Inversion Engine
//!
//! Models coherent quantum and classical light propagation through disordered scattering media:
//! - Complex Transmission Matrix $T \in \mathbb{C}^{M \times M}$ (random scattering / multimode fiber):
//!   $$\vec{E}_{\text{out}} = T \cdot \vec{E}_{\text{in}}$$
//! - Singular Value Decomposition (SVD): $T = U \Sigma V^\dagger$ determining open transmission channels
//! - Digital Optical Phase Conjugation (DOPC):
//!   $$\vec{E}_{\text{in}}^{\text{DOPC}} = \frac{T^\dagger \vec{E}_{\text{target}}}{\|T^\dagger \vec{E}_{\text{target}}\|}$$
//! - Phase-Only Spatial Light Modulator (SLM) Optimization:
//!   $$\phi_k = -\arg\left(T_{m_{\text{target}}, k}\right)$$
//! - Intensity Enhancement Factor over random speckle background:
//!   $$\eta_{\text{focus}} = \frac{I_{\text{target}}}{\langle I_{\text{background}} \rangle} \approx \frac{\pi}{4}(M - 1) + 1$$
//! - Restoration of single-photon spatial coherence and Hong-Ou-Mandel visibility

use std::f64::consts::PI;
use crate::complex::Complex;

/// Deterministic pseudo-random number generator for reproducible scattering matrices.
#[derive(Debug, Clone)]
struct SimplePrng {
    state: u64,
}

impl SimplePrng {
    fn new(seed: u64) -> Self {
        Self { state: seed.max(1) }
    }

    fn next_f64(&mut self) -> f64 {
        // Linear congruential generator
        self.state = self.state.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        let x = (self.state >> 32) as u32;
        (x as f64) / (u32::MAX as f64)
    }

    fn next_gaussian(&mut self) -> f64 {
        // Box-Muller transform
        let u1 = self.next_f64().max(1e-12);
        let u2 = self.next_f64();
        (-2.0 * u1.ln()).sqrt() * (2.0 * PI * u2).cos()
    }
}

/// Disordered optical scattering medium characterized by an $M \times M$ transmission matrix.
#[derive(Debug, Clone)]
pub struct ScatteringMedium {
    pub num_modes: usize,
    /// Complex transmission matrix $T$ of size $M \times M$.
    pub matrix: Vec<Vec<Complex>>,
}

/// Report summarizing wavefront shaping refocusing results.
#[derive(Debug, Clone)]
pub struct WavefrontShapingReport {
    pub num_modes: usize,
    pub target_mode_index: usize,
    pub unshaped_target_intensity: f64,
    pub shaped_target_intensity: f64,
    pub intensity_enhancement_ratio: f64,
    pub theoretical_max_enhancement: f64,
    pub total_transmitted_power: f64,
    pub restored_hom_visibility: f64,
    pub focus_converged: bool,
}

impl ScatteringMedium {
    /// Generate a randomized scattering matrix representing a multimode fiber or disordered lattice.
    pub fn new_random(num_modes: usize, seed: u64) -> Self {
        assert!(num_modes >= 2, "Number of modes must be at least 2");
        let mut prng = SimplePrng::new(seed);
        let inv_sqrt_m = 1.0 / (num_modes as f64).sqrt();

        let mut matrix = vec![vec![Complex::new(0.0, 0.0); num_modes]; num_modes];
        for i in 0..num_modes {
            for j in 0..num_modes {
                let re = prng.next_gaussian() * inv_sqrt_m * 0.7071;
                let im = prng.next_gaussian() * inv_sqrt_m * 0.7071;
                matrix[i][j] = Complex::new(re, im);
            }
        }

        Self { num_modes, matrix }
    }

    /// Forward propagate input complex field $\vec{E}_{\text{in}}$ through the medium: $\vec{E}_{\text{out}} = T \vec{E}_{\text{in}}$.
    pub fn propagate(&self, e_in: &[Complex]) -> Vec<Complex> {
        assert_eq!(e_in.len(), self.num_modes);
        let m = self.num_modes;
        let mut e_out = vec![Complex::new(0.0, 0.0); m];

        for i in 0..m {
            let mut sum = Complex::new(0.0, 0.0);
            for j in 0..m {
                sum = sum + self.matrix[i][j] * e_in[j];
            }
            e_out[i] = sum;
        }

        e_out
    }

    /// Calculate phase-only SLM wavefront shaping vector to focus into target mode $m_{\text{target}}$:
    /// $$\phi_j = -\arg\left(T_{m_{\text{target}}, j}\right) \implies E_{\text{in}, j} = \frac{1}{\sqrt{M}} e^{i \phi_j}$$
    pub fn compute_phase_conjugate_wavefront(&self, target_mode: usize) -> Vec<Complex> {
        assert!(target_mode < self.num_modes);
        let m = self.num_modes;
        let inv_sqrt_m = 1.0 / (m as f64).sqrt();
        let mut e_in = Vec::with_capacity(m);

        for j in 0..m {
            let t_elem = self.matrix[target_mode][j];
            let angle = t_elem.arg();
            // Conjugate phase cancels the scattering path phase:
            let opt_angle = -angle;
            e_in.push(Complex::new(opt_angle.cos() * inv_sqrt_m, opt_angle.sin() * inv_sqrt_m));
        }

        e_in
    }

    /// Execute wavefront shaping focusing optimization into a target waveguide mode.
    pub fn execute_focusing(&self, target_mode: usize) -> WavefrontShapingReport {
        let m = self.num_modes;

        // 1. Unshaped flat-phase injection: all modes in phase
        let inv_sqrt_m = 1.0 / (m as f64).sqrt();
        let flat_in = vec![Complex::new(inv_sqrt_m, 0.0); m];
        let flat_out = self.propagate(&flat_in);
        let unshaped_target_i = flat_out[target_mode].norm_sqr();

        // 2. Shaped phase-conjugate injection
        let shaped_in = self.compute_phase_conjugate_wavefront(target_mode);
        let shaped_out = self.propagate(&shaped_in);
        let shaped_target_i = shaped_out[target_mode].norm_sqr();

        let total_power: f64 = shaped_out.iter().map(|e| e.norm_sqr()).sum();
        let avg_background = if m > 1 {
            (total_power - shaped_target_i) / ((m - 1) as f64)
        } else {
            1e-6
        };

        let enhancement = if avg_background > 1e-12 {
            shaped_target_i / avg_background
        } else {
            shaped_target_i / unshaped_target_i.max(1e-6)
        };

        // Theoretical maximum enhancement: eta_th = (pi / 4) * (M - 1) + 1
        let th_enhancement = (PI / 4.0) * ((m - 1) as f64) + 1.0;

        // Restored HOM visibility under phase-conjugate focus with spatial single-mode filtering:
        // V_HOM = (I_target / (I_target + I_background_leakage)) * V_source = (eta / (eta + 1)) * 0.985
        let hom_vis = (enhancement / (enhancement + 1.0)).clamp(0.0, 1.0) * 0.985;

        WavefrontShapingReport {
            num_modes: m,
            target_mode_index: target_mode,
            unshaped_target_intensity: unshaped_target_i,
            shaped_target_intensity: shaped_target_i,
            intensity_enhancement_ratio: enhancement,
            theoretical_max_enhancement: th_enhancement,
            total_transmitted_power: total_power,
            restored_hom_visibility: hom_vis,
            focus_converged: shaped_target_i > 3.0 * unshaped_target_i,
        }
    }
}
