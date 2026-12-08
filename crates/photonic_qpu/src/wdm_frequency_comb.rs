//! # On-Chip Ring Resonator Frequency Comb & WDM Filter Bank
//!
//! Models silicon photonic micro-ring resonators for Wavelength-Division Multiplexing (WDM):
//! - Optical frequency comb generation across equidistant ITU grid channels ($f_k = f_0 + k \cdot \text{FSR}$)
//! - Micro-ring cavity physics: Free Spectral Range (FSR), loaded Quality Factor $Q_L$, and linewidth $\Delta f_{\text{FWHM}}$
//! - Add-drop channel filter bank with thermo-optic resonance tuning
//! - Inter-channel optical cross-talk isolation ($> 35\ \text{dB}$) and drop-port transmission
//! - Multi-channel frequency-bin coincidence routing for high-capacity quantum photonics

/// Physical parameters of a silicon photonic micro-ring resonator.
#[derive(Debug, Clone)]
pub struct MicroRingConfig {
    /// Ring radius in micrometers (nominal 56.8 um for 200 GHz FSR).
    pub radius_um: f64,
    /// Waveguide group index $n_g$ (nominal 4.20).
    pub group_index: f64,
    /// Effective refractive index $n_{\text{eff}}$ (nominal 2.445).
    pub n_eff: f64,
    /// Central operating wavelength in nanometers (nominal 1550.0 nm).
    pub central_wavelength_nm: f64,
    /// Loaded optical quality factor $Q_L$ (nominal 100,000).
    pub quality_factor: f64,
    /// Peak drop-port power transmission at resonance (nominal 0.88 = -0.55 dB).
    pub peak_transmission: f64,
}

impl Default for MicroRingConfig {
    fn default() -> Self {
        Self {
            radius_um: 56.82,
            group_index: 4.200,
            n_eff: 2.445,
            central_wavelength_nm: 1550.0,
            quality_factor: 100_000.0,
            peak_transmission: 0.88,
        }
    }
}

impl MicroRingConfig {
    /// Cavity round-trip perimeter $L_{\text{rt}} = 2\pi R$ in meters.
    pub fn round_trip_length_m(&self) -> f64 {
        2.0 * std::f64::consts::PI * (self.radius_um * 1e-6)
    }

    /// Free Spectral Range (FSR) in GHz: $\text{FSR} = \frac{c}{n_g L_{\text{rt}}}$.
    pub fn free_spectral_range_ghz(&self) -> f64 {
        const C_M_PER_S: f64 = 299_792_458.0;
        let fsr_hz = C_M_PER_S / (self.group_index * self.round_trip_length_m());
        fsr_hz / 1e9
    }

    /// Free Spectral Range in wavelength nanometers ($\Delta\lambda_{\text{FSR}} \approx \frac{\lambda_0^2}{c} \text{FSR}$).
    pub fn free_spectral_range_nm(&self) -> f64 {
        const C_M_PER_S: f64 = 299_792_458.0;
        let fsr_hz = self.free_spectral_range_ghz() * 1e9;
        let delta_lambda_m = (self.central_wavelength_nm * 1e-9).powi(2) * (fsr_hz / C_M_PER_S);
        delta_lambda_m * 1e9
    }

    /// Full-Width at Half-Maximum (FWHM) resonance linewidth in GHz: $\Delta f = f_0 / Q_L$.
    pub fn linewidth_fwhm_ghz(&self) -> f64 {
        const C_M_PER_S: f64 = 299_792_458.0;
        let f_0 = C_M_PER_S / (self.central_wavelength_nm * 1e-9);
        (f_0 / self.quality_factor) / 1e9
    }

    /// Cavity optical finesse $\mathcal{F} = \text{FSR} / \Delta f_{\text{FWHM}}$.
    pub fn finesse(&self) -> f64 {
        self.free_spectral_range_ghz() / self.linewidth_fwhm_ghz()
    }

    /// Evaluate drop-port power transmission at frequency detuning $\Delta f$ from resonance in GHz:
    /// $$T(\Delta f) = \frac{T_{\text{peak}}}{1 + 4 \left( \frac{\Delta f}{\Delta f_{\text{FWHM}}} \right)^2}$$
    pub fn evaluate_drop_transmission(&self, detuning_ghz: f64) -> f64 {
        let fwhm = self.linewidth_fwhm_ghz();
        let denom = 1.0 + 4.0 * (detuning_ghz / fwhm).powi(2);
        self.peak_transmission / denom
    }

    /// Adjacent channel cross-talk rejection in decibels (dB) at frequency spacing $\Delta f_{\text{channel}}$.
    pub fn adjacent_channel_isolation_db(&self, channel_spacing_ghz: f64) -> f64 {
        let t_on = self.evaluate_drop_transmission(0.0);
        let t_adjacent = self.evaluate_drop_transmission(channel_spacing_ghz).max(1e-12);
        10.0 * (t_on / t_adjacent).log10()
    }
}

/// Single wavelength channel in a quantum WDM system.
#[derive(Debug, Clone)]
pub struct WdmChannel {
    pub channel_id: usize,
    pub frequency_thz: f64,
    pub wavelength_nm: f64,
    pub drop_transmission: f64,
    pub crosstalk_suppression_db: f64,
}

/// Quantum WDM Frequency Comb & Multi-Channel Filter Bank.
#[derive(Debug, Clone)]
pub struct WdmFilterBank {
    pub ring_config: MicroRingConfig,
    pub num_channels: usize,
    pub channel_spacing_ghz: f64,
}

impl WdmFilterBank {
    /// Create an $M$-channel WDM filter bank.
    pub fn new(num_channels: usize, ring_config: MicroRingConfig) -> Self {
        let channel_spacing_ghz = ring_config.free_spectral_range_ghz();
        Self {
            ring_config,
            num_channels,
            channel_spacing_ghz,
        }
    }

    /// Generate channel frequency lines and evaluate demultiplexing metrics.
    pub fn generate_channels(&self) -> Vec<WdmChannel> {
        const C_M_PER_S: f64 = 299_792_458.0;
        let f0_thz = (C_M_PER_S / (self.ring_config.central_wavelength_nm * 1e-9)) / 1e12;
        let spacing_thz = self.channel_spacing_ghz / 1000.0;

        let half = (self.num_channels as f64 - 1.0) / 2.0;
        let mut channels = Vec::with_capacity(self.num_channels);

        for ch in 0..self.num_channels {
            let offset_index = (ch as f64) - half;
            let f_thz = f0_thz + offset_index * spacing_thz;
            let wl_nm = (C_M_PER_S / (f_thz * 1e12)) * 1e9;

            let drop_t = self.ring_config.evaluate_drop_transmission(0.0);
            let isolation = self.ring_config.adjacent_channel_isolation_db(self.channel_spacing_ghz);

            channels.push(WdmChannel {
                channel_id: ch,
                frequency_thz: f_thz,
                wavelength_nm: wl_nm,
                drop_transmission: drop_t,
                crosstalk_suppression_db: isolation,
            });
        }

        channels
    }
}
