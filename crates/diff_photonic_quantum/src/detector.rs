//! Positive Operator-Valued Measure (POVM) Single-Photon Detector Models.
//!
//! Provides threshold Superconducting Nanowire Single-Photon Detector (SNSPD)
//! and Photon-Number-Resolving Detector (PNRD) POVM models.

/// Threshold Superconducting Nanowire Single-Photon Detector (SNSPD).
#[derive(Clone, Debug)]
pub struct SnspdDetector {
    pub quantum_efficiency: f64, // eta in [0, 1]
    pub dark_count_prob: f64,    // p_dark per detection window
    pub timing_jitter_ps: f64,   // Gaussian timing jitter sigma_jitter
}

impl SnspdDetector {
    pub fn new(quantum_efficiency: f64, dark_count_prob: f64, timing_jitter_ps: f64) -> Self {
        Self {
            quantum_efficiency: quantum_efficiency.clamp(0.0, 1.0),
            dark_count_prob: dark_count_prob.clamp(0.0, 1.0),
            timing_jitter_ps,
        }
    }

    /// Click probability for incident Fock state |n>:
    /// P(click | n) = 1 - (1 - eta)^n * (1 - p_dark)
    pub fn click_probability(&self, photon_number: usize) -> f64 {
        let n = photon_number as i32;
        let p_no_absorption = (1.0 - self.quantum_efficiency).powi(n);
        let p_no_click = p_no_absorption * (1.0 - self.dark_count_prob);
        (1.0 - p_no_click).clamp(0.0, 1.0)
    }

    /// Evaluates second-order auto-correlation g^(2)(0) for an emitter state
    pub fn evaluate_g2_zero(photon_number_distribution: &[f64]) -> f64 {
        let mut mean_n = 0.0;
        let mut mean_n_n_minus_1 = 0.0;

        for (n, &p_n) in photon_number_distribution.iter().enumerate() {
            let n_f = n as f64;
            mean_n += n_f * p_n;
            mean_n_n_minus_1 += n_f * (n_f - 1.0) * p_n;
        }

        if mean_n <= 1e-15 {
            0.0
        } else {
            mean_n_n_minus_1 / (mean_n * mean_n)
        }
    }
}

/// Photon-Number-Resolving Detector (PNRD) with binomial detection transition matrix.
#[derive(Clone, Debug)]
pub struct PnrdDetector {
    pub quantum_efficiency: f64,
    pub max_resolved_photons: usize,
}

impl PnrdDetector {
    pub fn new(quantum_efficiency: f64, max_resolved_photons: usize) -> Self {
        Self {
            quantum_efficiency: quantum_efficiency.clamp(0.0, 1.0),
            max_resolved_photons,
        }
    }

    /// Evaluates transition probability matrix P(m detected | n incident):
    /// P(m | n) = C(n, m) * eta^m * (1 - eta)^(n - m) for m <= n
    pub fn detection_probability(&self, detected_m: usize, incident_n: usize) -> f64 {
        if detected_m > incident_n {
            return 0.0;
        }

        let eta = self.quantum_efficiency;
        let binom = binomial_coeff(incident_n, detected_m) as f64;
        let p = binom * eta.powi(detected_m as i32) * (1.0 - eta).powi((incident_n - detected_m) as i32);
        p.max(0.0)
    }

    /// Verifies POVM completeness: sum_m P(m | n) == 1.000000000000
    pub fn verify_completeness(&self, incident_n: usize) -> f64 {
        let mut sum_p = 0.0;
        for m in 0..=incident_n {
            sum_p += self.detection_probability(m, incident_n);
        }
        sum_p
    }
}

fn binomial_coeff(n: usize, k: usize) -> usize {
    if k > n {
        return 0;
    }
    if k == 0 || k == n {
        return 1;
    }
    let k = k.min(n - k);
    let mut c = 1;
    for i in 0..k {
        c = c * (n - i) / (i + 1);
    }
    c
}
