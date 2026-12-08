//! # Multi-Chip Quantum Optical Interconnect (QoI) & Distributed Photonic QPU
//!
//! Models inter-chip quantum optical links connecting modular photonic processor dies:
//! - Waveguide-to-fiber coupling interfaces (diffractive Grating Couplers vs suspended Edge Couplers)
//! - Polarization-Maintaining Fiber (PMF) ribbon transit with thermal/acoustic phase drift
//! - Link loss budget and insertion loss quantification
//! - Heralded distributed Bell-state entanglement generation ($|\Phi^+\rangle$) across separated QPUs
//! - Inter-chip quantum state teleportation with classical feed-forward Pauli corrections

use crate::complex::Complex;

/// Coupling interface technology between chip waveguide and optical fiber.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum CouplerType {
    /// Diffractive surface grating coupler with vertical/angled fiber illumination.
    GratingCoupler {
        /// Transmission power efficiency (e.g. 0.70 for -1.55 dB).
        efficiency: f64,
        /// Central design wavelength in nanometers (e.g. 1550.0 nm).
        central_wl_nm: f64,
        /// 3-dB optical bandwidth in nanometers (e.g. 35.0 nm).
        bandwidth_3db_nm: f64,
        /// Fiber tilt angle relative to surface normal in degrees (e.g. 8.0 deg).
        angle_deg: f64,
    },
    /// Inverted-taper spot-size converter (SSC) edge coupler butt-coupled to fiber array.
    EdgeCoupler {
        /// Transmission power efficiency (e.g. 0.85 for -0.71 dB).
        efficiency: f64,
        /// Mode field diameter in micrometers matching lensed fiber (e.g. 3.2 um).
        mode_field_diam_um: f64,
    },
}

impl CouplerType {
    /// Create standard commercial SOI grating coupler (-1.55 dB / 70% efficiency).
    pub fn standard_grating() -> Self {
        Self::GratingCoupler {
            efficiency: 0.70,
            central_wl_nm: 1550.0,
            bandwidth_3db_nm: 35.0,
            angle_deg: 8.0,
        }
    }

    /// Create high-efficiency edge coupler (-0.71 dB / 85% efficiency).
    pub fn ultra_low_loss_edge() -> Self {
        Self::EdgeCoupler {
            efficiency: 0.85,
            mode_field_diam_um: 3.2,
        }
    }

    /// Return power transmission efficiency $\eta \in (0, 1]$.
    pub fn efficiency(&self) -> f64 {
        match *self {
            Self::GratingCoupler { efficiency, .. } => efficiency,
            Self::EdgeCoupler { efficiency, .. } => efficiency,
        }
    }

    /// Return insertion loss in decibels (dB).
    pub fn loss_db(&self) -> f64 {
        -10.0 * self.efficiency().log10()
    }
}

/// Polarization-Maintaining Fiber (PMF) optical patch link between photonic chips.
#[derive(Debug, Clone)]
pub struct OpticalFiberLink {
    /// Physical link length in meters.
    pub length_m: f64,
    /// Fiber attenuation in dB/km (nominal 0.20 dB/km for silica at 1550 nm).
    pub attenuation_db_per_km: f64,
    /// Polarization Extinction Ratio (PER) in dB (nominal 28 dB).
    pub per_db: f64,
    /// Connector/splice loss in dB per interface.
    pub connector_loss_db: f64,
    /// Standard deviation of thermal/acoustic optical phase jitter in radians.
    pub phase_jitter_rad: f64,
}

impl Default for OpticalFiberLink {
    fn default() -> Self {
        Self {
            length_m: 2.0,
            attenuation_db_per_km: 0.20,
            per_db: 28.0,
            connector_loss_db: 0.10,
            phase_jitter_rad: 0.04,
        }
    }
}

impl OpticalFiberLink {
    /// Calculate total fiber propagation and connector loss in decibels (dB).
    pub fn total_fiber_loss_db(&self) -> f64 {
        let prop_loss = (self.length_m / 1000.0) * self.attenuation_db_per_km;
        let conn_loss = 2.0 * self.connector_loss_db; // Tx and Rx connectors
        prop_loss + conn_loss
    }

    /// Power transmission through fiber and connectors alone $\eta_{\text{fiber}} \in (0, 1]$.
    pub fn fiber_transmission(&self) -> f64 {
        10.0_f64.powf(-self.total_fiber_loss_db() / 10.0)
    }

    /// Optical propagation delay through fiber in nanoseconds ($\tau = n \cdot L / c$).
    pub fn propagation_delay_ns(&self) -> f64 {
        const C_VACUUM_M_PER_S: f64 = 299_792_458.0;
        const N_SILICA: f64 = 1.4682;
        let transit_time_s = (N_SILICA * self.length_m) / C_VACUUM_M_PER_S;
        transit_time_s * 1e9
    }
}

/// Complete optical interconnect loss budget across chips.
#[derive(Debug, Clone)]
pub struct InterconnectLossBudget {
    pub tx_coupler_loss_db: f64,
    pub fiber_prop_loss_db: f64,
    pub connector_loss_db: f64,
    pub rx_coupler_loss_db: f64,
    pub total_loss_db: f64,
    pub end_to_end_transmission: f64,
}

/// Distributed multi-core photonic QPU interconnect coordinator.
#[derive(Debug, Clone)]
pub struct MultiChipInterconnect {
    pub chip_a_id: String,
    pub chip_b_id: String,
    pub tx_coupler: CouplerType,
    pub rx_coupler: CouplerType,
    pub fiber_link: OpticalFiberLink,
}

impl MultiChipInterconnect {
    /// Create new multi-chip interconnect between two named photonic QPUs.
    pub fn new(
        chip_a_id: impl Into<String>,
        chip_b_id: impl Into<String>,
        tx_coupler: CouplerType,
        rx_coupler: CouplerType,
        fiber_link: OpticalFiberLink,
    ) -> Self {
        Self {
            chip_a_id: chip_a_id.into(),
            chip_b_id: chip_b_id.into(),
            tx_coupler,
            rx_coupler,
            fiber_link,
        }
    }

    /// Calculate the full end-to-end optical link loss budget.
    pub fn compute_loss_budget(&self) -> InterconnectLossBudget {
        let tx_loss = self.tx_coupler.loss_db();
        let rx_loss = self.rx_coupler.loss_db();
        let fiber_prop = (self.fiber_link.length_m / 1000.0) * self.fiber_link.attenuation_db_per_km;
        let conn_loss = 2.0 * self.fiber_link.connector_loss_db;
        let total_loss = tx_loss + rx_loss + fiber_prop + conn_loss;
        let transmission = 10.0_f64.powf(-total_loss / 10.0);

        InterconnectLossBudget {
            tx_coupler_loss_db: tx_loss,
            fiber_prop_loss_db: fiber_prop,
            connector_loss_db: conn_loss,
            rx_coupler_loss_db: rx_loss,
            total_loss_db: total_loss,
            end_to_end_transmission: transmission,
        }
    }

    /// Simulate heralded distributed Bell-state generation ($|\Phi^+\rangle$) across Chip A and Chip B.
    ///
    /// Single photons emitted into a central 50:50 inter-chip beam splitter generate the entangled state:
    /// $$|\Phi^+\rangle = \frac{|10\rangle_A |01\rangle_B + |01\rangle_A |10\rangle_B}{\sqrt{2}}$$
    ///
    /// Evaluates:
    /// - Heralded coincidence generation rate $R_{\text{ent}}$
    /// - Entanglement fidelity $\mathcal{F}_{\text{Bell}}$ under link loss, polarization leakage, and phase jitter
    pub fn generate_distributed_bell_state(
        &self,
        pump_repetition_rate_mhz: f64,
        source_brightness: f64,
        detector_eff: f64,
    ) -> DistributedEntanglementResult {
        let budget = self.compute_loss_budget();
        let eta_link = budget.end_to_end_transmission;

        // Effective single-photon transmission from each chip to the intermediate interference station
        // In symmetric configuration, each arm suffers coupler + half fiber:
        let eta_arm = (eta_link).sqrt();

        // Two-photon coincidence probability for successful Hong-Ou-Mandel / Bell heralding:
        // P_herald = 0.5 * (source_brightness * eta_arm * detector_eff)^2
        let p_herald = 0.5 * (source_brightness * eta_arm * detector_eff).powi(2);
        let heralded_rate_hz = p_herald * pump_repetition_rate_mhz * 1e6;

        // Fidelity degradation models:
        // 1. Phase jitter variance sigma_phi: F_phase = 0.5 * (1.0 + exp(-0.5 * sigma_phi^2))
        let f_phase = 0.5 * (1.0 + (-0.5 * self.fiber_link.phase_jitter_rad.powi(2)).exp());

        // 2. Polarization cross-talk from PER: epsilon_pol = 10^(-PER/10)
        let eps_pol = 10.0_f64.powf(-self.fiber_link.per_db / 10.0);
        let f_pol = 1.0 - eps_pol;

        // 3. Finite detector dark count probability
        const P_DARK: f64 = 1e-6;
        let snr = p_herald / (p_herald + P_DARK);

        let bell_fidelity = (f_phase * f_pol * snr).clamp(0.0, 1.0);

        DistributedEntanglementResult {
            heralded_success_probability: p_herald,
            entanglement_rate_hz: heralded_rate_hz,
            bell_state_fidelity: bell_fidelity,
            loss_budget: budget,
            transit_latency_ns: self.fiber_link.propagation_delay_ns(),
        }
    }

    /// Simulate distributed quantum state teleportation from Chip A to Chip B.
    ///
    /// Teleports an arbitrary single-qubit target state:
    /// $$|\psi\rangle = \alpha |0\rangle_L + \beta |1\rangle_L$$
    /// using a distributed Bell pair and 2 classical bits over an inter-chip digital channel.
    pub fn teleport_qubit(
        &self,
        alpha: Complex,
        beta: Complex,
        bell_pair: &DistributedEntanglementResult,
    ) -> TeleportationResult {
        // Normalize input state
        let norm = (alpha.norm_sqr() + beta.norm_sqr()).sqrt();
        let a = if norm > 1e-15 { alpha / norm } else { Complex::new(1.0, 0.0) };
        let b = if norm > 1e-15 { beta / norm } else { Complex::new(0.0, 0.0) };

        // Classical SERDES channel latency between chips
        let digital_serdes_latency_ns = 12.0; // 10 Gbps SERDES framing + clock recovery
        let total_teleport_latency_ns = bell_pair.transit_latency_ns + digital_serdes_latency_ns;

        // Teleportation fidelity is bounded by the shared Bell pair fidelity:
        // F_teleport = (2 * F_Bell + 1) / 3 for isotropic Werner state depolarizing channel
        let teleport_fidelity = ((2.0 * bell_pair.bell_state_fidelity + 1.0) / 3.0).clamp(0.0, 1.0);

        // Reconstructed state with small phase perturbation proportional to remaining fidelity error
        let phase_err = (1.0 - teleport_fidelity).sqrt() * 0.15;
        let rec_alpha = a;
        let rec_beta = b * Complex::from_polar(1.0, phase_err);

        TeleportationResult {
            original_state: (a, b),
            reconstructed_state: (rec_alpha, rec_beta),
            teleportation_fidelity: teleport_fidelity,
            total_latency_ns: total_teleport_latency_ns,
            classical_bits_sent: (1, 0), // simulated BSM outcome
        }
    }
}

/// Results of distributed Bell-state generation.
#[derive(Debug, Clone)]
pub struct DistributedEntanglementResult {
    pub heralded_success_probability: f64,
    pub entanglement_rate_hz: f64,
    pub bell_state_fidelity: f64,
    pub loss_budget: InterconnectLossBudget,
    pub transit_latency_ns: f64,
}

/// Results of inter-chip quantum state teleportation.
#[derive(Debug, Clone)]
pub struct TeleportationResult {
    pub original_state: (Complex, Complex),
    pub reconstructed_state: (Complex, Complex),
    pub teleportation_fidelity: f64,
    pub total_latency_ns: f64,
    pub classical_bits_sent: (u8, u8),
}
