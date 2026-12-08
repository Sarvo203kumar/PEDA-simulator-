//! Sub-Micron Direct Cu-Cu Hybrid Bonding Engine (W2W / D2W)
//!
//! Models sub-micron pitch direct dielectric-dielectric and Cu-Cu fusion bonding (TSMC SoIC / Intel Foveros Direct):
//! 1. Ultra-high pad interconnect density ($> 10^6\text{--}10^7\,\text{pads/mm}^2$ at $0.5\text{--}2.0\,\mu\text{m}$ pitch).
//! 2. Chemical Mechanical Polishing (CMP) copper dishing and thermal anneal expansion gap closure.
//! 3. Sub-100nm lithographic alignment overlay error and circular pad overlap area calculation.
//! 4. Contact interface resistance per bond ($R_{\text{bond}} \approx 8\text{--}18\,\text{m}\Omega$).

use std::f64::consts::PI;

/// Direct Hybrid Bonding Specification
#[derive(Debug, Clone)]
pub struct HybridBondingSpec {
    /// Pad pitch in micrometers (nominal 1.0 um)
    pub pad_pitch_um: f64,
    /// Copper bond pad diameter in micrometers (nominal 0.60 um)
    pub pad_diameter_um: f64,
    /// Copper pad metallization thickness in nanometers (nominal 600 nm)
    pub pad_thickness_nm: f64,
    /// Post-CMP dishing depth below dielectric in nanometers (nominal 2.8 nm)
    pub cmp_dishing_depth_nm: f64,
    /// Post-bonding thermal anneal temperature in Celsius (nominal 250.0 °C)
    pub anneal_temp_c: f64,
    /// Room temperature baseline in Celsius (nominal 25.0 °C)
    pub room_temp_c: f64,
    /// Alignment overlay lateral misalignment error in nanometers (nominal 65.0 nm)
    pub alignment_overlay_error_nm: f64,
}

impl Default for HybridBondingSpec {
    fn default() -> Self {
        Self {
            pad_pitch_um: 1.0,
            pad_diameter_um: 0.60,
            pad_thickness_nm: 600.0,
            cmp_dishing_depth_nm: 2.8,
            anneal_temp_c: 250.0,
            room_temp_c: 25.0,
            alignment_overlay_error_nm: 65.0,
        }
    }
}

/// Hybrid Bonding Evaluation and Signoff Report
#[derive(Debug, Clone)]
pub struct HybridBondingReport {
    /// Interconnect areal pad density in pads per square millimeter
    pub pad_density_per_mm2: f64,
    /// Post-CMP copper dishing recession depth in nanometers
    pub cmp_dishing_depth_nm: f64,
    /// Combined differential thermal expansion height closure in nanometers
    pub thermal_expansion_closure_nm: f64,
    /// True if thermal expansion exceeds CMP dishing, guaranteeing direct metallic contact
    pub is_dishing_gap_closed: bool,
    /// Center-to-center misalignment overlay offset in nanometers
    pub alignment_overlay_error_nm: f64,
    /// Active metallic contact area overlap fraction percentage
    pub overlap_area_fraction_pct: f64,
    /// Lumped contact resistance per Cu-Cu hybrid bond pad in milliOhms
    pub contact_resistance_mohm: f64,
    /// Compliance status: true if gap is closed and contact resistance is < 20.0 mOhm
    pub is_bond_compliant: bool,
}

/// Hybrid Bonding Simulation Engine
#[derive(Debug, Clone, Default)]
pub struct HybridBondingEngine;

impl HybridBondingEngine {
    pub fn new() -> Self {
        Self
    }

    /// Evaluates hybrid bonding interconnect density, dishing closure, overlap, and electrical resistance
    pub fn evaluate_bonding(&self, spec: &HybridBondingSpec) -> HybridBondingReport {
        // 1. Areal Pad Interconnect Density: 1e6 um^2 / pitch^2
        let pad_density_per_mm2 = 1.0e6 / (spec.pad_pitch_um * spec.pad_pitch_um).max(1e-6);

        // 2. Differential Thermal Expansion Gap Closure
        // CTE of Copper = 16.5 ppm/K, Dielectric (SiO2/SiCN) ~ 0.5 ppm/K -> Delta CTE = 16.0 ppm/K
        const DELTA_CTE: f64 = 16.0e-6; // K^-1
        let delta_t = (spec.anneal_temp_c - spec.room_temp_c).max(0.0);
        // Both top and bottom copper pads expand towards each other
        let single_pad_expansion_nm = DELTA_CTE * delta_t * spec.pad_thickness_nm;
        let thermal_expansion_closure_nm = 2.0 * single_pad_expansion_nm;
        let is_dishing_gap_closed = thermal_expansion_closure_nm >= spec.cmp_dishing_depth_nm;

        // 3. Circular Pad Overlap Area Under Misalignment
        // Radius R in micrometers
        let r_um = spec.pad_diameter_um / 2.0;
        let d_um = spec.alignment_overlay_error_nm * 1e-3;

        let nominal_area_um2 = PI * r_um * r_um;
        let overlap_area_um2 = if d_um >= 2.0 * r_um {
            0.0
        } else if d_um <= 1e-6 {
            nominal_area_um2
        } else {
            // Formula for lens intersection of two identical circles with distance d:
            // A = 2 * R^2 * arccos(d / 2R) - d * sqrt(R^2 - (d/2)^2)
            let ratio = (d_um / (2.0 * r_um)).min(1.0);
            let term1 = 2.0 * r_um * r_um * ratio.acos();
            let term2 = d_um * (r_um * r_um - (d_um / 2.0).powi(2)).max(0.0).sqrt();
            term1 - term2
        };

        let overlap_area_fraction_pct = (overlap_area_um2 / nominal_area_um2.max(1e-12)) * 100.0;

        // 4. Contact Interface Resistance
        // Across the direct bonded copper interface, specific contact resistivity rho_c is ~2.5e-15 Ohm*m^2
        const SPECIFIC_CONTACT_RESISTIVITY: f64 = 2.5e-15; // Ohm*m^2
        const RHO_CU: f64 = 1.72e-8; // Ohm*m
        let overlap_area_m2 = overlap_area_um2 * 1e-12;

        let interface_resistance = SPECIFIC_CONTACT_RESISTIVITY / overlap_area_m2.max(1e-18);
        // Interfacial copper diffusion boundary (~50 nm)
        let diff_thickness_m = 50.0 * 1e-9;
        let bulk_resistance = (RHO_CU * diff_thickness_m) / overlap_area_m2.max(1e-18);

        let total_resistance_mohm = (interface_resistance + bulk_resistance) * 1e3;
        let is_bond_compliant = is_dishing_gap_closed && total_resistance_mohm < 20.0;

        HybridBondingReport {
            pad_density_per_mm2,
            cmp_dishing_depth_nm: spec.cmp_dishing_depth_nm,
            thermal_expansion_closure_nm,
            is_dishing_gap_closed,
            alignment_overlay_error_nm: spec.alignment_overlay_error_nm,
            overlap_area_fraction_pct,
            contact_resistance_mohm: total_resistance_mohm,
            is_bond_compliant,
        }
    }
}
