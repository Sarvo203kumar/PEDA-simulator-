//! Phase 8 Integration Tests: Complementary FET (CFET) Monolithic 3D, High-NA EUV Anamorphic Litho & Stochastics,
//! Sub-Micron Hybrid Bonding, and Transient ESD Layout Verification

use layout_sim::{
    CfetStackOrder, CfetGeometry, CfetDevice, CfetEngine,
    HighNaEuvConfig, HighNaEuvEngine,
    HybridBondingSpec, HybridBondingEngine,
    EsdEventModel, EsdClampSpec, EsdLayoutPath, EsdEngine,
};

#[test]
fn test_cfet_monolithic_3d_stacking_and_thermal_trapping() {
    let geom = CfetGeometry {
        sheet_count_per_tier: 2,
        sheet_width_nm: 25.0,
        sheet_thickness_nm: 5.0,
        gate_length_nm: 12.0,
        mdi_thickness_nm: 20.0,
        mdi_dielectric_k: 5.5,
        mdi_thermal_conductivity_w_m_k: 1.4,
        cell_track_height: 3.0,
        baseline_track_height: 5.5,
    };
    let dev = CfetDevice::new(
        "INV_3T_CFET",
        geom,
        CfetStackOrder::NOnP,
        0.18, // 0.18 uW top tier power
        0.18, // 0.18 uW bottom tier power
        45.0, // 45.0 °C bottom substrate junction temperature
    );

    let engine = CfetEngine::new();
    let report = engine.evaluate_device(&dev);

    // 1. Effective Channel Perimeter: 2 sheets * (2*25 + 2*5) = 120 nm
    assert_eq!(report.nfet_effective_width_nm, 120.0);
    assert_eq!(report.pfet_effective_width_nm, 120.0);

    // 2. Footprint Reduction: 1 - 3.0 / 5.5 = ~45.45%
    assert!(report.footprint_reduction_pct > 40.0 && report.footprint_reduction_pct < 50.0,
        "CFET footprint reduction should be ~45.5%, got {:.1}%", report.footprint_reduction_pct);

    // 3. MDI Coupling Capacitance
    assert!(report.mdi_capacitance_ff > 0.0001 && report.mdi_capacitance_ff < 0.01,
        "MDI capacitance should be tiny sub-femtofarad, got {:.4} fF", report.mdi_capacitance_ff);

    // 4. Vertical Thermal Gradient Across MDI
    assert!(report.vertical_thermal_gradient_c > 5.0 && report.vertical_thermal_gradient_c < 12.0,
        "Vertical thermal gradient should be ~8-10 °C, got {:.2} °C", report.vertical_thermal_gradient_c);
    assert!(report.top_tier_temp_c > report.bottom_tier_temp_c,
        "Top tier nanosheet must be hotter than bottom tier due to MDI thermal trapping");
    assert!(report.is_thermal_compliant, "CFET device must satisfy thermal compliance");
}

#[test]
fn test_high_na_euv_anamorphic_optics_and_shot_noise() {
    let config = HighNaEuvConfig {
        numerical_aperture: 0.55,
        wavelength_nm: 13.5,
        magnification_x: 4.0,
        magnification_y: 8.0,
        dose_mj_per_cm2: 35.0,
        target_cd_nm: 8.0,
        flare_pct: 3.2,
    };

    let engine = HighNaEuvEngine::new();
    let report = engine.evaluate_optics(&config);

    // 1. Single Exposure Resolution Limit: 0.30 * 13.5 / 0.55 ~ 7.36 nm
    assert!(report.resolution_limit_nm < 8.0 && report.resolution_limit_nm > 7.0,
        "High-NA EUV resolution limit should be ~7.36 nm, got {:.2} nm", report.resolution_limit_nm);

    // 2. Anamorphic Asymmetry: 8x / 4x = 2.0
    assert_eq!(report.anamorphic_ratio, 2.0);

    // 3. Photon Shot Noise
    assert!(report.photon_density_per_nm2 > 20.0 && report.photon_density_per_nm2 < 30.0,
        "EUV photon density should be ~23.8 photons/nm^2, got {:.1}", report.photon_density_per_nm2);
    assert!(report.photon_shot_noise_pct < 4.0,
        "Relative shot noise should be < 4.0%, got {:.2}%", report.photon_shot_noise_pct);

    // 4. Line-Width Roughness (LWR) & Defect Probability
    assert!(report.lwr_3sigma_nm <= 1.8,
        "LWR 3-sigma should be <= 1.8 nm, got {:.2} nm", report.lwr_3sigma_nm);
    assert!(report.stochastic_defect_probability < 1e-9,
        "Stochastic defect rate should be < 1e-9, got {:.2e}", report.stochastic_defect_probability);
    assert!(report.is_stochastically_clean, "High-NA EUV pattern must be stochastically clean");
}

#[test]
fn test_sub_micron_hybrid_bonding_dishing_and_contact() {
    let spec = HybridBondingSpec {
        pad_pitch_um: 1.0,
        pad_diameter_um: 0.60,
        pad_thickness_nm: 600.0,
        cmp_dishing_depth_nm: 2.8,
        anneal_temp_c: 250.0,
        room_temp_c: 25.0,
        alignment_overlay_error_nm: 65.0,
    };

    let engine = HybridBondingEngine::new();
    let report = engine.evaluate_bonding(&spec);

    // 1. Areal Interconnect Pad Density: 1e6 / (1.0)^2 = 1,000,000 pads/mm^2
    assert_eq!(report.pad_density_per_mm2, 1_000_000.0);

    // 2. Thermal Expansion Gap Closure: 2 * (16e-6 * 225 * 600) ~ 4.32 nm > 2.8 nm
    assert!(report.thermal_expansion_closure_nm > 3.5 && report.thermal_expansion_closure_nm < 5.0,
        "Thermal closure should be ~4.32 nm, got {:.2} nm", report.thermal_expansion_closure_nm);
    assert!(report.is_dishing_gap_closed, "Thermal expansion must close CMP dishing gap");

    // 3. Misalignment Overlap: 65 nm error on 600 nm diameter pad -> > 80% overlap
    assert!(report.overlap_area_fraction_pct > 80.0 && report.overlap_area_fraction_pct < 95.0,
        "Overlap fraction should be ~86%, got {:.1}%", report.overlap_area_fraction_pct);

    // 4. Contact Resistance: < 20.0 mOhm
    assert!(report.contact_resistance_mohm > 5.0 && report.contact_resistance_mohm < 20.0,
        "Contact resistance should be ~10-18 mOhm, got {:.2} mOhm", report.contact_resistance_mohm);
    assert!(report.is_bond_compliant, "Hybrid bonding pad must be compliant");
}

#[test]
fn test_transient_esd_cdm_inductive_overshoot_and_dielectric_margin() {
    let event = EsdEventModel::ChargedDeviceModel {
        peak_current_a: 3.5,
        rise_time_ps: 150.0,
    };
    let clamp = EsdClampSpec::default();
    let path = EsdLayoutPath::default();

    let engine = EsdEngine::new();
    let report = engine.evaluate_transient(&event, &clamp, &path);

    // 1. Current Slew Rate: 3.5 A / 0.15 ns ~ 23.33 A/ns
    assert!((report.current_slew_rate_a_per_ns - 23.33).abs() < 0.1,
        "Slew rate should be ~23.33 A/ns, got {:.2}", report.current_slew_rate_a_per_ns);

    // 2. Inductive Overshoot: 0.03 nH * 23.33 A/ns * (30 / 150) ~ 0.14 V
    assert!(report.inductive_overshoot_v > 0.10 && report.inductive_overshoot_v < 0.25,
        "Inductive overshoot should be ~0.14 V, got {:.3} V", report.inductive_overshoot_v);

    // 3. Peak Transient Voltage: < 2.10 V (Gate oxide breakdown limit)
    assert!(report.peak_transient_voltage_v < report.gate_breakdown_voltage_v,
        "Peak voltage {:.2} V must not exceed breakdown limit {:.2} V",
        report.peak_transient_voltage_v, report.gate_breakdown_voltage_v);

    // 4. Dielectric Safety Margin and Thermal Limit
    assert!(report.dielectric_safety_margin_v >= 0.25,
        "Dielectric safety margin must be >= 0.25 V, got {:.2} V", report.dielectric_safety_margin_v);
    assert_eq!(report.thermal_current_margin_a, 1.5);
    assert!(report.is_esd_safe, "Layout ESD protection network must achieve signoff");
}
