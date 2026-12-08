//! # Solid-State Quantum Memory & DLCZ Quantum Storage Engine
//!
//! Models spin-photon quantum memory interfaces and optical storage protocols:
//! - Rare-earth ion crystals ($\text{Pr}^{3+}:\text{Y}_2\text{SiO}_5$) and diamond color centers (SiV/NV)
//! - Duan-Lukin-Cirac-Zoller (DLCZ) atomic ensemble protocol:
//!   * Optical write pulse generation and Stokes Raman scattering
//!   * Collective spin-wave excitation storage: $|1_{\vec{k}}\rangle = \frac{1}{\sqrt{N}} \sum_j e^{i\vec{k}\cdot\vec{r}_j}|s_j\rangle$
//!   * Read pulse retrieval and anti-Stokes phase-matched single-photon emission
//! - Memory storage efficiency decay: $\eta_{\text{mem}}(t) = \eta_0 \exp\left(-(t / T_2^*)^2\right)$
//! - Spin-echo / CPMG dynamical decoupling extension: recovery up to homogeneous coherence $T_2$
//! - Multimode storage capacity: temporal multiplexing capacity $N_{\text{modes}} \approx \Delta f_{\text{inhom}} \cdot \tau_{\text{storage}}$
//! - Memory state retrieval fidelity: $\mathcal{F}_{\text{mem}}(t) = \frac{1 + V_0 \exp(-t / T_2^*)}{2}$

use std::f64::consts::PI;

/// Physical medium and material parameters of the quantum memory.
#[derive(Debug, Clone)]
pub struct QuantumMemoryMaterial {
    pub name: String,
    /// Inhomogeneous optical linewidth $\Delta f_{\text{inhom}}$ in MHz (e.g. 5000.0 MHz).
    pub inhom_linewidth_mhz: f64,
    /// Homogeneous optical dephasing time $T_2^{\text{opt}}$ in microseconds.
    pub t2_optical_us: f64,
    /// Inhomogeneous spin dephasing time $T_2^*$ in microseconds (e.g. 20.0 µs without echo).
    pub t2_star_spin_us: f64,
    /// Echo-extended spin coherence time $T_2$ in milliseconds (e.g. 500.0 ms with CPMG).
    pub t2_extended_spin_ms: f64,
    /// Longitudinal spin relaxation time $T_1$ in seconds (e.g. 100.0 s).
    pub t1_relaxation_s: f64,
    /// Peak retrieval efficiency at zero storage time $\eta_0 \in [0, 1]$ (e.g. 0.85).
    pub base_retrieval_efficiency: f64,
    /// Operating cryogenic temperature in Kelvin (e.g. 3.2 K).
    pub temperature_k: f64,
}

impl QuantumMemoryMaterial {
    /// Canonical rare-earth ion doped crystal: Pr3+:Y2SiO5 (Praseodymium in YSO).
    pub fn praseodymium_yso() -> Self {
        Self {
            name: "Pr3+:Y2SiO5 (Rare-Earth Crystal)".into(),
            inhom_linewidth_mhz: 5000.0,
            t2_optical_us: 152.0,
            t2_star_spin_us: 25.0,
            t2_extended_spin_ms: 500.0,
            t1_relaxation_s: 100.0,
            base_retrieval_efficiency: 0.82,
            temperature_k: 3.2,
        }
    }

    /// Solid-state diamond Silicon-Vacancy (SiV-) in nanophotonic cavity.
    pub fn diamond_siv_cavity() -> Self {
        Self {
            name: "Diamond SiV- Cavity QED Memory".into(),
            inhom_linewidth_mhz: 1000.0,
            t2_optical_us: 1.0,
            t2_star_spin_us: 15.0,
            t2_extended_spin_ms: 10.0,
            t1_relaxation_s: 2.5,
            base_retrieval_efficiency: 0.88,
            temperature_k: 0.10, // 100 mK dilution fridge
        }
    }
}

/// Simulation result of a DLCZ write-store-read memory cycle.
#[derive(Debug, Clone)]
pub struct MemoryCycleReport {
    pub storage_time_us: f64,
    pub dynamical_decoupling_active: bool,
    pub retrieval_efficiency: f64,
    pub storage_fidelity: f64,
    pub signal_to_noise_ratio: f64,
    pub multimode_temporal_capacity: usize,
    pub collective_purcell_enhancement: f64,
}

/// Quantum memory manager implementing the DLCZ write/read sequence.
#[derive(Debug, Clone)]
pub struct QuantumMemoryEngine {
    pub material: QuantumMemoryMaterial,
    pub optical_cavity_finesse: f64,
}

impl QuantumMemoryEngine {
    pub fn new(material: QuantumMemoryMaterial, optical_cavity_finesse: f64) -> Self {
        Self {
            material,
            optical_cavity_finesse,
        }
    }

    /// Calculate collective Purcell enhancement factor for retrieval into target optical mode:
    /// $$C = \frac{2 \mathcal{F}_{\text{cav}}}{\pi} \cdot \frac{N_{\text{atoms}} \sigma_0}{A_{\text{mode}}}$$
    pub fn collective_cooperativity(&self) -> f64 {
        let f = self.optical_cavity_finesse;
        (2.0 * f / PI) * 0.05
    }

    /// Calculate memory retrieval efficiency $\eta_{\text{mem}}(t)$ after storage duration $t$ in microseconds.
    pub fn evaluate_retrieval_efficiency(&self, storage_time_us: f64, use_dynamical_decoupling: bool) -> f64 {
        let eta_0 = self.material.base_retrieval_efficiency;
        let c = self.collective_cooperativity();
        let cavity_boost = (c / (1.0 + c)).min(1.0);
        let peak_eta = (eta_0 * cavity_boost).min(0.98);

        if use_dynamical_decoupling {
            // Echo pulses cancel static inhomogeneous dephasing; decay governed by T2_spin
            let t2_spin_us = self.material.t2_extended_spin_ms * 1000.0;
            let decay = (-storage_time_us / t2_spin_us).exp();
            peak_eta * decay
        } else {
            // Free induction decay governed by inhomogeneous T2* (Gaussian dephasing)
            let t2_star = self.material.t2_star_spin_us;
            let decay = (-(storage_time_us / t2_star).powi(2)).exp();
            peak_eta * decay
        }
    }

    /// Calculate quantum state storage fidelity $\mathcal{F}(t)$ for a stored single-photon qubit:
    /// $$\mathcal{F}(t) = \frac{1 + V_0 \cdot \text{decay}(t)}{2}$$
    pub fn evaluate_storage_fidelity(&self, storage_time_us: f64, use_dynamical_decoupling: bool) -> f64 {
        let initial_visibility = 0.992;
        let decay = if use_dynamical_decoupling {
            let t2_us = self.material.t2_extended_spin_ms * 1000.0;
            (-storage_time_us / t2_us).exp()
        } else {
            let t2_star = self.material.t2_star_spin_us;
            (-(storage_time_us / t2_star)).exp()
        };

        let visibility_t = initial_visibility * decay;
        ((1.0 + visibility_t) / 2.0).clamp(0.50, 1.0)
    }

    /// Calculate temporal multimode multiplexing capacity $N_{\text{modes}}$:
    /// $$N_{\text{modes}} \approx \frac{\Delta f_{\text{inhom}} \cdot \tau_{\text{storage}}}{2\pi}$$
    pub fn multimode_capacity(&self, storage_time_us: f64) -> usize {
        let delta_f_hz = self.material.inhom_linewidth_mhz * 1e6;
        let tau_s = storage_time_us * 1e-6;
        let modes = (delta_f_hz * tau_s / (2.0 * PI)).floor() as usize;
        modes.clamp(1, 1024)
    }

    /// Run full DLCZ write-store-read memory cycle.
    pub fn execute_memory_cycle(&self, storage_time_us: f64, use_dynamical_decoupling: bool) -> MemoryCycleReport {
        let eff = self.evaluate_retrieval_efficiency(storage_time_us, use_dynamical_decoupling);
        let fid = self.evaluate_storage_fidelity(storage_time_us, use_dynamical_decoupling);
        let snr = if 1.0 - fid > 1e-9 {
            fid / (1.0 - fid)
        } else {
            1e6
        };
        let cap = self.multimode_capacity(storage_time_us);
        let coop = self.collective_cooperativity();

        MemoryCycleReport {
            storage_time_us,
            dynamical_decoupling_active: use_dynamical_decoupling,
            retrieval_efficiency: eff,
            storage_fidelity: fid,
            signal_to_noise_ratio: snr,
            multimode_temporal_capacity: cap,
            collective_purcell_enhancement: coop,
        }
    }
}
