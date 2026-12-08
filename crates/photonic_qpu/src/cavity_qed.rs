//! Cryogenic Semiconductor Quantum Dot Cavity QED Single-Photon Source.
//! Models Quandela's core hardware architecture: InGaAs quantum dots in GaAs/AlAs micropillar optical cavities.
//! Computes Purcell enhancement (F_P), accelerated radiative lifetimes, photon indistinguishability (M), and HOM visibility.

use std::f64::consts::PI;

/// Micropillar optical cavity physical parameters
#[derive(Clone, Debug)]
pub struct CavityQedParameters {
    pub cavity_q_factor: f64,
    pub mode_volume_norm: f64,        // V in units of (lambda / n)^3
    pub bulk_lifetime_ps: f64,         // Free-space radiative lifetime tau_0 (ps)
    pub temperature_kelvin: f64,       // Cryogenic operating temperature (K)
    pub extraction_efficiency: f64,    // Outcoupling lens & anti-reflection efficiency
}

impl Default for CavityQedParameters {
    /// Quandela Ascella/Mosaiq micropillar standard benchmark:
    /// Q = 15,000, V = 1.25 (lambda/n)^3, tau_0 = 1000 ps at 4.2 K (liquid helium)
    fn default() -> Self {
        Self {
            cavity_q_factor: 15_000.0,
            mode_volume_norm: 1.25,
            bulk_lifetime_ps: 1000.0,
            temperature_kelvin: 4.2,
            extraction_efficiency: 0.85,
        }
    }
}

#[derive(Clone, Debug)]
pub struct CavityQedReport {
    pub purcell_factor: f64,
    pub cavity_lifetime_ps: f64,
    pub spontaneous_beta_factor: f64,
    pub pure_dephasing_rate_ghz: f64,
    pub photon_indistinguishability: f64,
    pub theoretical_hom_visibility: f64,
    pub single_photon_purity_g2: f64,
    pub fiber_brightness_per_pulse: f64,
}

pub struct CavityQedEngine;

impl CavityQedEngine {
    /// Evaluates the complete Cavity QED performance metrics for the quantum dot source
    pub fn analyze(params: &CavityQedParameters) -> CavityQedReport {
        // 1. Purcell enhancement factor: F_P = (3 / (4 * pi^2)) * (Q / V_norm)
        let purcell_factor = (3.0 / (4.0 * PI * PI)) * (params.cavity_q_factor / params.mode_volume_norm);

        // 2. Accelerated radiative lifetime: tau_cav = tau_0 / (F_P + 1)
        let cavity_lifetime_ps = params.bulk_lifetime_ps / (purcell_factor + 1.0);

        // 3. Spontaneous emission coupling into cavity mode (beta factor)
        let spontaneous_beta_factor = purcell_factor / (purcell_factor + 1.0);

        // 4. Acoustic phonon pure dephasing rate: gamma_pure ~ T^1.5 in GHz
        let pure_dephasing_rate_ghz = 0.05 * params.temperature_kelvin.powf(1.5);

        // Radiative decay rate in GHz: Gamma_cav = 1000 / tau_cav_ps
        let gamma_cav_ghz = 1000.0 / cavity_lifetime_ps;

        // 5. Single-photon indistinguishability: M = Gamma_cav / (Gamma_cav + 2 * gamma_pure)
        let photon_indistinguishability = gamma_cav_ghz / (gamma_cav_ghz + 2.0 * pure_dephasing_rate_ghz);

        // 6. Hong-Ou-Mandel interference visibility dip: V_HOM = M^2
        let theoretical_hom_visibility = photon_indistinguishability * photon_indistinguishability;

        // 7. Second-order coherence g^(2)(0) under pulsed laser excitation
        let single_photon_purity_g2 = 0.015 * (params.temperature_kelvin / 4.2).sqrt();

        // 8. Source brightness into single-mode fiber per laser trigger pulse
        let fiber_brightness_per_pulse = params.extraction_efficiency * spontaneous_beta_factor;

        CavityQedReport {
            purcell_factor,
            cavity_lifetime_ps,
            spontaneous_beta_factor,
            pure_dephasing_rate_ghz,
            photon_indistinguishability,
            theoretical_hom_visibility,
            single_photon_purity_g2,
            fiber_brightness_per_pulse,
        }
    }
}
