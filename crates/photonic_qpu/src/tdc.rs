//! Hardware FPGA Time-to-Digital Converter (TDC) & Quantum Coherence g^(2)(tau) Correlator.
//! Emulates sub-nanosecond physical single-photon timestamping and coincidence correlation electronics.

#[derive(Clone, Debug)]
pub struct TimeTaggedEvent {
    pub channel: u8,        // Detector Channel (0: Ch A, 1: Ch B)
    pub timestamp_ps: u64,  // Picosecond timestamp
}

#[derive(Clone, Debug)]
pub struct CorrelationHistogram {
    pub bin_width_ps: u64,
    pub max_delay_ps: i64,
    pub bins: Vec<usize>,
    pub center_bin: usize,
}

impl CorrelationHistogram {
    pub fn new(bin_width_ps: u64, num_bins: usize) -> Self {
        assert!(num_bins % 2 == 1, "Number of bins must be odd to center at tau = 0");
        let center_bin = num_bins / 2;
        let max_delay_ps = (center_bin as i64) * (bin_width_ps as i64);
        Self {
            bin_width_ps,
            max_delay_ps,
            bins: vec![0; num_bins],
            center_bin,
        }
    }

    /// Records a coincidence event between start detector and stop detector with delay tau = t_stop - t_start
    pub fn record_delay(&mut self, delay_ps: i64) {
        if delay_ps.abs() <= self.max_delay_ps {
            let offset_bins = (delay_ps as f64 / self.bin_width_ps as f64).round() as i64;
            let bin_idx = self.center_bin as i64 + offset_bins;
            if bin_idx >= 0 && (bin_idx as usize) < self.bins.len() {
                self.bins[bin_idx as usize] += 1;
            }
        }
    }

    /// Calculates g^(2)(0) normalized against the asymptotic background (tau -> infinity)
    pub fn g2_zero(&self) -> f64 {
        let center_val = self.bins[self.center_bin] as f64;
        let background = self.background_average();
        if background == 0.0 {
            0.0
        } else {
            center_val / background
        }
    }

    pub fn background_average(&self) -> f64 {
        // Average the outer 20% bins on both wings
        let wing_size = (self.bins.len() / 5).max(1);
        let left_sum: usize = self.bins[..wing_size].iter().sum();
        let right_sum: usize = self.bins[self.bins.len() - wing_size..].iter().sum();
        (left_sum + right_sum) as f64 / (2 * wing_size) as f64
    }

    /// Renders an ASCII correlation histogram showing the quantum antibunching dip
    pub fn render_ascii_histogram(&self, height: usize) -> String {
        let max_count = *self.bins.iter().max().unwrap_or(&1);
        if max_count == 0 {
            return "Empty Histogram\n".to_string();
        }

        let mut out = String::new();
        out.push_str("  ^ Coincidence Events\n");

        for row in (1..=height).rev() {
            let threshold = (row as f64 / height as f64) * (max_count as f64);
            out.push_str(&format!("  │ "));
            for (idx, &count) in self.bins.iter().enumerate() {
                if idx == self.center_bin {
                    if (count as f64) >= threshold {
                        out.push('▼');
                    } else {
                        out.push('│');
                    }
                } else if (count as f64) >= threshold {
                    out.push('█');
                } else {
                    out.push(' ');
                }
            }
            out.push('\n');
        }

        out.push_str("  └─");
        out.push_str(&"─".repeat(self.bins.len()));
        out.push_str("► Optical Delay τ (ps)\n");
        out.push_str(&format!(
            "    -{:5} ps                  τ=0 (dip)                  +{:5} ps\n",
            self.max_delay_ps, self.max_delay_ps
        ));

        out
    }
}

pub struct HardwareTdcEmulator {
    pub clock_jitter_ps: f64, // Detector timing jitter (default 30 ps FWHM for SNSPDs)
}

impl Default for HardwareTdcEmulator {
    fn default() -> Self {
        Self {
            clock_jitter_ps: 30.0,
        }
    }
}

impl HardwareTdcEmulator {
    /// Simulates a stream of single-photon emissions from a pulsed quantum emitter
    /// and correlates events into a Hanbury Brown-Twiss (HBT) second-order correlation histogram.
    pub fn simulate_hbt_single_photon_stream(
        &self,
        num_pulses: usize,
        repetition_period_ps: u64,
        single_photon_purity: f64, // e.g. 0.95 (5% multiphoton noise)
    ) -> CorrelationHistogram {
        let mut hist = CorrelationHistogram::new(50, 41); // 50 ps bins, 41 bins (-1000 ps to +1000 ps)

        let mut rng_state: u64 = 0xabcdef1234567890;

        for p in 0..num_pulses {
            let pulse_center_ps = (p as u64) * repetition_period_ps;

            // Generate deterministic LCG random float in [0, 1)
            rng_state = rng_state.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            let r_multiphoton = ((rng_state >> 33) as f64) / ((1u64 << 31) as f64);

            let is_multiphoton = r_multiphoton > single_photon_purity;

            if is_multiphoton {
                // Multiphoton event: Photons can hit both detectors simultaneously in the same pulse
                let t_start = pulse_center_ps;
                let t_stop = pulse_center_ps;
                hist.record_delay(t_stop as i64 - t_start as i64);
            }

            // Photons hitting adjacent pulses (side-peaks at tau = +/- T_rep)
            if p > 0 {
                let delay = -(repetition_period_ps as i64);
                if delay.abs() <= hist.max_delay_ps {
                    hist.record_delay(delay);
                }
            }
            if p + 1 < num_pulses {
                let delay = repetition_period_ps as i64;
                if delay.abs() <= hist.max_delay_ps {
                    hist.record_delay(delay);
                }
            }
        }

        hist
    }
}
