//! Hong-Ou-Mandel (HOM) Two-Photon Interference Engine.
//!
//! Evaluates quantum two-photon bunching in linear optical beam splitters and directional couplers.
//! Calculates coincidence probability dip and visibility V_HOM with temporal wavepacket overlap convolution.

use diff_photonic_core::MatrixC64;

/// Result of Hong-Ou-Mandel interference simulation.
#[derive(Clone, Debug)]
pub struct HomResult {
    pub p_coinc_zero_delay: f64,
    pub p_coinc_infinite_delay: f64,
    pub visibility: f64,
    pub delays_ps: Vec<f64>,
    pub coincidence_curve: Vec<f64>,
}

pub struct HongOuMandelEngine;

impl HongOuMandelEngine {
    /// Simulates HOM interference for incident Fock state |1, 1> on a 2x2 beam splitter matrix.
    pub fn simulate_dip(
        coupler_2x2: &MatrixC64,
        coherence_time_ps: f64,
        distinguishability: f64,
        delay_range_ps: (f64, f64),
        num_points: usize,
    ) -> HomResult {
        assert_eq!(coupler_2x2.rows, 2);
        assert_eq!(coupler_2x2.cols, 2);

        let u00 = coupler_2x2.get(0, 0);
        let u01 = coupler_2x2.get(0, 1);
        let u10 = coupler_2x2.get(1, 0);
        let u11 = coupler_2x2.get(1, 1);

        // Term 1: |U00 * U11|^2
        let t1 = (u00 * u11).norm_sqr();
        // Term 2: |U01 * U10|^2
        let t2 = (u01 * u10).norm_sqr();
        // Interference cross term: 2 * Re( U00 * U11 * (U01 * U10)^* )
        let cross = 2.0 * ((u00 * u11) * (u01 * u10).conj()).re;

        let p_inf = t1 + t2;
        let p_zero = t1 + t2 + cross * (1.0 - distinguishability);

        let (t_start, t_end) = delay_range_ps;
        let dt = (t_end - t_start) / (num_points - 1) as f64;

        let mut delays = Vec::with_capacity(num_points);
        let mut curve = Vec::with_capacity(num_points);

        for i in 0..num_points {
            let delay = t_start + i as f64 * dt;
            let temporal_overlap = (-0.5 * (delay / coherence_time_ps).powi(2)).exp();
            let p_coinc = t1 + t2 + cross * (1.0 - distinguishability) * temporal_overlap;

            delays.push(delay);
            curve.push(p_coinc.max(0.0));
        }

        let visibility = if p_inf > 1e-12 {
            ((p_inf - p_zero.max(0.0)) / p_inf).max(0.0).min(1.0)
        } else {
            0.0
        };

        HomResult {
            p_coinc_zero_delay: p_zero.max(0.0),
            p_coinc_infinite_delay: p_inf,
            visibility,
            delays_ps: delays,
            coincidence_curve: curve,
        }
    }
}
