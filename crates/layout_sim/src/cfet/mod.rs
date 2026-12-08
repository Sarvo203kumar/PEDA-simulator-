//! Complementary FET (CFET) Monolithic 3D Transistor Stacking Engine
//!
//! Models sub-1.5nm node monolithic vertical device stacking (A14/A10/10A nodes):
//! 1. Monolithic 3D vertical stacking of n-channel nanosheets over p-channel nanosheets.
//! 2. Standard cell footprint scaling from 5.5T GAA down to ultra-dense 3T/3.5T CFET (40-50% area reduction).
//! 3. Middle Dielectric Isolation (MDI) parasitic coupling capacitance.
//! 4. Vertical thermal trapping and inter-tier temperature accumulation ($\Delta T_{\text{top}} > \Delta T_{\text{bottom}}$).

/// Monolithic vertical stacking sequence
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CfetStackOrder {
    /// n-channel on top, p-channel on bottom
    NOnP,
    /// p-channel on top, n-channel on bottom
    POnN,
}

/// CFET Monolithic 3D Geometric Specification
#[derive(Debug, Clone)]
pub struct CfetGeometry {
    /// Number of stacked nanosheets per channel tier (nominal 2 or 3)
    pub sheet_count_per_tier: usize,
    /// Nanosheet horizontal width in nanometers (nominal 25.0 nm)
    pub sheet_width_nm: f64,
    /// Nanosheet vertical thickness in nanometers (nominal 5.0 nm)
    pub sheet_thickness_nm: f64,
    /// Gate physical length in nanometers (nominal 12.0 nm)
    pub gate_length_nm: f64,
    /// Middle Dielectric Isolation (MDI) vertical thickness in nanometers (nominal 20.0 nm)
    pub mdi_thickness_nm: f64,
    /// MDI relative dielectric constant (SiN/low-k composite ~ 5.5)
    pub mdi_dielectric_k: f64,
    /// MDI thermal conductivity in W/(m*K) (nominal 1.4 W/m*K)
    pub mdi_thermal_conductivity_w_m_k: f64,
    /// Standard cell track height in tracks (nominal 3.0T CFET vs 5.5T baseline GAAFET)
    pub cell_track_height: f64,
    /// Baseline GAAFET track height for comparison (nominal 5.5T)
    pub baseline_track_height: f64,
}

impl Default for CfetGeometry {
    fn default() -> Self {
        Self {
            sheet_count_per_tier: 2,
            sheet_width_nm: 25.0,
            sheet_thickness_nm: 5.0,
            gate_length_nm: 12.0,
            mdi_thickness_nm: 20.0,
            mdi_dielectric_k: 5.5,
            mdi_thermal_conductivity_w_m_k: 1.4,
            cell_track_height: 3.0,
            baseline_track_height: 5.5,
        }
    }
}

/// CFET Device Instance for Multi-Physics Evaluation
#[derive(Debug, Clone)]
pub struct CfetDevice {
    pub name: String,
    pub geometry: CfetGeometry,
    pub stack_order: CfetStackOrder,
    /// Dynamic switching power dissipated in top tier nanosheet stack in microwatts
    pub top_tier_power_uw: f64,
    /// Dynamic switching power dissipated in bottom tier nanosheet stack in microwatts
    pub bottom_tier_power_uw: f64,
    /// Substrate baseline temperature at bottom tier in Celsius
    pub bottom_junction_temp_c: f64,
}

impl CfetDevice {
    pub fn new(
        name: impl Into<String>,
        geometry: CfetGeometry,
        stack_order: CfetStackOrder,
        top_tier_power_uw: f64,
        bottom_tier_power_uw: f64,
        bottom_junction_temp_c: f64,
    ) -> Self {
        Self {
            name: name.into(),
            geometry,
            stack_order,
            top_tier_power_uw,
            bottom_tier_power_uw,
            bottom_junction_temp_c,
        }
    }
}

/// CFET Analysis and Signoff Report
#[derive(Debug, Clone)]
pub struct CfetReport {
    /// Effective channel conduction perimeter for N-FET in nanometers
    pub nfet_effective_width_nm: f64,
    /// Effective channel conduction perimeter for P-FET in nanometers
    pub pfet_effective_width_nm: f64,
    /// Standard cell footprint reduction percentage relative to 5.5T GAAFET
    pub footprint_reduction_pct: f64,
    /// Active cell track height
    pub cell_track_height: f64,
    /// Middle Dielectric Isolation (MDI) coupling capacitance in femtofarads
    pub mdi_capacitance_ff: f64,
    /// Inter-tier thermal resistance in K/W
    pub mdi_thermal_resistance_k_w: f64,
    /// Operating junction temperature of bottom tier nanosheet stack in Celsius
    pub bottom_tier_temp_c: f64,
    /// Operating junction temperature of top tier nanosheet stack in Celsius (with thermal trapping)
    pub top_tier_temp_c: f64,
    /// Vertical temperature gradient between tiers in Celsius
    pub vertical_thermal_gradient_c: f64,
    /// Signoff status: true if vertical gradient is within acceptable limit (< 15.0 °C)
    pub is_thermal_compliant: bool,
}

/// CFET Evaluation Engine
#[derive(Debug, Clone, Default)]
pub struct CfetEngine;

impl CfetEngine {
    pub fn new() -> Self {
        Self
    }

    /// Evaluates monolithic 3D CFET device geometry, MDI parasitics, footprint, and thermal trapping
    pub fn evaluate_device(&self, dev: &CfetDevice) -> CfetReport {
        const EPSILON_0: f64 = 8.854187817e-12; // F/m

        let geom = &dev.geometry;

        // 1. Effective Channel Perimeter: W_eff = N_sheets * (2 * W + 2 * T)
        let perim_per_sheet = 2.0 * geom.sheet_width_nm + 2.0 * geom.sheet_thickness_nm;
        let w_eff_tier = geom.sheet_count_per_tier as f64 * perim_per_sheet;

        let (nfet_weff, pfet_weff) = match dev.stack_order {
            CfetStackOrder::NOnP => (w_eff_tier, w_eff_tier),
            CfetStackOrder::POnN => (w_eff_tier, w_eff_tier),
        };

        // 2. Standard Cell Footprint Scaling
        // Area scales with track height ratio: 1.0 - (H_cfet / H_gaafet)
        let footprint_reduction_pct = (1.0 - (geom.cell_track_height / geom.baseline_track_height.max(1.0))) * 100.0;

        // 3. MDI Coupling Capacitance
        // C_mdi = epsilon_0 * k_mdi * Area / T_mdi
        let sheet_area_m2 = (geom.sheet_width_nm * 1e-9) * (geom.gate_length_nm * 1e-9);
        let mdi_t_m = geom.mdi_thickness_nm * 1e-9;
        let c_mdi_f = (EPSILON_0 * geom.mdi_dielectric_k * sheet_area_m2) / mdi_t_m;
        let mdi_capacitance_ff = c_mdi_f * 1e15;

        // 4. Vertical Thermal Trapping Across MDI
        // R_th = T_mdi / (k_th * Area)
        let r_th_mdi = mdi_t_m / (geom.mdi_thermal_conductivity_w_m_k * sheet_area_m2.max(1e-18));

        // Heat from top tier must traverse through MDI dielectric layer to reach substrate
        let top_power_w = dev.top_tier_power_uw * 1e-6;
        let delta_t_vertical = top_power_w * r_th_mdi;
        let bottom_tier_temp_c = dev.bottom_junction_temp_c;
        let top_tier_temp_c = bottom_tier_temp_c + delta_t_vertical;

        let is_thermal_compliant = delta_t_vertical < 15.0;

        CfetReport {
            nfet_effective_width_nm: nfet_weff,
            pfet_effective_width_nm: pfet_weff,
            footprint_reduction_pct,
            cell_track_height: geom.cell_track_height,
            mdi_capacitance_ff,
            mdi_thermal_resistance_k_w: r_th_mdi,
            bottom_tier_temp_c,
            top_tier_temp_c,
            vertical_thermal_gradient_c: delta_t_vertical,
            is_thermal_compliant,
        }
    }
}
