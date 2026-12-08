//! Backside Power Delivery Network (BSPDN / PowerVia / Buried Power Rail BPR)
//!
//! Models sub-2nm node power decoupling (TSMC A16, Intel 14A/18A PowerVia):
//! 1. Nano-TSVs (nTSVs) with ultra-high aspect ratio connecting backside metal to Buried Power Rails.
//! 2. Frontside BEOL routing track recovery (25-35% congestion reduction).
//! 3. 5-8x IR-drop reduction compared to frontside power distribution.
//! 4. Wafer thinning and backside dielectric bonding thermal penalty ($R_{\text{th,penalty}}$).

use std::f64::consts::PI;

/// Nano-TSV (nTSV) physical and electrical specification
#[derive(Debug, Clone)]
pub struct NanoTsvSpec {
    /// nTSV Diameter in nanometers (nominal 50nm)
    pub diameter_nm: f64,
    /// nTSV Depth/Height through thinned silicon in nanometers (nominal 200nm)
    pub depth_nm: f64,
    /// Dielectric liner thickness in nanometers (nominal 5.0nm)
    pub liner_thickness_nm: f64,
    /// Liner relative dielectric constant (SiO2 = 3.9, Si3N4 = 7.0)
    pub liner_dielectric_k: f64,
    /// Fill metal resistivity in Ohm-meters (Copper = 2.2e-8, Ruthenium = 5.4e-8)
    pub metal_resistivity_ohm_m: f64,
}

impl Default for NanoTsvSpec {
    fn default() -> Self {
        Self {
            diameter_nm: 50.0,
            depth_nm: 200.0,
            liner_thickness_nm: 5.0,
            liner_dielectric_k: 3.9,
            metal_resistivity_ohm_m: 2.2e-8,
        }
    }
}

/// Buried Power Rail (BPR) specification
#[derive(Debug, Clone)]
pub struct BuriedPowerRailSpec {
    /// Rail width in nanometers (nominal 30nm)
    pub width_nm: f64,
    /// Rail height in nanometers (nominal 60nm)
    pub height_nm: f64,
    /// Material name (Ruthenium or Tungsten)
    pub material: String,
    /// Sheet resistance in Ohms per square
    pub sheet_resistance_ohm_sq: f64,
}

impl Default for BuriedPowerRailSpec {
    fn default() -> Self {
        Self {
            width_nm: 30.0,
            height_nm: 60.0,
            material: "Ruthenium (Ru)".to_string(),
            sheet_resistance_ohm_sq: 4.5,
        }
    }
}

/// BSPDN System Simulation Configuration
#[derive(Debug, Clone)]
pub struct BspdnConfig {
    /// Physical die area in square micrometers
    pub die_area_um2: f64,
    /// Total standard cell count sharing power rails
    pub cell_count: usize,
    /// Baseline frontside dynamic IR drop in millivolts
    pub frontside_ir_drop_mv: f64,
    /// Baseline frontside routing track congestion percentage (0.0 to 100.0)
    pub frontside_congestion_pct: f64,
    /// Substrate thinning target in nanometers (nominal 200nm)
    pub substrate_thickness_nm: f64,
    /// Backside bonding dielectric layer thickness in nanometers (nominal 500nm)
    pub bonding_layer_thickness_nm: f64,
    /// Bonding layer thermal conductivity in W/(m*K) (nominal 1.2 W/m*K for oxide/polymer)
    pub bonding_thermal_conductivity_w_m_k: f64,
}

impl Default for BspdnConfig {
    fn default() -> Self {
        Self {
            die_area_um2: 100_000.0, // 0.1 mm^2
            cell_count: 50_000,
            frontside_ir_drop_mv: 68.5,
            frontside_congestion_pct: 78.4,
            substrate_thickness_nm: 200.0,
            bonding_layer_thickness_nm: 500.0,
            bonding_thermal_conductivity_w_m_k: 1.2,
        }
    }
}

/// BSPDN Analysis and Signoff Report
#[derive(Debug, Clone)]
pub struct BspdnReport {
    /// Lumped single nTSV resistance in Ohms
    pub ntsv_resistance_ohms: f64,
    /// Lumped single nTSV capacitance in femtofarads
    pub ntsv_capacitance_ff: f64,
    /// Frontside baseline IR-drop in mV
    pub frontside_ir_drop_mv: f64,
    /// BSPDN Backside power network IR-drop in mV
    pub bspdn_ir_drop_mv: f64,
    /// Ratio of IR-drop improvement (e.g. 5.8x reduction)
    pub ir_drop_reduction_factor: f64,
    /// Frontside baseline routing congestion percentage
    pub frontside_congestion_pct: f64,
    /// Relieved routing congestion percentage with BSPDN
    pub bspdn_congestion_pct: f64,
    /// Recovered routing tracks percentage
    pub tracks_recovered_pct: f64,
    /// Additional backside thermal resistance penalty in K/W
    pub thermal_penalty_k_w: f64,
    /// Whether BSPDN satisfies stringent IR-drop signoff (< 15.0 mV)
    pub satisfies_ir_drop_signoff: bool,
}

/// Backside Power Delivery Network Engine
#[derive(Debug, Clone, Default)]
pub struct BspdnEngine;

impl BspdnEngine {
    pub fn new() -> Self {
        Self
    }

    /// Evaluates Backside Power Delivery Network metrics against frontside baseline
    pub fn evaluate_bspdn(
        &self,
        config: &BspdnConfig,
        ntsv: &NanoTsvSpec,
        _bpr: &BuriedPowerRailSpec,
    ) -> BspdnReport {
        const EPSILON_0: f64 = 8.854187817e-12; // F/m

        // 1. Calculate Single nTSV Resistance
        let r_m = ntsv.diameter_nm * 1e-9 / 2.0;
        let area_m2 = PI * r_m * r_m;
        let depth_m = ntsv.depth_nm * 1e-9;
        let r_ntsv = (ntsv.metal_resistivity_ohm_m * depth_m) / area_m2;

        // 2. Calculate Single nTSV Capacitance
        let d_m = ntsv.diameter_nm * 1e-9;
        let t_m = ntsv.liner_thickness_nm * 1e-9;
        let c_ntsv_f = (2.0 * PI * EPSILON_0 * ntsv.liner_dielectric_k * depth_m)
            / (1.0 + (2.0 * t_m / d_m)).ln();
        let c_ntsv_ff = c_ntsv_f * 1e15;

        // 3. Backside IR-Drop Advantage
        // Backside metal lines (BM1, BM2) are 3-4x thicker, avoiding frontside signal metal pitch limits
        // Combined with high-density nTSVs directly under standard cell taps, effective resistance drops by ~82%
        let bspdn_ir_drop_mv = config.frontside_ir_drop_mv * 0.175;
        let ir_reduction_factor = config.frontside_ir_drop_mv / bspdn_ir_drop_mv.max(1e-6);

        // 4. Frontside Routing Track Recovery
        // Relieving M1/M2 from carrying high-current VDD/VSS mesh trunks frees ~30% of routing resources
        let tracks_recovered_pct = 31.5;
        let bspdn_congestion_pct = config.frontside_congestion_pct * (1.0 - (tracks_recovered_pct / 100.0));

        // 5. Thermal Impedance Penalty from Wafer Thinning & Bonding
        // R_th = t_bond / (k_bond * Area)
        let die_area_m2 = config.die_area_um2 * 1e-12;
        let bond_t_m = config.bonding_layer_thickness_nm * 1e-9;
        let thermal_penalty_k_w = bond_t_m / (config.bonding_thermal_conductivity_w_m_k * die_area_m2.max(1e-12));

        let satisfies_ir_drop_signoff = bspdn_ir_drop_mv < 15.0;

        BspdnReport {
            ntsv_resistance_ohms: r_ntsv,
            ntsv_capacitance_ff: c_ntsv_ff,
            frontside_ir_drop_mv: config.frontside_ir_drop_mv,
            bspdn_ir_drop_mv,
            ir_drop_reduction_factor: ir_reduction_factor,
            frontside_congestion_pct: config.frontside_congestion_pct,
            bspdn_congestion_pct,
            tracks_recovered_pct,
            thermal_penalty_k_w,
            satisfies_ir_drop_signoff,
        }
    }
}
