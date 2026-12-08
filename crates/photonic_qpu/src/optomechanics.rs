//! # Quantum Optomechanical Transduction (Microwave-to-Optical)
//!
//! Models coherent quantum state conversion between superconducting microwave qubits and telecom photons:
//! - Coupled Optomechanical System:
//!   * Superconducting Coplanar Resonator: $\omega_{\text{mw}} = 2\pi \times 5.0\ \text{GHz}$
//!   * Optical Micro-Ring Resonator: $\omega_{\text{opt}} = 2\pi \times 193.4\ \text{THz}$ ($1550\ \text{nm}$)
//!   * High-Frequency Phonon Breathing Mode: $\Omega_m = 2\pi \times 5.0\ \text{GHz}$, damping $\gamma_m$
//! - Radiation-Pressure Interaction Hamiltonian:
//!   $$H_{\text{int}} = \hbar g_{0, \text{opt}} a^\dagger a (b + b^\dagger) + \hbar g_{0, \text{mw}} c^\dagger c (b + b^\dagger)$$
//! - Multi-Photon Parametric Drive Cooperativities:
//!   $$C_{\text{opt}} = \frac{4 n_{\text{opt}} g_{0, \text{opt}}^2}{\kappa_{\text{opt}} \gamma_m}, \quad C_{\text{mw}} = \frac{4 n_{\text{mw}} g_{0, \text{mw}}^2}{\kappa_{\text{mw}} \gamma_m}$$
//! - End-to-End Quantum Transduction Efficiency:
//!   $$\eta_{\text{trans}} = \eta_{\text{ext, opt}} \cdot \eta_{\text{ext, mw}} \cdot \frac{4 C_{\text{opt}} C_{\text{mw}}}{(1 + C_{\text{opt}} + C_{\text{mw}})^2}$$
//! - Added Noise Quanta and Quantum State Transfer Fidelity:
//!   $$N_{\text{add}} = \frac{n_{\text{th}}}{C_{\text{opt}}} + \frac{1 - \eta_{\text{ext, opt}}}{\eta_{\text{ext, opt}}}, \quad \mathcal{F}_{\text{trans}} = \frac{1}{1 + N_{\text{add}}}$$

/// Physical parameters defining a microwave-to-optical quantum transducer.
#[derive(Debug, Clone)]
pub struct OptomechanicalTransducerConfig {
    pub omega_mw_ghz: f64,
    pub omega_opt_thz: f64,
    pub omega_mech_ghz: f64,
    pub gamma_mech_khz: f64,
    pub kappa_mw_mhz: f64,
    pub kappa_mw_ext_mhz: f64,
    pub kappa_opt_mhz: f64,
    pub kappa_opt_ext_mhz: f64,
    pub g0_opt_khz: f64,
    pub g0_mw_khz: f64,
    pub temperature_mk: f64,
}

impl Default for OptomechanicalTransducerConfig {
    fn default() -> Self {
        Self {
            omega_mw_ghz: 5.0,
            omega_opt_thz: 193.4, // 1550 nm telecom wavelength
            omega_mech_ghz: 5.0,
            gamma_mech_khz: 50.0,
            kappa_mw_mhz: 1.0,
            kappa_mw_ext_mhz: 0.92, // 92% overcoupled
            kappa_opt_mhz: 20.0,
            kappa_opt_ext_mhz: 18.2, // 91% overcoupled
            g0_opt_khz: 800.0,
            g0_mw_khz: 500.0,
            temperature_mk: 20.0, // Dilution refrigerator base temperature
        }
    }
}

/// Comprehensive report of quantum transduction performance.
#[derive(Debug, Clone)]
pub struct TransductionReport {
    pub optical_intra_cavity_photons: f64,
    pub microwave_intra_cavity_photons: f64,
    pub optical_cooperativity: f64,
    pub microwave_cooperativity: f64,
    pub internal_conversion_efficiency: f64,
    pub external_coupling_efficiency: f64,
    pub total_end_to_end_efficiency: f64,
    pub thermal_phonon_occupancy: f64,
    pub added_noise_quanta: f64,
    pub quantum_state_transfer_fidelity: f64,
    pub is_quantum_regime: bool,
}

/// Quantum optomechanical transducer simulation engine.
#[derive(Debug, Clone)]
pub struct OptomechanicalEngine {
    pub config: OptomechanicalTransducerConfig,
}

impl OptomechanicalEngine {
    pub fn new(config: OptomechanicalTransducerConfig) -> Self {
        Self { config }
    }

    pub fn default_engine() -> Self {
        Self::new(OptomechanicalTransducerConfig::default())
    }

    /// Calculate mechanical thermal phonon occupancy via Bose-Einstein distribution:
    /// $$n_{\text{th}} = \frac{1}{\exp\left(\frac{\hbar \Omega_m}{k_B T}\right) - 1} \approx \frac{k_B T}{\hbar \Omega_m}$$
    pub fn thermal_phonon_occupancy(&self) -> f64 {
        const HBAR: f64 = 1.054571817e-34;
        const KB: f64 = 1.380649e-23;

        let omega_m_rad = self.config.omega_mech_ghz * 1e9 * 2.0 * std::f64::consts::PI;
        let t_kelvin = self.config.temperature_mk * 1e-3;

        let x = (HBAR * omega_m_rad) / (KB * t_kelvin.max(1e-6));
        if x > 50.0 {
            0.0
        } else if x < 1e-4 {
            1.0 / x
        } else {
            1.0 / (x.exp() - 1.0)
        }
    }

    /// Calculate parametric cooperativity $C = \frac{4 n g_0^2}{\kappa \gamma_m}$.
    pub fn calculate_cooperativity(n_photons: f64, g0_khz: f64, kappa_mhz: f64, gamma_m_khz: f64) -> f64 {
        let g0 = g0_khz * 1e3;
        let kappa = kappa_mhz * 1e6;
        let gamma_m = gamma_m_khz * 1e3;
        (4.0 * n_photons * g0 * g0) / (kappa * gamma_m)
    }

    /// Evaluate quantum state transduction across laser pump drives.
    pub fn evaluate_transduction(&self, n_opt_photons: f64, n_mw_photons: f64) -> TransductionReport {
        let c_opt = Self::calculate_cooperativity(
            n_opt_photons,
            self.config.g0_opt_khz,
            self.config.kappa_opt_mhz,
            self.config.gamma_mech_khz,
        );

        let c_mw = Self::calculate_cooperativity(
            n_mw_photons,
            self.config.g0_mw_khz,
            self.config.kappa_mw_mhz,
            self.config.gamma_mech_khz,
        );

        // External extraction efficiencies:
        let eta_ext_opt = (self.config.kappa_opt_ext_mhz / self.config.kappa_opt_mhz).clamp(0.0, 1.0);
        let eta_ext_mw = (self.config.kappa_mw_ext_mhz / self.config.kappa_mw_mhz).clamp(0.0, 1.0);
        let eta_ext = eta_ext_opt * eta_ext_mw;

        // Internal optomechanical impedance-matched conversion efficiency:
        let denom = 1.0 + c_opt + c_mw;
        let eta_int = (4.0 * c_opt * c_mw) / (denom * denom);

        // End-to-end efficiency:
        let eta_total = eta_ext * eta_int;

        // Thermal occupancy and added noise:
        let n_th = self.thermal_phonon_occupancy();
        let n_add = (n_th / c_opt.max(1e-6)) + ((1.0 - eta_ext_opt) / eta_ext_opt.max(1e-6));

        // Quantum state transfer fidelity:
        let fidelity = 1.0 / (1.0 + n_add);

        TransductionReport {
            optical_intra_cavity_photons: n_opt_photons,
            microwave_intra_cavity_photons: n_mw_photons,
            optical_cooperativity: c_opt,
            microwave_cooperativity: c_mw,
            internal_conversion_efficiency: eta_int,
            external_coupling_efficiency: eta_ext,
            total_end_to_end_efficiency: eta_total,
            thermal_phonon_occupancy: n_th,
            added_noise_quanta: n_add,
            quantum_state_transfer_fidelity: fidelity,
            is_quantum_regime: eta_total > 0.40 && n_add < 0.50,
        }
    }
}
