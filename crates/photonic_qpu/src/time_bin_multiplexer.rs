//! # Time-Bin Multiplexing & Active Time-to-Spatial Demultiplexer Engine
//!
//! Models active temporal-to-spatial optical conversion for pulsed single-photon sources:
//! - Periodic temporal pulse trains from cavity QED sources ($\tau_{\text{bin}} = 12.5\ \text{ns}$ at 80 MHz)
//! - Binary EOM switch tree and fiber spool optical delay lines ($\Delta \tau_k = (N - 1 - k) \tau_{\text{bin}}$)
//! - Picosecond inter-bin temporal synchronization and arrival jitter ($\sigma_t < 10\ \text{ps}$)
//! - Multi-photon coincidence synchronization and Hong-Ou-Mandel visibility between delayed bins
//! - Comprehensive demux transmission efficiency and optical loss budget

/// Optical fiber delay line for temporal re-synchronization.
#[derive(Debug, Clone)]
pub struct FiberDelaySpool {
    /// Physical length of fiber in meters.
    pub length_m: f64,
    /// Refractive group index $n_g$ of the fiber core (nominal 1.468 for SMF-28).
    pub group_index: f64,
    /// Optical attenuation in dB/km (nominal 0.20 dB/km).
    pub attenuation_db_per_km: f64,
}

impl FiberDelaySpool {
    /// Create a fiber delay spool calibrated to produce a specific optical time delay in nanoseconds.
    pub fn from_delay_ns(delay_ns: f64, group_index: f64, attenuation_db_per_km: f64) -> Self {
        const C_M_PER_S: f64 = 299_792_458.0;
        let transit_time_s = delay_ns * 1e-9;
        let length_m = (C_M_PER_S * transit_time_s) / group_index;

        Self {
            length_m,
            group_index,
            attenuation_db_per_km,
        }
    }

    /// Exact transit delay in nanoseconds.
    pub fn delay_ns(&self) -> f64 {
        const C_M_PER_S: f64 = 299_792_458.0;
        (self.length_m * self.group_index / C_M_PER_S) * 1e9
    }

    /// Optical transmission efficiency $\eta \in (0, 1]$.
    pub fn transmission(&self) -> f64 {
        let loss_db = (self.length_m / 1000.0) * self.attenuation_db_per_km;
        10.0_f64.powf(-loss_db / 10.0)
    }
}

/// A single photon emission event in a temporal pulse train.
#[derive(Debug, Clone)]
pub struct TemporalPhotonPulse {
    pub pulse_id: usize,
    /// Emission timestamp in nanoseconds relative to trigger.
    pub emission_time_ns: f64,
    /// Temporal timing jitter relative to ideal bin center in picoseconds.
    pub jitter_ps: f64,
    /// Quantum indistinguishability of the emitted photon (nominal > 0.95).
    pub indistinguishability: f64,
}

/// Synchronized multi-photon spatial arrival report.
#[derive(Debug, Clone)]
pub struct DemuxSynchronizedArrival {
    pub spatial_channel: usize,
    pub original_pulse_id: usize,
    pub final_arrival_time_ns: f64,
    pub arrival_jitter_ps: f64,
    pub path_transmission: f64,
    pub fiber_delay_length_m: f64,
}

/// Active Time-to-Spatial Optical Demultiplexer.
#[derive(Debug, Clone)]
pub struct TimeBinDemultiplexer {
    /// Number of output spatial channels $N$.
    pub num_channels: usize,
    /// Laser pump repetition period in nanoseconds (nominal 12.5 ns for 80 MHz).
    pub bin_period_ns: f64,
    /// Single-stage high-speed EOM switch transmission efficiency (nominal 0.92 = -0.36 dB).
    pub switch_efficiency: f64,
    /// Optical switch extinction ratio in dB (nominal 30.0 dB).
    pub switch_extinction_db: f64,
    /// Calibrated optical fiber delay spools for each channel.
    pub delay_spools: Vec<FiberDelaySpool>,
}

impl TimeBinDemultiplexer {
    /// Create a new $N$-channel time-bin demultiplexer.
    pub fn new(num_channels: usize, repetition_rate_mhz: f64) -> Self {
        assert!(num_channels >= 2, "Must have at least 2 spatial channels");
        let bin_period_ns = 1000.0 / repetition_rate_mhz;

        let mut delay_spools = Vec::with_capacity(num_channels);
        for k in 0..num_channels {
            // Channel k receives the k-th photon, so it must be delayed by (num_channels - 1 - k) * bin_period
            let delay_needed_ns = ((num_channels - 1 - k) as f64) * bin_period_ns;
            delay_spools.push(FiberDelaySpool::from_delay_ns(delay_needed_ns, 1.4682, 0.20));
        }

        Self {
            num_channels,
            bin_period_ns,
            switch_efficiency: 0.92,
            switch_extinction_db: 30.0,
            delay_spools,
        }
    }

    /// Simulate the active routing and re-synchronization of $N$ temporal photon pulses.
    pub fn demultiplex_train(&self, pulses: &[TemporalPhotonPulse]) -> Vec<DemuxSynchronizedArrival> {
        assert!(pulses.len() >= self.num_channels, "Pulse train must have at least num_channels photons");

        let mut arrivals = Vec::with_capacity(self.num_channels);
        let stages = (self.num_channels as f64).log2().ceil() as i32;

        for k in 0..self.num_channels {
            let p = &pulses[k];
            let spool = &self.delay_spools[k];

            let final_time_ns = p.emission_time_ns + spool.delay_ns();
            // Added small timing dispersion jitter from fiber transit: sigma_disp ≈ 0.05 ps/m
            let fiber_disp_jitter_ps = 0.05 * spool.length_m;
            let total_jitter_ps = (p.jitter_ps.powi(2) + fiber_disp_jitter_ps.powi(2)).sqrt();

            // Total transmission through EOM switch tree and fiber delay line
            let switch_trans = self.switch_efficiency.powi(stages);
            let total_trans = switch_trans * spool.transmission();

            arrivals.push(DemuxSynchronizedArrival {
                spatial_channel: k,
                original_pulse_id: p.pulse_id,
                final_arrival_time_ns: final_time_ns,
                arrival_jitter_ps: total_jitter_ps,
                path_transmission: total_trans,
                fiber_delay_length_m: spool.length_m,
            });
        }

        arrivals
    }

    /// Compute the Hong-Ou-Mandel interference visibility between two re-synchronized spatial channels:
    /// $$V_{\text{HOM}} = M_1 M_2 \exp\left(-\frac{\Delta t^2}{2 \sigma_{\text{coh}}^2}\right)$$
    pub fn evaluate_synchronized_hom_visibility(
        &self,
        arr_a: &DemuxSynchronizedArrival,
        arr_b: &DemuxSynchronizedArrival,
        photon_indistinguishability: f64,
        coherence_time_ps: f64,
    ) -> f64 {
        let delta_t_ps = (arr_a.final_arrival_time_ns - arr_b.final_arrival_time_ns).abs() * 1000.0;
        let temp_overlap = (-0.5 * (delta_t_ps / coherence_time_ps).powi(2)).exp();
        (photon_indistinguishability.powi(2) * temp_overlap).clamp(0.0, 1.0)
    }
}
