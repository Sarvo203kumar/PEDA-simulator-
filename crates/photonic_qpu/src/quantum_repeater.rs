//! # Long-Distance Quantum Repeater & Entanglement Swapping Network
//!
//! Models modular quantum repeater architectures overcoming exponential optical fiber loss:
//! - Elementary link heralded Bell pair generation over distance $L_0$:
//!   $$\eta_{\text{link}} = 10^{-\alpha L_0 / 10} \cdot \eta_{\text{det}}^2 \cdot \eta_{\text{mem}}^2$$
//! - Nested entanglement swapping at intermediate memory nodes via optical Bell-State Measurements (BSM):
//!   $$\mathcal{F}_{\text{swap}} = \mathcal{F}_1 \mathcal{F}_2 + \frac{(1 - \mathcal{F}_1)(1 - \mathcal{F}_2)}{3}$$
//! - BBPSSW Entanglement Purification Protocol boosting Bell fidelity above the QKD threshold ($\mathcal{F} > 0.85$):
//!   $$\mathcal{F}_{\text{pur}} = \frac{\mathcal{F}^2 + \frac{1}{9}(1 - \mathcal{F})^2}{\mathcal{F}^2 + \frac{2}{3}\mathcal{F}(1 - \mathcal{F}) + \frac{5}{9}(1 - \mathcal{F})^2}$$
//! - Pirandola-Laurenza-Ottaviani-Banchi (PLOB) repeaterless secret key capacity bound:
//!   $$K_{\text{PLOB}} = -\log_2(1 - \eta_{\text{direct}})$$
//! - Demonstration of polynomial vs exponential scaling: repeater rate surpasses direct fiber channel by orders of magnitude at $> 150\ \text{km}$.

/// Quantum repeater network node configuration.
#[derive(Debug, Clone)]
pub struct RepeaterNodeConfig {
    /// Total distance between end users Alice and Bob in km (e.g. 300.0 km).
    pub total_distance_km: f64,
    /// Number of intermediate repeater nodes (e.g. 7 nodes -> 8 elementary links, 2^3 nested levels).
    pub num_repeater_nodes: usize,
    /// Fiber attenuation in dB/km at 1550 nm (e.g. 0.18 dB/km).
    pub fiber_attenuation_db_per_km: f64,
    /// Speed of light in fiber in km/s (nominal 200,000 km/s).
    pub speed_of_light_fiber_km_s: f64,
    /// Single-photon detector system efficiency $\eta_{\text{det}}$ (e.g. 0.95).
    pub detector_efficiency: f64,
    /// Quantum memory retrieval efficiency $\eta_{\text{mem}}$ (e.g. 0.85).
    pub memory_efficiency: f64,
    /// Bell state measurement success probability at swap nodes (0.50 for linear optics).
    pub bsm_success_probability: f64,
    /// Single-photon source repetition rate in MHz (e.g. 50.0 MHz).
    pub source_rep_rate_mhz: f64,
    /// Quantum memory temporal multimode multiplexing capacity (e.g. 250 modes).
    pub multimode_capacity: usize,
}

impl Default for RepeaterNodeConfig {
    fn default() -> Self {
        Self {
            total_distance_km: 300.0,
            num_repeater_nodes: 7, // 8 elementary links -> 3 swapping levels
            fiber_attenuation_db_per_km: 0.18,
            speed_of_light_fiber_km_s: 200_000.0,
            detector_efficiency: 0.95,
            memory_efficiency: 0.85,
            bsm_success_probability: 0.50,
            source_rep_rate_mhz: 50.0,
            multimode_capacity: 250,
        }
    }
}

/// Comprehensive report comparing repeater network to direct fiber transmission.
#[derive(Debug, Clone)]
pub struct QuantumRepeaterReport {
    pub total_distance_km: f64,
    pub elementary_link_distance_km: f64,
    pub num_swapping_levels: usize,
    pub direct_fiber_transmission: f64,
    pub plob_capacity_bound_hz: f64,
    pub direct_key_rate_hz: f64,
    pub elementary_link_rate_hz: f64,
    pub end_to_end_repeater_rate_hz: f64,
    pub repeater_rate_advantage_ratio: f64,
    pub raw_end_to_end_fidelity: f64,
    pub purified_end_to_end_fidelity: f64,
    pub purification_success_probability: f64,
}

/// Quantum repeater network simulation engine.
#[derive(Debug, Clone)]
pub struct QuantumRepeaterEngine {
    pub config: RepeaterNodeConfig,
}

impl QuantumRepeaterEngine {
    pub fn new(config: RepeaterNodeConfig) -> Self {
        Self { config }
    }

    /// Length of each elementary link in km: $L_0 = L_{\text{total}} / (N_{\text{nodes}} + 1)$.
    pub fn elementary_link_length_km(&self) -> f64 {
        self.config.total_distance_km / ((self.config.num_repeater_nodes + 1) as f64)
    }

    /// Number of binary swapping hierarchy levels: $n = \log_2(N_{\text{links}})$.
    pub fn num_swapping_levels(&self) -> usize {
        let num_links = self.config.num_repeater_nodes + 1;
        let levels = (num_links as f64).log2().round() as usize;
        levels.max(1)
    }

    /// Direct unrepeatered fiber transmission probability:
    /// $$\eta_{\text{direct}} = 10^{-\alpha L_{\text{total}} / 10}$$
    pub fn direct_fiber_transmission(&self) -> f64 {
        let loss_db = self.config.fiber_attenuation_db_per_km * self.config.total_distance_km;
        10.0f64.powf(-loss_db / 10.0)
    }

    /// PLOB repeaterless fundamental capacity limit in bits/second:
    /// $$K_{\text{PLOB}} = -\log_2(1 - \eta_{\text{direct}}) \cdot R_{\text{rep}}$$
    pub fn plob_capacity_bound_hz(&self) -> f64 {
        let eta = self.direct_fiber_transmission();
        let bound_per_pulse = -(1.0 - eta).log2();
        bound_per_pulse * (self.config.source_rep_rate_mhz * 1e6)
    }

    /// Elementary link heralded entanglement rate in Hz:
    /// $$R_0 = \frac{c / n}{2 L_0} \cdot P_{\text{link}}$$
    pub fn elementary_link_rate_hz(&self) -> f64 {
        let l0 = self.elementary_link_length_km();
        let link_loss_db = self.config.fiber_attenuation_db_per_km * l0;
        let trans_link = 10.0f64.powf(-link_loss_db / 10.0);

        let p_link = trans_link * self.config.detector_efficiency.powi(2) * self.config.memory_efficiency.powi(2);
        let round_trip_time_s = (2.0 * l0) / self.config.speed_of_light_fiber_km_s;
        let rep_limit_hz = (self.config.multimode_capacity as f64) / round_trip_time_s;

        rep_limit_hz * p_link
    }

    /// End-to-end entanglement generation rate after $n$ hierarchical swaps in Hz:
    /// $$R_{\text{e2e}} \approx R_0 \cdot \left(\frac{P_{\text{BSM}}}{2}\right)^n$$
    pub fn end_to_end_repeater_rate_hz(&self) -> f64 {
        let r0 = self.elementary_link_rate_hz();
        let levels = self.num_swapping_levels();
        // Memory-assisted synchronization factor: P_swap = P_BSM
        let swap_factor = self.config.bsm_success_probability.powi(levels as i32);
        (r0 * swap_factor).max(1e-6)
    }

    /// Execute BBPSSW Entanglement Purification Protocol:
    /// Consumes two Bell pairs with fidelity $\mathcal{F}$ and applies bilateral CNOT + Z-basis check.
    pub fn purify_entanglement(&self, raw_fidelity: f64) -> (f64, f64) {
        let f = raw_fidelity;
        let p_pass = f.powi(2) + (2.0 / 3.0) * f * (1.0 - f) + (5.0 / 9.0) * (1.0 - f).powi(2);
        let f_pur = (f.powi(2) + (1.0 / 9.0) * (1.0 - f).powi(2)) / p_pass;
        (f_pur.clamp(0.0, 1.0), p_pass.clamp(0.0, 1.0))
    }

    /// Evaluate complete end-to-end repeater performance against direct fiber baseline.
    pub fn evaluate_network(&self) -> QuantumRepeaterReport {
        let l0 = self.elementary_link_length_km();
        let levels = self.num_swapping_levels();
        let eta_direct = self.direct_fiber_transmission();
        let plob_hz = self.plob_capacity_bound_hz();
        let direct_rate = eta_direct * (self.config.source_rep_rate_mhz * 1e6) * self.config.detector_efficiency.powi(2);

        let r0 = self.elementary_link_rate_hz();
        let r_repeater = self.end_to_end_repeater_rate_hz();
        let advantage = if direct_rate > 1e-15 {
            r_repeater / direct_rate
        } else {
            1e12
        };

        // Elementary link fidelity (starts at 0.985)
        let mut fid: f64 = 0.985;
        // Fidelity degrades with each swap level: F_new = F^2 + (1-F)^2 / 3
        for _ in 0..levels {
            fid = fid * fid + (1.0 - fid).powi(2) / 3.0;
        }

        // Apply 1 round of BBPSSW purification
        let (f_pur, p_pur) = self.purify_entanglement(fid);

        QuantumRepeaterReport {
            total_distance_km: self.config.total_distance_km,
            elementary_link_distance_km: l0,
            num_swapping_levels: levels,
            direct_fiber_transmission: eta_direct,
            plob_capacity_bound_hz: plob_hz,
            direct_key_rate_hz: direct_rate,
            elementary_link_rate_hz: r0,
            end_to_end_repeater_rate_hz: r_repeater,
            repeater_rate_advantage_ratio: advantage,
            raw_end_to_end_fidelity: fid,
            purified_end_to_end_fidelity: f_pur,
            purification_success_probability: p_pur,
        }
    }
}
