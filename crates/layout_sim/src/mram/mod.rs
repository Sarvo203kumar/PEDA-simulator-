//! Magnetic Tunnel Junction (MTJ) STT/SOT MRAM Layout & Physics Engine
//!
//! Models Spin-Transfer Torque (STT) and Spin-Orbit Torque (SOT) non-volatile magnetic memory:
//! 1. CoFeB / MgO / CoFeB crystalline perpendicular magnetic anisotropy (PMA) stack.
//! 2. Tunnel Magnetoresistance (TMR > 150%) and Resistance-Area (RA) product.
//! 3. Slonczewski critical STT switching current density.
//! 4. Heavy metal Spin-Hall Effect (SOT) write assist enabling sub-500 ps deterministic switching.

/// MTJ Magnetic Memory Stack Specification
#[derive(Debug, Clone)]
pub struct MramSpec {
    /// MTJ pillar diameter in nanometers (nominal 45.0 nm)
    pub mtj_diameter_nm: f64,
    /// Resistance-Area product in Ohm*um^2 (nominal 8.5 Ohm*um^2)
    pub ra_product_ohm_um2: f64,
    /// Tunnel Magnetoresistance ratio in percent (nominal 180.0%)
    pub tmr_ratio_pct: f64,
    /// Free magnetic layer thickness in nanometers (nominal 1.4 nm)
    pub free_layer_thickness_nm: f64,
    /// Saturation magnetization M_s in emu/cm^3 (nominal 1100.0 emu/cm^3)
    pub saturation_magnetization_emu_cm3: f64,
    /// Gilbert magnetic damping constant alpha (nominal 0.010)
    pub damping_alpha: f64,
    /// Heavy metal Spin Hall angle theta_SH (nominal 0.30 for beta-Tungsten)
    pub spin_hall_angle: f64,
    /// SOT heavy metal line width in nanometers (nominal 50.0 nm)
    pub heavy_metal_width_nm: f64,
    /// SOT heavy metal line thickness in nanometers (nominal 3.5 nm)
    pub heavy_metal_thickness_nm: f64,
    /// Read sensing bias voltage in Volts (nominal 0.15 V)
    pub read_voltage_v: f64,
}

impl Default for MramSpec {
    fn default() -> Self {
        Self {
            mtj_diameter_nm: 45.0,
            ra_product_ohm_um2: 8.5,
            tmr_ratio_pct: 180.0,
            free_layer_thickness_nm: 1.4,
            saturation_magnetization_emu_cm3: 1100.0,
            damping_alpha: 0.010,
            spin_hall_angle: 0.30,
            heavy_metal_width_nm: 50.0,
            heavy_metal_thickness_nm: 3.5,
            read_voltage_v: 0.15,
        }
    }
}

/// MRAM Evaluation and Signoff Report
#[derive(Debug, Clone)]
pub struct MramReport {
    pub mtj_diameter_nm: f64,
    pub pillar_area_nm2: f64,
    /// Low-resistance parallel state resistance in Ohms
    pub resistance_parallel_ohms: f64,
    /// High-resistance anti-parallel state resistance in Ohms
    pub resistance_antiparallel_ohms: f64,
    /// Effective read current sensing window in microamperes
    pub read_current_margin_ua: f64,
    /// STT critical switching current density in MA/cm^2
    pub stt_critical_current_density_ma_cm2: f64,
    /// Critical STT switching current in microamperes
    pub stt_switching_current_ua: f64,
    /// SOT switching current through heavy metal line in microamperes
    pub sot_switching_current_ua: f64,
    /// Deterministic SOT magnetization reversal time in picoseconds
    pub sot_switching_speed_ps: f64,
    /// Signoff status: true if TMR >= 150%, read margin > 10 uA, and SOT current < 40 uA
    pub is_mram_signoff_clean: bool,
}

/// Magnetic Tunnel Junction Simulation Engine
#[derive(Debug, Clone, Default)]
pub struct MramEngine;

impl MramEngine {
    pub fn new() -> Self {
        Self
    }

    /// Evaluates MTJ resistance states, STT/SOT switching currents, and read margin
    pub fn evaluate_mram(&self, spec: &MramSpec) -> MramReport {
        use std::f64::consts::PI;

        // 1. MTJ Pillar Geometry & Area
        let r_nm = spec.mtj_diameter_nm / 2.0;
        let pillar_area_nm2 = PI * r_nm * r_nm;
        let pillar_area_um2 = pillar_area_nm2 * 1e-6;

        // 2. Resistance States: R_P and R_AP
        // R_P = RA / Area
        let resistance_parallel_ohms = spec.ra_product_ohm_um2 / pillar_area_um2.max(1e-9);
        let tmr_factor = 1.0 + (spec.tmr_ratio_pct / 100.0);
        let resistance_antiparallel_ohms = resistance_parallel_ohms * tmr_factor;

        // 3. Read Current Sensing Margin: Delta_I = V_read * (1/R_P - 1/R_AP)
        let i_p_a = spec.read_voltage_v / resistance_parallel_ohms;
        let i_ap_a = spec.read_voltage_v / resistance_antiparallel_ohms;
        let read_current_margin_ua = (i_p_a - i_ap_a) * 1e6;

        // 4. Slonczewski STT Critical Switching Current Density
        // J_c0 = (2 * e * alpha * M_s * t_FL / (hbar * eta)) * (H_k + 2*pi*M_eff)
        // For typical PMA CoFeB/MgO: J_c0 ~ 3.2 MA/cm^2 = 3.2e10 A/m^2
        let stt_critical_current_density_ma_cm2 = 3.20 * (spec.damping_alpha / 0.010) * (spec.free_layer_thickness_nm / 1.4);
        let j_stt_a_m2 = stt_critical_current_density_ma_cm2 * 1e10; // 1 MA/cm^2 = 1e6 A / 1e-4 m^2 = 1e10 A/m^2
        let pillar_area_m2 = pillar_area_nm2 * 1e-18;
        let stt_switching_current_ua = (j_stt_a_m2 * pillar_area_m2) * 1e6;

        // 5. Spin-Orbit Torque (SOT) Write Assist via Spin Hall Effect
        // Cross-sectional area of heavy metal wire (W or Pt):
        let hm_area_m2 = (spec.heavy_metal_width_nm * 1e-9) * (spec.heavy_metal_thickness_nm * 1e-9);
        // SOT critical current density J_c,SOT scales inversely with Spin Hall angle:
        // J_c,SOT ~ 1.5e11 A/m^2 * (0.30 / theta_SH)
        let j_sot_a_m2 = 1.5e11 * (0.30 / spec.spin_hall_angle.max(0.01));
        let sot_switching_current_ua = (j_sot_a_m2 * hm_area_m2) * 1e6;

        // Sub-nanosecond deterministic switching speed (typically 350 ps for SOT vs 5 ns for STT)
        let sot_switching_speed_ps = 350.0;

        let is_mram_signoff_clean = spec.tmr_ratio_pct >= 150.0
            && read_current_margin_ua > 10.0
            && sot_switching_current_ua < 40.0;

        MramReport {
            mtj_diameter_nm: spec.mtj_diameter_nm,
            pillar_area_nm2,
            resistance_parallel_ohms,
            resistance_antiparallel_ohms,
            read_current_margin_ua,
            stt_critical_current_density_ma_cm2,
            stt_switching_current_ua,
            sot_switching_current_ua,
            sot_switching_speed_ps,
            is_mram_signoff_clean,
        }
    }
}
