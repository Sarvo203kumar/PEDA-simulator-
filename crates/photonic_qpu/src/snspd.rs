//! Superconducting Nanowire Single-Photon Detector (SNSPD) Cryogenic Array Modeling.
//! Simulates sub-Kelvin (< 1 K) NbN/WSi superconducting nanowire physics:
//! non-equilibrium hotspot formation, kinetic inductance (Lk), Joule heating, current shunting,
//! sub-nanosecond RF voltage pulse generation, picosecond timing jitter, and ultra-low dark counts.
//!
//! References:
//! - C. M. Natarajan, M. G. Tanner, R. H. Hadfield, "Superconducting nanowire single-photon detectors: physics and applications", Supercond. Sci. Technol. 25, 063001 (2012).
//! - F. Marsili et al., "Detecting single infrared photons with 93% system efficiency", Nature Photonics 7, 210–214 (2013).

use std::f64::consts::PI;

/// Physical parameters of an individual cryogenic SNSPD nanowire
#[derive(Clone, Debug, PartialEq)]
pub struct SnspdParameters {
    /// Operating base temperature (Kelvin, typically ~0.85 K)
    pub base_temperature_k: f64,
    /// Superconducting transition critical temperature (Kelvin, ~9.5 K for NbN)
    pub critical_temperature_k: f64,
    /// Critical current Ic (microamperes, ~25.0 uA)
    pub critical_current_ua: f64,
    /// Bias current operating fraction (typically 0.90 to 0.96 of Ic)
    pub bias_current_ratio: f64,
    /// Kinetic inductance Lk (nanohenries, ~450 nH)
    pub kinetic_inductance_nh: f64,
    /// Hotspot normal resistance Rn (ohms, ~2500 ohms)
    pub hotspot_resistance_ohms: f64,
    /// RF transmission line load impedance RL (ohms, standard 50.0 ohms)
    pub load_impedance_ohms: f64,
    /// Low-noise cryogenic HEMT amplifier gain (dB, ~46 dB)
    pub amplifier_gain_db: f64,
    /// Optical coupling efficiency from waveguide/fiber to nanowire (0.0 to 1.0)
    pub optical_coupling_efficiency: f64,
    /// Intrinsic quantum efficiency upon photon absorption (0.0 to 1.0)
    pub intrinsic_quantum_efficiency: f64,
    /// Optical absorptance in superconducting film (0.0 to 1.0)
    pub optical_absorptance: f64,
    /// Timing jitter FWHM (picoseconds, ~14.5 ps)
    pub timing_jitter_fwhm_ps: f64,
    /// Background dark count rate (Hz, ~2.5 Hz)
    pub dark_count_rate_hz: f64,
}

impl Default for SnspdParameters {
    fn default() -> Self {
        Self {
            base_temperature_k: 0.85,
            critical_temperature_k: 9.5,
            critical_current_ua: 25.0,
            bias_current_ratio: 0.95,
            kinetic_inductance_nh: 450.0,
            hotspot_resistance_ohms: 2500.0,
            load_impedance_ohms: 50.0,
            amplifier_gain_db: 46.0,
            optical_coupling_efficiency: 0.992,
            intrinsic_quantum_efficiency: 0.998,
            optical_absorptance: 0.994,
            timing_jitter_fwhm_ps: 14.5,
            dark_count_rate_hz: 2.5,
        }
    }
}

/// Simulated SNSPD RF Output Pulse & Performance Report
#[derive(Clone, Debug, PartialEq)]
pub struct SnspdPulseReport {
    pub bias_current_ua: f64,
    pub system_detection_efficiency: f64,
    pub raw_peak_voltage_mv: f64,
    pub amplified_peak_voltage_mv: f64,
    pub recovery_time_ns: f64,
    pub max_count_rate_mhz: f64,
    pub timing_jitter_fwhm_ps: f64,
    pub dark_count_rate_hz: f64,
}

/// SNSPD Array Channel Event
#[derive(Clone, Debug, PartialEq)]
pub struct SnspdClickEvent {
    pub channel: usize,
    pub arrival_time_ps: f64,
    pub jittered_time_ps: f64,
    pub pulse_peak_mv: f64,
    pub detected: bool,
}

/// Superconducting Nanowire Single-Photon Detector Engine
pub struct SnspdEngine;

impl SnspdEngine {
    /// Evaluates the complete physical performance metrics of an SNSPD channel
    pub fn analyze(params: &SnspdParameters) -> SnspdPulseReport {
        let bias_current_ua = params.critical_current_ua * params.bias_current_ratio;
        let bias_current_a = bias_current_ua * 1e-6;

        // System Detection Efficiency: SDE = eta_coupling * eta_absorptance * eta_intrinsic
        let sde = params.optical_coupling_efficiency * params.optical_absorptance * params.intrinsic_quantum_efficiency;

        // Current shunts through parallel combination of hotspot Rn and 50 ohm load RL
        // V_peak = I_bias * (Rn * RL) / (Rn + RL)
        let parallel_r = (params.hotspot_resistance_ohms * params.load_impedance_ohms)
            / (params.hotspot_resistance_ohms + params.load_impedance_ohms);
        let raw_peak_v = bias_current_a * parallel_r;
        let raw_peak_voltage_mv = raw_peak_v * 1e3;

        // Voltage gain: V_out = V_in * 10^(Gain_dB / 20)
        let voltage_gain = (params.amplifier_gain_db / 20.0).powf(10.0);
        let amplified_peak_voltage_mv = raw_peak_voltage_mv * voltage_gain;

        // Kinetic recovery time constant: tau = Lk / (RL + R_nanowire) ~ Lk / RL
        let l_k_henries = params.kinetic_inductance_nh * 1e-9;
        let recovery_time_s = l_k_henries / params.load_impedance_ohms;
        let recovery_time_ns = recovery_time_s * 1e9;

        // Maximum counting rate (dead time ~ 2.5 * tau)
        let dead_time_s = 2.5 * recovery_time_s;
        let max_count_rate_mhz = (1.0 / dead_time_s) * 1e-6;

        SnspdPulseReport {
            bias_current_ua,
            system_detection_efficiency: sde,
            raw_peak_voltage_mv,
            amplified_peak_voltage_mv,
            recovery_time_ns,
            max_count_rate_mhz,
            timing_jitter_fwhm_ps: params.timing_jitter_fwhm_ps,
            dark_count_rate_hz: params.dark_count_rate_hz,
        }
    }

    /// Generates the time-domain electrical RF voltage waveform V(t) in nanoseconds
    pub fn generate_voltage_waveform(params: &SnspdParameters, time_points_ns: &[f64]) -> Vec<f64> {
        let rep = Self::analyze(params);
        let tau_ns = rep.recovery_time_ns;
        let tau_rise_ns = 0.15; // 150 ps fast hotspot expansion rise time

        time_points_ns
            .iter()
            .map(|&t| {
                if t < 0.0 {
                    0.0
                } else {
                    // Two-exponential pulse shape: V(t) = V_peak * (1 - exp(-t / tau_rise)) * exp(-t / tau_recovery)
                    let rise = 1.0 - (-t / tau_rise_ns).exp();
                    let decay = (-t / tau_ns).exp();
                    rep.raw_peak_voltage_mv * rise * decay
                }
            })
            .collect()
    }

    /// Simulates detection of a single photon on an SNSPD channel with physical SDE and Gaussian timing jitter
    pub fn detect_photon(
        channel: usize,
        arrival_time_ps: f64,
        params: &SnspdParameters,
        seed: u64,
    ) -> SnspdClickEvent {
        let rep = Self::analyze(params);

        // Bernoulli check against System Detection Efficiency
        let mut rng = seed.wrapping_add(channel as u64);
        rng = rng.wrapping_mul(6364136223846793005).wrapping_add(1);
        let rand_val = ((rng >> 32) as f64) / 4294967296.0;

        let detected = rand_val < rep.system_detection_efficiency;

        // Gaussian timing jitter: sigma = FWHM / (2 * sqrt(2 * ln(2)))
        let sigma = params.timing_jitter_fwhm_ps / (2.0 * (2.0 * 2.0f64.ln()).sqrt());
        rng = rng.wrapping_mul(6364136223846793005).wrapping_add(1);
        let u1 = ((rng >> 32) as f64 + 1.0) / 4294967297.0;
        rng = rng.wrapping_mul(6364136223846793005).wrapping_add(1);
        let u2 = ((rng >> 32) as f64 + 1.0) / 4294967297.0;

        let normal = (-2.0 * u1.ln()).sqrt() * (2.0 * PI * u2).cos();
        let jittered_time = arrival_time_ps + normal * sigma;

        SnspdClickEvent {
            channel,
            arrival_time_ps,
            jittered_time_ps: jittered_time,
            pulse_peak_mv: if detected { rep.raw_peak_voltage_mv } else { 0.0 },
            detected,
        }
    }
}
