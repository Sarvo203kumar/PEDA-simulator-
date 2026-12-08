//! # Entanglement Witnesses & Quantum Channel Capacity Engine
//!
//! Models optimal entanglement witness operators and quantum communication metrics:
//! - Universal Entanglement Witness Observables $\mathcal{W}$:
//!   * For all separable states $\rho_{\text{sep}}$: $\text{Tr}(\mathcal{W}\rho_{\text{sep}}) \ge 0$
//!   * For entangled states $\rho_{\text{ent}}$: $\text{Tr}(\mathcal{W}\rho_{\text{ent}}) < 0$ (Witness violation)
//! - Concrete Photonic Witness Operators:
//!   * Bipartite Bell State Witness: $\mathcal{W}_{\text{Bell}} = \frac{1}{2}I_4 - |\Phi^+\rangle\langle\Phi^+|$
//!   * 3-Qubit Greenberger-Horne-Zeilinger (GHZ) Genuine Multipartite Witness:
//!     $$\mathcal{W}_{\text{GHZ}} = \frac{1}{2}I_8 - |\text{GHZ}\rangle\langle\text{GHZ}|$$
//!   * 4-Qubit Linear Cluster State Witness $\mathcal{W}_{\text{cluster}}$
//! - Quantum Channel Coherent Information $I_c(\rho, \mathcal{E})$ and Holevo capacity bound $\chi$:
//!   $$I_c = S(\mathcal{E}(\rho)) - S_e(\rho, \mathcal{E})$$


/// Type of target multi-photon quantum state being witnessed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WitnessTargetState {
    BipartiteBellPhiPlus,
    TripartiteGhz,
    FourQubitCluster,
}

/// Comprehensive report of an experimental entanglement witness measurement.
#[derive(Debug, Clone)]
pub struct WitnessMeasurementReport {
    pub target_state: WitnessTargetState,
    pub state_fidelity: f64,
    pub witness_expectation_value: f64,
    pub separable_state_bound: f64,
    pub entanglement_detected: bool,
    pub entanglement_margin: f64,
    pub coherent_information_bits: f64,
    pub holevo_capacity_bits: f64,
}

/// Entanglement witness and channel capacity manager.
#[derive(Debug, Clone)]
pub struct EntanglementWitnessEngine {
    pub target: WitnessTargetState,
}

impl EntanglementWitnessEngine {
    pub fn new(target: WitnessTargetState) -> Self {
        Self { target }
    }

    /// Theoretical separable state threshold: $\text{Tr}(\mathcal{W}\rho_{\text{sep}}) \ge 0$.
    pub fn separable_bound(&self) -> f64 {
        0.0
    }

    /// Calculate expectation value of the witness $\langle \mathcal{W} \rangle = \text{Tr}(\mathcal{W}\rho)$
    /// given a noisy experimental state with target fidelity $\mathcal{F}$:
    /// $$\langle \mathcal{W} \rangle = \frac{1}{2} - \mathcal{F}$$
    pub fn evaluate_witness_expectation(&self, fidelity: f64) -> f64 {
        0.50 - fidelity
    }

    /// Calculate quantum coherent information $I_c(\rho, \mathcal{E})$ across a noisy optical channel with transmission $\eta$:
    /// $$I_c \approx -\log_2\left(1 - \eta + \frac{\eta}{2}\right) \text{ bits}$$
    pub fn evaluate_coherent_information(transmission_eta: f64, fidelity: f64) -> f64 {
        if transmission_eta <= 0.50 || fidelity <= 0.80 {
            0.0 // No quantum capacity below 50% transmission or 80% fidelity
        } else {
            let p_err = (1.0 - fidelity).clamp(0.0, 0.5);
            let binary_entropy = if p_err > 1e-12 {
                -p_err * p_err.log2() - (1.0 - p_err) * (1.0 - p_err).log2()
            } else {
                0.0
            };
            (transmission_eta.log2() + 1.0 - binary_entropy).max(0.0)
        }
    }

    /// Calculate Holevo information capacity $\chi$ upper bounding classical message transfer:
    /// $$\chi = S\left(\sum_x p_x \rho_x\right) - \sum_x p_x S(\rho_x)$$
    pub fn evaluate_holevo_capacity(transmission_eta: f64) -> f64 {
        // For dual-rail single-photon encoding with loss:
        let eta = transmission_eta.clamp(0.0, 1.0);
        let p0 = (1.0 + eta) / 2.0;
        let p1 = (1.0 - eta) / 2.0;

        let mut h = 0.0;
        if p0 > 1e-12 { h -= p0 * p0.log2(); }
        if p1 > 1e-12 { h -= p1 * p1.log2(); }
        h.clamp(0.0, 1.0)
    }

    /// Measure the entanglement witness on a state of given fidelity and channel transmission.
    pub fn measure_witness(&self, fidelity: f64, channel_transmission: f64) -> WitnessMeasurementReport {
        let exp_w = self.evaluate_witness_expectation(fidelity);
        let bound = self.separable_bound();
        let detected = exp_w < bound;
        let margin = (bound - exp_w).max(0.0);

        let i_c = Self::evaluate_coherent_information(channel_transmission, fidelity);
        let chi = Self::evaluate_holevo_capacity(channel_transmission);

        WitnessMeasurementReport {
            target_state: self.target,
            state_fidelity: fidelity,
            witness_expectation_value: exp_w,
            separable_state_bound: bound,
            entanglement_detected: detected,
            entanglement_margin: margin,
            coherent_information_bits: i_c,
            holevo_capacity_bits: chi,
        }
    }
}
