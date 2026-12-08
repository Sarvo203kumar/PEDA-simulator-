//! Integrated Nonlinear Quantum Light Sources (SFWM & SPDC).
//!
//! Models on-chip photon pair generation via:
//! - Spontaneous Four-Wave Mixing (SFWM) in micro-ring resonators and nonlinear waveguides (Si / Si3N4).
//! - Spontaneous Parametric Down-Conversion (SPDC) in second-order chi(2) waveguides (PPLN).
//! Computes Joint Spectral Amplitude (JSA), Joint Spectral Intensity (JSI),
//! Schmidt singular-value mode decomposition, and heralded single-photon spectral purity.

use diff_photonic_core::Complex;
use serde::{Deserialize, Serialize};
use std::f64::consts::PI;

/// Joint Spectral Amplitude (JSA) representing the biphoton wavepacket.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct JointSpectralAmplitude {
    pub omega_s: Vec<f64>, // Signal angular frequencies [rad/s]
    pub omega_i: Vec<f64>, // Idler angular frequencies [rad/s]
    pub matrix_re: Vec<Vec<f64>>,
    pub matrix_im: Vec<Vec<f64>>,
    pub spectral_purity: f64,
    pub schmidt_number_k: f64,
}

impl JointSpectralAmplitude {
    pub fn new(
        omega_s: Vec<f64>,
        omega_i: Vec<f64>,
        matrix: Vec<Vec<Complex>>,
    ) -> Self {
        let n_s = omega_s.len();
        let n_i = omega_i.len();

        let mut matrix_re = vec![vec![0.0; n_i]; n_s];
        let mut matrix_im = vec![vec![0.0; n_i]; n_s];

        let mut total_norm = 0.0;
        for s in 0..n_s {
            for i in 0..n_i {
                let val = matrix[s][i];
                matrix_re[s][i] = val.re;
                matrix_im[s][i] = val.im;
                total_norm += val.norm_sqr();
            }
        }

        // Normalize JSA: \iint |f(ws, wi)|^2 = 1
        let norm_factor = total_norm.max(1e-15).sqrt();
        for s in 0..n_s {
            for i in 0..n_i {
                matrix_re[s][i] /= norm_factor;
                matrix_im[s][i] /= norm_factor;
            }
        }

        // Compute Schmidt decomposition purity P = Tr((J J^\dagger)^2)
        // Construct M = J * J^\dagger (dimension n_s x n_s)
        let mut purity = 0.0;
        let mut m_matrix = vec![vec![Complex::ZERO; n_s]; n_s];

        for r1 in 0..n_s {
            for r2 in 0..n_s {
                let mut sum = Complex::ZERO;
                for c in 0..n_i {
                    let j1 = Complex::new(matrix_re[r1][c], matrix_im[r1][c]);
                    let j2 = Complex::new(matrix_re[r2][c], matrix_im[r2][c]);
                    sum = sum + j1 * j2.conj();
                }
                m_matrix[r1][r2] = sum;
            }
        }

        // Tr(M^2) = \sum_{r1, r2} |M_{r1, r2}|^2
        for r1 in 0..n_s {
            for r2 in 0..n_s {
                purity += m_matrix[r1][r2].norm_sqr();
            }
        }

        purity = purity.clamp(0.0, 1.0);
        let schmidt_k = if purity > 1e-12 { 1.0 / purity } else { 1e12 };

        Self {
            omega_s,
            omega_i,
            matrix_re,
            matrix_im,
            spectral_purity: purity,
            schmidt_number_k: schmidt_k,
        }
    }

    /// Returns the Joint Spectral Intensity (JSI) 2D array: $|f(\omega_s, \omega_i)|^2$.
    pub fn joint_spectral_intensity(&self) -> Vec<Vec<f64>> {
        let n_s = self.omega_s.len();
        let n_i = self.omega_i.len();
        let mut jsi = vec![vec![0.0; n_i]; n_s];
        for s in 0..n_s {
            for i in 0..n_i {
                let re = self.matrix_re[s][i];
                let im = self.matrix_im[s][i];
                jsi[s][i] = re * re + im * im;
            }
        }
        jsi
    }
}

/// Spontaneous Four-Wave Mixing (SFWM) Micro-Ring Resonator Source.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SfwmRingSource {
    pub radius_m: f64,
    pub pump_wavelength_m: f64,
    pub q_factor: f64,
    pub n_eff: f64,
    pub n_g: f64,
    pub gamma_nl: f64, // Nonlinear parameter [1 / (W * m)]
    pub pump_pulse_duration_s: f64,
}

impl SfwmRingSource {
    pub fn new(radius_m: f64, pump_wavelength_m: f64) -> Self {
        Self {
            radius_m,
            pump_wavelength_m,
            q_factor: 50_000.0,
            n_eff: 2.445,
            n_g: 4.20,
            gamma_nl: 250.0, // Typical crystalline silicon strip waveguide
            pump_pulse_duration_s: 2.0e-12, // 2 ps Gaussian pump pulse
        }
    }

    pub fn with_q_factor(mut self, q: f64) -> Self {
        self.q_factor = q.max(100.0);
        self
    }

    pub fn with_pulse_duration(mut self, duration_s: f64) -> Self {
        self.pump_pulse_duration_s = duration_s.max(1e-15);
        self
    }

    /// Computes Free Spectral Range (FSR) in angular frequency: \Delta \omega = 2\pi c / (n_g * 2\pi R).
    pub fn fsr_rad_s(&self) -> f64 {
        let c = 299_792_458.0;
        c / (self.n_g * self.radius_m)
    }

    /// Computes resonance linewidth: \Gamma = \omega_0 / Q.
    pub fn ring_linewidth_rad_s(&self) -> f64 {
        let c = 299_792_458.0;
        let omega_0 = 2.0 * PI * c / self.pump_wavelength_m;
        omega_0 / self.q_factor
    }

    /// Evaluates ring Lorentzian resonance enhancement function:
    /// l(\omega, \omega_0) = \frac{\Gamma / 2}{i(\omega - \omega_0) + \Gamma / 2}
    fn lorentzian(omega: f64, omega_0: f64, gamma: f64) -> Complex {
        let delta = omega - omega_0;
        let half_g = gamma * 0.5;
        let denom = Complex::new(half_g, delta);
        Complex::new(half_g, 0.0) / denom
    }

    /// Computes the 2D Joint Spectral Amplitude (JSA) across signal and idler frequency spans.
    pub fn compute_jsa(&self, num_points: usize, span_linewidths: f64) -> JointSpectralAmplitude {
        let c = 299_792_458.0;
        let omega_p0 = 2.0 * PI * c / self.pump_wavelength_m;
        let fsr = self.fsr_rad_s();
        let gamma_ring = self.ring_linewidth_rad_s();

        // Signal is one FSR above, Idler is one FSR below
        let omega_s0 = omega_p0 + fsr;
        let omega_i0 = omega_p0 - fsr;

        let half_span = span_linewidths * gamma_ring;
        let mut omega_s = Vec::with_capacity(num_points);
        let mut omega_i = Vec::with_capacity(num_points);

        for step in 0..num_points {
            let frac = step as f64 / (num_points - 1).max(1) as f64;
            omega_s.push(omega_s0 - half_span + 2.0 * half_span * frac);
            omega_i.push(omega_i0 - half_span + 2.0 * half_span * frac);
        }

        // Pump pulse bandwidth in frequency domain: \sigma_p = 2 / \tau_p
        let sigma_p = 2.0 / self.pump_pulse_duration_s;

        let mut jsa_mat = vec![vec![Complex::ZERO; num_points]; num_points];

        for s in 0..num_points {
            let ws = omega_s[s];
            let l_s = Self::lorentzian(ws, omega_s0, gamma_ring);

            for i in 0..num_points {
                let wi = omega_i[i];
                let l_i = Self::lorentzian(wi, omega_i0, gamma_ring);

                // Energy conservation pump envelope: \alpha(\omega_s + \omega_i)
                // For degenerate pump: 2 \omega_p = \omega_s + \omega_i
                let delta_omega_pump = (ws + wi) - 2.0 * omega_p0;
                let pump_env = (-delta_omega_pump.powi(2) / (2.0 * sigma_p.powi(2))).exp();

                let val = Complex::new(pump_env, 0.0) * l_s * l_i;
                jsa_mat[s][i] = val;
            }
        }

        JointSpectralAmplitude::new(omega_s, omega_i, jsa_mat)
    }
}

/// Spontaneous Parametric Down-Conversion (SPDC) chi(2) Waveguide Source (e.g. PPLN with QPM).
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SpdcWaveguideSource {
    pub length_m: f64,
    pub poling_period_m: f64,
    pub pump_wavelength_m: f64,
    pub pump_pulse_duration_s: f64,
    pub n_p: f64,
    pub n_s: f64,
    pub n_i: f64,
    pub ng_p: f64,
    pub ng_s: f64,
    pub ng_i: f64,
}

impl SpdcWaveguideSource {
    /// Creates a PPLN chi(2) Type-0 SPDC source at 775 nm pump -> 1550 nm degenerate photon pairs,
    /// automatically matching the Quasi-Phase-Matching (QPM) poling period at degenerate resonance.
    pub fn ppln_default(length_m: f64, pump_wavelength_m: f64) -> Self {
        let c = 299_792_458.0;
        let omega_p0 = 2.0 * PI * c / pump_wavelength_m;
        let omega_s0 = 0.5 * omega_p0;
        let omega_i0 = 0.5 * omega_p0;
        let n_p = 2.178;
        let n_s = 2.138;
        let n_i = 2.138;
        let delta_k0 = (n_p * omega_p0 - n_s * omega_s0 - n_i * omega_i0) / c;
        let lambda_qpm = (2.0 * PI / delta_k0.abs().max(1e-6)).max(1e-7);

        Self {
            length_m,
            poling_period_m: lambda_qpm,
            pump_wavelength_m,
            pump_pulse_duration_s: 1.5e-12,
            n_p,
            n_s,
            n_i,
            ng_p: 2.24,
            ng_s: 2.18,
            ng_i: 2.18,
        }
    }

    pub fn with_group_indices(mut self, ng_p: f64, ng_s: f64, ng_i: f64) -> Self {
        self.ng_p = ng_p;
        self.ng_s = ng_s;
        self.ng_i = ng_i;
        self
    }

    pub fn with_pulse_duration(mut self, duration_s: f64) -> Self {
        self.pump_pulse_duration_s = duration_s.max(1e-15);
        self
    }

    #[inline]
    fn sinc(x: f64) -> f64 {
        if x.abs() < 1e-8 {
            1.0 - x * x / 6.0
        } else {
            x.sin() / x
        }
    }

    /// Evaluates phase mismatch \Delta\beta at (omega_s, omega_i) in rad/m.
    pub fn phase_mismatch(&self, omega_s: f64, omega_i: f64) -> f64 {
        let c = 299_792_458.0;
        let omega_p0 = 2.0 * PI * c / self.pump_wavelength_m;
        let omega_s0 = 0.5 * omega_p0;
        let omega_i0 = 0.5 * omega_p0;
        let omega_p = omega_s + omega_i;

        let kp = (self.n_p * omega_p0 + self.ng_p * (omega_p - omega_p0)) / c;
        let ks = (self.n_s * omega_s0 + self.ng_s * (omega_s - omega_s0)) / c;
        let ki = (self.n_i * omega_i0 + self.ng_i * (omega_i - omega_i0)) / c;
        let k_qpm = 2.0 * PI / self.poling_period_m;

        kp - ks - ki - k_qpm
    }

    /// Computes 2D JSA f(ws, wi) = alpha(ws + wi) * sinc(Delta_beta * L / 2) * exp(i * Delta_beta * L / 2).
    pub fn compute_jsa(&self, num_points: usize, bandwidth_rad_s: f64) -> JointSpectralAmplitude {
        let c = 299_792_458.0;
        let omega_p0 = 2.0 * PI * c / self.pump_wavelength_m;
        let omega_s0 = 0.5 * omega_p0;
        let omega_i0 = 0.5 * omega_p0;

        let half_span = 0.5 * bandwidth_rad_s;
        let mut omega_s = Vec::with_capacity(num_points);
        let mut omega_i = Vec::with_capacity(num_points);

        for step in 0..num_points {
            let frac = step as f64 / (num_points - 1).max(1) as f64;
            omega_s.push(omega_s0 - half_span + 2.0 * half_span * frac);
            omega_i.push(omega_i0 - half_span + 2.0 * half_span * frac);
        }

        let sigma_p = 2.0 / self.pump_pulse_duration_s;
        let mut jsa_mat = vec![vec![Complex::ZERO; num_points]; num_points];

        for (s, &ws) in omega_s.iter().enumerate() {
            for (i, &wi) in omega_i.iter().enumerate() {
                let d_omega_p = (ws + wi) - omega_p0;
                let pump_env = (-d_omega_p * d_omega_p / (2.0 * sigma_p * sigma_p)).exp();

                let db_half_l = 0.5 * self.phase_mismatch(ws, wi) * self.length_m;
                let pm_amp = Self::sinc(db_half_l);
                let phi = Complex::from_polar(pm_amp, db_half_l);

                jsa_mat[s][i] = Complex::new(pump_env, 0.0) * phi;
            }
        }

        JointSpectralAmplitude::new(omega_s, omega_i, jsa_mat)
    }
}
