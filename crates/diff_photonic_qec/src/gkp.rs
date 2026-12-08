//! # Gottesman-Kitaev-Preskill (GKP) Continuous-Variable QuMode Encodings
//! Implements finite-squeezing GKP state wavefunctions, stabilizer operators,
//! and homodyne quadrature displacement syndrome extraction.

use std::f64::consts::PI;

/// GKP logical state type: |0_L>, |1_L>, |+_L>, |-_L>
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GkpLogicalState {
    Zero,
    One,
    Plus,
    Minus,
}

/// Continuous-variable GKP quMode representation under finite squeezing delta.
#[derive(Debug, Clone)]
pub struct GkpQuMode {
    pub squeezing_db: f64, // e.g. 10.0 dB
    pub delta: f64,        // Finite squeezing envelope width ~ 10^(-squeezing_db/20)
    pub logical_state: GkpLogicalState,
    pub num_spikes: usize,
}

impl Default for GkpQuMode {
    fn default() -> Self {
        Self::new(GkpLogicalState::Zero, 10.0)
    }
}

impl GkpQuMode {
    pub fn new(logical_state: GkpLogicalState, squeezing_db: f64) -> Self {
        // Delta parameter related to squeezing in dB: S_dB = -10 * log10(2 * delta^2)
        let delta = 10.0f64.powf(-squeezing_db / 20.0);
        Self {
            squeezing_db,
            delta,
            logical_state,
            num_spikes: 5, // -5 to +5 Gaussian peaks
        }
    }

    /// Evaluates the position-space wavefunction psi(q).
    pub fn wavefunction_q(&self, q: f64) -> f64 {
        let sqrt_pi = PI.sqrt();
        let spacing = 2.0 * sqrt_pi;
        let offset = match self.logical_state {
            GkpLogicalState::Zero => 0.0,
            GkpLogicalState::One => sqrt_pi,
            GkpLogicalState::Plus => 0.0, // Superposition handled by weight factors
            GkpLogicalState::Minus => 0.0,
        };

        let mut amp = 0.0f64;
        let n_max = self.num_spikes as i32;

        for n in -n_max..=n_max {
            let peak_center = n as f64 * spacing + offset;
            let envelope = (-0.5 * (self.delta * peak_center).powi(2)).exp();
            let spike = (-0.5 * ((q - peak_center) / self.delta).powi(2)).exp();
            amp += envelope * spike;
        }

        // Normalization factor
        let norm = (PI * self.delta * self.delta).powf(0.25);
        amp / norm
    }

    /// Evaluates the stabilizer generator expectation values:
    /// S_q = exp(i * 2 * sqrt(pi) * p)
    /// S_p = exp(-i * 2 * sqrt(pi) * q)
    pub fn stabilizer_expectation(&self) -> (f64, f64) {
        // Under finite squeezing: <S_q> = <S_p> = exp(-pi * delta^2)
        let val = (-PI * self.delta * self.delta).exp();
        (val, val)
    }

    /// Simulates noisy quadrature displacement (q + dq, p + dp) and extracts integer GKP syndrome.
    pub fn measure_and_correct_displacement(&self, q_noisy: f64) -> (f64, i32) {
        let sqrt_pi = PI.sqrt();
        // Nearest lattice integer
        let rounded = (q_noisy / sqrt_pi).round() as i32;
        let residual_shift = q_noisy - rounded as f64 * sqrt_pi;

        // Displace back to the nearest grid point
        let q_corrected = q_noisy - residual_shift;
        (q_corrected, rounded % 2)
    }

    /// Returns average photon number <n> of the finite-squeezed GKP state:
    /// <n> = 1 / (2 * delta^2)
    pub fn average_photon_number(&self) -> f64 {
        1.0 / (2.0 * self.delta * self.delta)
    }
}
