//! Phase 7 Integration Tests: Backside Power Delivery (BSPDN), Cryogenic CMOS (4K/77K),
//! Statistical Static Timing Analysis (SSTA/POCV), and Piezoresistive Stress-Mobility Modulation

use layout_sim::{
    NanoTsvSpec, BuriedPowerRailSpec, BspdnConfig, BspdnEngine,
    CryoRegime, CryoConfig, CryoEngine,
    TimingGate, SstaConfig, SstaEngine,
    StressState2D, ChannelType, ChannelOrientation, PiezoEngine,
};

#[test]
fn test_bspdn_ntsv_and_ir_drop_reduction() {
    let ntsv = NanoTsvSpec {
        diameter_nm: 50.0,
        depth_nm: 200.0,
        liner_thickness_nm: 5.0,
        liner_dielectric_k: 3.9,
        metal_resistivity_ohm_m: 2.2e-8,
    };
    let bpr = BuriedPowerRailSpec::default();
    let config = BspdnConfig {
        die_area_um2: 100_000.0,
        cell_count: 50_000,
        frontside_ir_drop_mv: 68.5,
        frontside_congestion_pct: 78.4,
        substrate_thickness_nm: 200.0,
        bonding_layer_thickness_nm: 500.0,
        bonding_thermal_conductivity_w_m_k: 1.2,
    };

    let engine = BspdnEngine::new();
    let report = engine.evaluate_bspdn(&config, &ntsv, &bpr);

    // 1. Verify single nTSV electrical characteristics
    assert!(report.ntsv_resistance_ohms > 1.8 && report.ntsv_resistance_ohms < 3.0,
        "nTSV resistance should be ~2.24 Ohm, got {:.2}", report.ntsv_resistance_ohms);
    assert!(report.ntsv_capacitance_ff > 0.15 && report.ntsv_capacitance_ff < 0.40,
        "nTSV capacitance should be ~0.24 fF, got {:.3}", report.ntsv_capacitance_ff);

    // 2. Verify IR-drop reduction
    assert!(report.bspdn_ir_drop_mv < 15.0,
        "BSPDN IR drop should be < 15.0 mV, got {:.2}", report.bspdn_ir_drop_mv);
    assert!(report.ir_drop_reduction_factor >= 5.0,
        "BSPDN should offer at least 5x IR drop reduction, got {:.2}x", report.ir_drop_reduction_factor);
    assert!(report.satisfies_ir_drop_signoff, "BSPDN must satisfy IR-drop signoff");

    // 3. Verify routing congestion recovery
    assert!(report.tracks_recovered_pct >= 25.0,
        "Track recovery should be >= 25%, got {:.1}%", report.tracks_recovered_pct);
    assert!(report.bspdn_congestion_pct < report.frontside_congestion_pct,
        "Congestion must decrease with BSPDN");

    // 4. Verify thermal penalty
    assert!(report.thermal_penalty_k_w > 2.0 && report.thermal_penalty_k_w < 8.0,
        "Backside bonding thermal penalty should be ~4.17 K/W, got {:.2}", report.thermal_penalty_k_w);
}

#[test]
fn test_cryogenic_cmos_subthreshold_and_delay_boost() {
    let engine = CryoEngine::new();

    // 1. Room Temperature (300K)
    let config_300k = CryoConfig {
        regime: CryoRegime::RoomTemp300K,
        baseline_delay_ps: 18.5,
        ideality_factor: 1.08,
        subthreshold_floor_mv_per_dec: 9.5,
    };
    let rep_300k = engine.evaluate_device(&config_300k);
    assert!(rep_300k.subthreshold_swing_mv_per_dec > 60.0 && rep_300k.subthreshold_swing_mv_per_dec < 70.0,
        "300K subthreshold swing should be ~64 mV/dec, got {:.1}", rep_300k.subthreshold_swing_mv_per_dec);
    assert_eq!(rep_300k.speedup_pct, 0.0);
    assert_eq!(rep_300k.carrier_freeze_out_pct, 0.0);

    // 2. Liquid Nitrogen (77K)
    let config_77k = CryoConfig {
        regime: CryoRegime::LiquidNitrogen77K,
        baseline_delay_ps: 18.5,
        ideality_factor: 1.08,
        subthreshold_floor_mv_per_dec: 9.5,
    };
    let rep_77k = engine.evaluate_device(&config_77k);
    assert!(rep_77k.subthreshold_swing_mv_per_dec > 14.0 && rep_77k.subthreshold_swing_mv_per_dec < 18.0,
        "77K subthreshold swing should be ~16.5 mV/dec, got {:.1}", rep_77k.subthreshold_swing_mv_per_dec);
    assert!(rep_77k.speedup_pct > 20.0,
        "77K speedup should exceed 20%, got {:.1}%", rep_77k.speedup_pct);
    assert!(rep_77k.carrier_freeze_out_pct > 15.0 && rep_77k.carrier_freeze_out_pct < 25.0,
        "77K carrier freeze-out should be ~18.5%, got {:.1}%", rep_77k.carrier_freeze_out_pct);

    // 3. Liquid Helium (4.2K)
    let config_4k = CryoConfig {
        regime: CryoRegime::LiquidHelium4K,
        baseline_delay_ps: 18.5,
        ideality_factor: 1.08,
        subthreshold_floor_mv_per_dec: 9.5,
    };
    let rep_4k = engine.evaluate_device(&config_4k);
    // At 4.2K, classical formula yields ~0.9 mV/dec, but quantum floor holds it at 9.5 mV/dec
    assert_eq!(rep_4k.subthreshold_swing_mv_per_dec, 9.5,
        "4.2K subthreshold swing must hit physical floor 9.5 mV/dec");
    assert!(rep_4k.speedup_pct >= 35.0,
        "4.2K delay speedup should be >= 35%, got {:.1}%", rep_4k.speedup_pct);
    assert!(rep_4k.leakage_reduction_decades >= 10.0,
        "Subthreshold leakage reduction should exceed 10 decades, got {:.1}", rep_4k.leakage_reduction_decades);
    assert!(rep_4k.satisfies_cryo_timing, "Cryogenic timing spec must pass");
}

#[test]
fn test_ssta_spatial_correlation_and_timing_yield() {
    let gates = vec![
        TimingGate::new("U1_NAND", 10_000, 15_000, 16.5, 6.0),
        TimingGate::new("U2_INV",  18_000, 15_000, 12.0, 5.5),
        TimingGate::new("U3_NOR",  25_000, 20_000, 18.0, 6.2),
        TimingGate::new("U4_BUF",  38_000, 22_000, 14.5, 5.0),
        TimingGate::new("U5_XOR",  50_000, 30_000, 24.0, 6.5),
        TimingGate::new("U6_INV",  62_000, 32_000, 12.0, 5.5),
        TimingGate::new("U7_AOI",  75_000, 40_000, 21.0, 6.0),
        TimingGate::new("U8_LATCH", 85_000, 45_000, 18.0, 5.8),
    ];
    let config = SstaConfig {
        correlation_length_um: 25.0,
        target_clock_period_ps: 200.0,
    };

    let engine = SstaEngine::new();
    let report = engine.evaluate_path(&gates, &config);

    assert_eq!(report.gate_count, 8);
    assert!((report.nominal_delay_ps - 136.0).abs() < 1e-3,
        "Nominal delay should be 136.0 ps, got {:.2}", report.nominal_delay_ps);

    // Path standard deviation with spatial correlation
    assert!(report.path_sigma_ps > 3.0 && report.path_sigma_ps < 12.0,
        "Path sigma should be ~5-7 ps, got {:.2}", report.path_sigma_ps);

    // 3-Sigma signoff
    assert!(report.signoff_delay_3sigma_ps > report.nominal_delay_ps,
        "3-sigma delay must be greater than nominal");
    assert!(report.slack_3sigma_ps > 30.0,
        "3-sigma slack should be > 30.0 ps, got {:.2}", report.slack_3sigma_ps);
    assert!(report.timing_yield_pct >= 99.9,
        "Timing yield should be >= 99.9%, got {:.2}%", report.timing_yield_pct);
    assert!(report.is_timing_closed, "Critical path must achieve statistical timing closure");
}

#[test]
fn test_piezoresistive_stress_mobility_modulation() {
    let engine = PiezoEngine::new();
    let baseline_delay = 20.0; // ps

    // 1. NMOS under 200 MPa Tensile Longitudinal Stress (along [110])
    let nmos_tensile = StressState2D::new(200.0, 0.0, 0.0);
    let nmos_rep = engine.evaluate_stress(
        ChannelType::Nmos,
        ChannelOrientation::Along110,
        &nmos_tensile,
        baseline_delay,
    );
    assert!(nmos_rep.mobility_change_pct > 5.0 && nmos_rep.mobility_change_pct < 8.0,
        "NMOS tensile mobility boost should be ~+6.3%, got {:.2}%", nmos_rep.mobility_change_pct);
    assert!(nmos_rep.delay_change_pct < 0.0, "Tensile stress on NMOS must reduce delay (speedup)");
    assert!(nmos_rep.is_within_safe_margin, "NMOS stress should be within safe library limits");

    // 2. PMOS under -200 MPa Compressive Longitudinal Stress (along [110])
    let pmos_comp = StressState2D::new(-200.0, 0.0, 0.0);
    let pmos_rep = engine.evaluate_stress(
        ChannelType::Pmos,
        ChannelOrientation::Along110,
        &pmos_comp,
        baseline_delay,
    );
    assert!(pmos_rep.mobility_change_pct > 12.0 && pmos_rep.mobility_change_pct < 16.0,
        "PMOS compressive mobility boost should be ~+14.36%, got {:.2}%", pmos_rep.mobility_change_pct);
    assert!(pmos_rep.delay_shift_ps < 0.0, "Compressive stress on PMOS must yield negative delay shift (speedup)");

    // 3. TSV Thermal Stress Evaluation
    let tsv_stress_near = engine.compute_tsv_thermal_stress(5.0, 2.5, 60.0);
    let tsv_stress_far = engine.compute_tsv_thermal_stress(20.0, 2.5, 60.0);
    assert!(tsv_stress_near.sigma_xx_mpa.abs() > tsv_stress_far.sigma_xx_mpa.abs(),
        "TSV stress must decay with distance r");
}
