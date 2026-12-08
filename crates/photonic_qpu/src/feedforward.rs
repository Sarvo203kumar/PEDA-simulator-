//! Nanosecond Active Electro-Optic Feed-Forward & Optical Delay Line Timing Engine.
//! Implements dynamic real-time quantum switching (KLM protocol / MBQC deterministic feed-forward).
//! Verifies optical fiber delay line length vs. electronic control latency budget.

/// Models an optical fiber delay line spool for single-photon storage
#[derive(Clone, Debug)]
pub struct OpticalDelayLine {
    pub length_m: f64,
    pub refractive_index: f64,
    pub loss_db_per_km: f64,
}

impl OpticalDelayLine {
    /// Standard single-mode silica optical fiber (SMF-28) spool at 1550 nm
    pub fn smf28(length_m: f64) -> Self {
        Self {
            length_m,
            refractive_index: 1.4682,
            loss_db_per_km: 0.18, // Ultra-low loss telecom fiber
        }
    }

    /// Computes photon transit delay in nanoseconds: tau = (n_g * L) / c
    pub fn optical_delay_ns(&self) -> f64 {
        const C_VACUUM: f64 = 299_792_458.0; // m/s
        let transit_sec = (self.refractive_index * self.length_m) / C_VACUUM;
        transit_sec * 1e9
    }

    /// Computes transmission efficiency eta through the delay spool
    pub fn transmission_efficiency(&self) -> f64 {
        let loss_db = (self.length_m / 1000.0) * self.loss_db_per_km;
        10.0f64.powf(-loss_db / 10.0)
    }
}

/// Electronic control path latency breakdown
#[derive(Clone, Debug)]
pub struct ElectronicControlBudget {
    pub snspd_detection_latency_ns: f64,
    pub cable_propagation_ns: f64,
    pub fpga_discriminator_latency_ns: f64,
    pub rf_driver_rise_time_ns: f64,
}

impl Default for ElectronicControlBudget {
    fn default() -> Self {
        Self {
            snspd_detection_latency_ns: 12.5,   // Superconducting Nanowire jitter & pulse edge
            cable_propagation_ns: 5.0,          // 1.0 m high-speed SMA coaxial cable (vf = 0.66)
            fpga_discriminator_latency_ns: 20.0,// Ultrascale+ FPGA decision logic & LUT pipeline
            rf_driver_rise_time_ns: 8.5,        // High-voltage RF pulse amplifier to V_pi (1.8 V)
        }
    }
}

impl ElectronicControlBudget {
    pub fn total_latency_ns(&self) -> f64 {
        self.snspd_detection_latency_ns
            + self.cable_propagation_ns
            + self.fpga_discriminator_latency_ns
            + self.rf_driver_rise_time_ns
    }
}

#[derive(Clone, Debug)]
pub struct FeedForwardTimingReport {
    pub fiber_length_m: f64,
    pub optical_delay_ns: f64,
    pub electronic_latency_ns: f64,
    pub timing_slack_ns: f64,
    pub is_physically_realizable: bool,
    pub fiber_transmission: f64,
}

pub struct ActiveFeedForwardEngine;

impl ActiveFeedForwardEngine {
    /// Computes the complete timing budget and determines if active feed-forward can close in time
    pub fn evaluate_timing_budget(
        delay_line: &OpticalDelayLine,
        electronics: &ElectronicControlBudget,
    ) -> FeedForwardTimingReport {
        let opt_delay = delay_line.optical_delay_ns();
        let elec_latency = electronics.total_latency_ns();
        let timing_slack = opt_delay - elec_latency;

        FeedForwardTimingReport {
            fiber_length_m: delay_line.length_m,
            optical_delay_ns: opt_delay,
            electronic_latency_ns: elec_latency,
            timing_slack_ns: timing_slack,
            is_physically_realizable: timing_slack > 0.0,
            fiber_transmission: delay_line.transmission_efficiency(),
        }
    }

    /// Simulates real-time conditional optical switching:
    /// Ancilla detection event -> Conditional V_pi pulse applied to Thin-Film Lithium Niobate (TFLN) modulator.
    pub fn simulate_conditional_switching(
        detector_clicked: bool,
        timing: &FeedForwardTimingReport,
    ) -> (f64, &'static str) {
        if !timing.is_physically_realizable {
            return (0.0, "TIMING_VIOLATION: Optical photon arrived before RF voltage settled!");
        }

        if detector_clicked {
            // Apply corrective Pauli Z (pi phase flip via V_pi pulse = 1.8V)
            (1.8, "APPLIED_V_PI: Phase shift pi applied in-flight!")
        } else {
            // No correction required
            (0.0, "PASSTHROUGH: 0V, identity gate maintained.")
        }
    }
}
