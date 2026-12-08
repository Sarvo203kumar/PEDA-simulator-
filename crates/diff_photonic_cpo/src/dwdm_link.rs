//! # Dense Wavelength Division Multiplexing (DWDM) Optical Link Budget
//! Evaluates multi-channel (8 to 64 lambda) link loss, laser RIN noise,
//! grating coupler coupling, inter-channel crosstalk, and OSNR margin.

#[derive(Debug, Clone)]
pub struct DwdmLinkConfig {
    pub num_channels: usize,               // e.g. 16, 32, 64 wavelengths
    pub channel_spacing_ghz: f64,          // e.g. 100.0 GHz (0.8 nm)
    pub laser_power_dbm: f64,              // e.g. 10.0 dBm (10 mW per lambda)
    pub laser_rin_db_per_hz: f64,          // e.g. -150.0 dB/Hz
    pub grating_coupler_loss_db: f64,      // e.g. 2.2 dB per coupler
    pub waveguide_length_cm: f64,          // e.g. 2.5 cm
    pub waveguide_loss_db_per_cm: f64,     // e.g. 1.2 dB/cm
    pub interchannel_crosstalk_db: f64,    // e.g. -32.0 dB
    pub receiver_sensitivity_dbm: f64,     // e.g. -18.0 dBm
}

impl Default for DwdmLinkConfig {
    fn default() -> Self {
        Self {
            num_channels: 16,
            channel_spacing_ghz: 100.0,
            laser_power_dbm: 10.0,
            laser_rin_db_per_hz: -150.0,
            grating_coupler_loss_db: 2.2,
            waveguide_length_cm: 2.5,
            waveguide_loss_db_per_cm: 1.2,
            interchannel_crosstalk_db: -32.0,
            receiver_sensitivity_dbm: -18.0,
        }
    }
}

#[derive(Debug, Clone)]
pub struct DwdmLinkReport {
    pub total_link_loss_db: f64,
    pub received_power_dbm: f64,
    pub link_margin_db: f64,
    pub osnr_db: f64,
    pub total_optical_throughput_tbps: f64,
    pub is_link_viable: bool,
}

pub struct DwdmLinkEngine;

impl DwdmLinkEngine {
    /// Solves the multi-wavelength DWDM link budget across all optical elements.
    pub fn evaluate(config: &DwdmLinkConfig) -> DwdmLinkReport {
        // Total optical losses: 2 grating couplers + waveguide attenuation + modulator insertion loss (3.0 dB)
        let coupler_loss = 2.0 * config.grating_coupler_loss_db;
        let propagation_loss = config.waveguide_length_cm * config.waveguide_loss_db_per_cm;
        let modulator_loss = 3.2; // 3.2 dB modulator insertion loss
        let demux_loss = 1.8;     // 1.8 dB AWG / microring demux loss

        let total_link_loss_db = coupler_loss + propagation_loss + modulator_loss + demux_loss;
        let received_power_dbm = config.laser_power_dbm - total_link_loss_db;

        // Optical Link Margin: P_rx - Sensitivity
        let link_margin_db = received_power_dbm - config.receiver_sensitivity_dbm;

        // Optical Signal-to-Noise Ratio (OSNR) in 0.1 nm resolution bandwidth
        // Degraded by laser RIN and adjacent channel crosstalk
        let signal_power_linear = 10.0f64.powf(received_power_dbm / 10.0);
        let crosstalk_power_linear = signal_power_linear * 10.0f64.powf(config.interchannel_crosstalk_db / 10.0);
        let noise_floor_linear = 10.0f64.powf(-35.0 / 10.0); // -35 dBm amplified spontaneous emission & RIN noise
        let osnr_db = 10.0 * (signal_power_linear / (crosstalk_power_linear + noise_floor_linear)).log10();

        // Total throughput assuming 32 Gbps per channel
        let total_optical_throughput_tbps = (config.num_channels as f64 * 32.0) / 1000.0;

        DwdmLinkReport {
            total_link_loss_db,
            received_power_dbm,
            link_margin_db,
            osnr_db,
            total_optical_throughput_tbps,
            is_link_viable: link_margin_db > 3.0 && osnr_db > 20.0, // Minimum 3 dB link margin and 20 dB OSNR
        }
    }
}
