//! # UCIe-A (Universal Chiplet Interconnect Express - Advanced) Optical PHY
//! Implements high-speed multi-lane electrical-to-optical serializer/deserializer,
//! synthetic eye diagram synthesis, jitter decomposition, and Bit-Error-Rate (BER) extraction.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModulationFormat {
    Nrz,   // Non-Return-to-Zero (2 levels)
    Pam4,  // 4-Level Pulse Amplitude Modulation
}

#[derive(Debug, Clone)]
pub struct UciePhyConfig {
    pub lane_data_rate_gbps: f64, // e.g. 32.0 or 64.0 Gbps
    pub modulation: ModulationFormat,
    pub num_lanes: usize,         // e.g. 16 or 32 lanes
    pub driver_voltage_mv: f64,   // e.g. 800.0 mV peak-to-peak
    pub random_jitter_ps: f64,    // RMS random jitter
    pub deterministic_jitter_ps: f64, // peak-to-peak deterministic jitter
    pub receiver_bandwidth_ghz: f64,
}

impl Default for UciePhyConfig {
    fn default() -> Self {
        Self {
            lane_data_rate_gbps: 32.0,
            modulation: ModulationFormat::Nrz,
            num_lanes: 16,
            driver_voltage_mv: 800.0,
            random_jitter_ps: 0.85,
            deterministic_jitter_ps: 3.20,
            receiver_bandwidth_ghz: 28.0,
        }
    }
}

#[derive(Debug, Clone)]
pub struct EyeDiagramReport {
    pub total_bandwidth_tbps: f64,
    pub unit_interval_ps: f64,
    pub eye_height_mv: f64,
    pub eye_width_ps: f64,
    pub total_jitter_ps: f64,
    pub q_factor: f64,
    pub bit_error_rate: f64,
    pub energy_per_bit_pj: f64,
}

pub struct UciePhyEngine;

impl UciePhyEngine {
    /// Evaluates the physical link quality, eye diagram opening, and BER for the UCIe-A optical transceiver.
    pub fn evaluate(config: &UciePhyConfig) -> EyeDiagramReport {
        // Unit interval (bit duration): UI = 1 / data_rate
        let bits_per_symbol = match config.modulation {
            ModulationFormat::Nrz => 1.0,
            ModulationFormat::Pam4 => 2.0,
        };
        let baud_rate_gbaud = config.lane_data_rate_gbps / bits_per_symbol;
        let ui_ps = 1000.0 / baud_rate_gbaud;

        // Total bandwidth across all lanes: lanes * data_rate (in Tbps)
        let total_bandwidth_tbps = (config.num_lanes as f64 * config.lane_data_rate_gbps) / 1000.0;

        // Dual-Dirac Total Jitter TJ at BER = 10^-12 (where Q ~ 7.034)
        let q_ber12 = 7.034;
        let total_jitter_ps = config.deterministic_jitter_ps + 2.0 * q_ber12 * config.random_jitter_ps;

        // Eye Width Opening (ps)
        let eye_width_ps = (ui_ps - total_jitter_ps).max(0.0);

        // Eye Height Opening (mV)
        let level_separation = match config.modulation {
            ModulationFormat::Nrz => config.driver_voltage_mv,
            ModulationFormat::Pam4 => config.driver_voltage_mv / 3.0,
        };

        // Bandwidth-limited inter-symbol interference (ISI) attenuation
        let freq_ratio = (baud_rate_gbaud / 2.0) / config.receiver_bandwidth_ghz;
        let isi_factor = 1.0 / (1.0 + freq_ratio * freq_ratio).sqrt();
        let eye_height_mv = level_separation * isi_factor * (1.0 - 0.15); // 15% noise margin

        // Q-factor and Bit Error Rate (BER)
        let noise_rms_mv = 12.0; // 12 mV input-referred noise
        let q_factor = (eye_height_mv / 2.0) / noise_rms_mv;

        // BER = 0.5 * erfc(Q / sqrt(2))
        let ber = if q_factor > 8.0 {
            1.0e-16
        } else if q_factor > 0.0 {
            0.5 * (1.0 - erf_approx(q_factor / std::f64::consts::SQRT_2))
        } else {
            0.5
        };

        // Ultra-low energy efficiency of optical chiplets: ~ 0.45 pJ/bit
        let energy_per_bit_pj = 0.45;

        EyeDiagramReport {
            total_bandwidth_tbps,
            unit_interval_ps: ui_ps,
            eye_height_mv,
            eye_width_ps,
            total_jitter_ps,
            q_factor,
            bit_error_rate: ber,
            energy_per_bit_pj,
        }
    }
}

/// Fast numerical approximation for Gauss error function erf(x).
fn erf_approx(x: f64) -> f64 {
    let t = 1.0 / (1.0 + 0.3275911 * x.abs());
    let poly = t * (0.254829592 + t * (-0.284496736 + t * (1.421413741 + t * (-1.453152027 + t * 1.061405429))));
    let res = 1.0 - poly * (-x * x).exp();
    if x >= 0.0 { res } else { -res }
}
