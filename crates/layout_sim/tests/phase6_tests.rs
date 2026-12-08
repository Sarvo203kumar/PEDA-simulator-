use layout_sim::{
    NanosheetGeometry, GaafetDevice, GaafetEngine,
    UciePackageType, MicroBumpSpec, UcieChannelSpec, UcieEngine,
    AgingConfig, AgingEngine,
    EmTrack, EmCouplingEngine,
};

#[test]
fn test_gaafet_nanosheet_quantum_confinement() {
    let geom = NanosheetGeometry {
        sheet_count: 3,
        sheet_width_nm: 30.0,
        sheet_thickness_nm: 5.0,
        sheet_pitch_nm: 12.0,
        gate_length_nm: 12.0,
        eot_nm: 0.80,
        inner_spacer_length_nm: 4.0,
        inner_spacer_dielectric_k: 4.4,
    };
    let nmos = GaafetDevice::new("N_GAA_3NS", false, geom);

    let engine = GaafetEngine::new();
    let report = engine.evaluate_device(&nmos);

    // 1. Effective perimeter: 3 * (2 * 30 + 2 * 5) = 210 nm
    assert_eq!(report.effective_width_nm, 210.0);

    // 2. Quantum confinement in 5nm silicon nanosheet
    assert!(report.quantum_confinement_d_eg_ev > 0.05); // Subband energy increase
    assert!(report.quantum_vth_shift_mv > 30.0);       // Threshold voltage upward shift
    assert!(report.total_vth_v > nmos.nominal_vth_v);

    // 3. Inner spacer parasitic capacitance
    assert!(report.inner_spacer_cap_ff > 0.005);

    // 4. Drive current and subthreshold swing
    assert!(report.drive_current_on_ma > 0.10);
    assert!(report.subthreshold_swing_mv_per_dec > 60.0 && report.subthreshold_swing_mv_per_dec < 75.0);
}

#[test]
fn test_ucie_chiplet_d2d_micro_bump_channel() {
    let bump = MicroBumpSpec {
        pitch_um: 25.0,
        diameter_um: 15.0,
        height_um: 20.0,
        resistance_mohm: 16.5,
        capacitance_ff: 14.2,
        inductance_ph: 28.0,
    };

    let spec = UcieChannelSpec {
        lane_count: 64,
        data_rate_gbps: 32.0,
        trace_length_mm: 2.0,
        voltage_swing_mv: 400.0,
        package_type: UciePackageType::AdvancedInterposer,
    };

    let engine = UcieEngine::new();
    let report = engine.evaluate_channel(&spec, &bump);

    // Nyquist for 32 Gbps is 16 GHz
    assert_eq!(report.nyquist_freq_ghz, 16.0);

    // Advanced packaging: Insertion loss should be better than -6.5 dB over 2mm
    assert!(report.insertion_loss_db >= -6.5 && report.insertion_loss_db <= -1.0);
    assert!(report.return_loss_db <= -12.0);

    // Eye diagram opening
    assert!(report.eye_height_mv > 100.0);
    assert!(report.eye_width_ui > 0.50);

    // High reliability link
    assert!(report.raw_ber < 1e-15);
    assert_eq!(report.aggregate_bandwidth_tbps, 0.256); // 64 * 32 Gbps = 2048 Gbps = 0.256 TB/s
    assert!(report.complies_with_ucie);
}

#[test]
fn test_device_reliability_aging_and_thermal_runaway() {
    let config = AgingConfig {
        mission_lifetime_years: 10.0,
        duty_cycle: 0.80,
        operating_temperature_c: 85.0,
        supply_voltage_v: 0.75,
        thermal_resistance_k_w: 0.35,
    };

    let engine = AgingEngine::new(config);
    let report = engine.evaluate_aging();

    // 10-year NBTI and PBTI threshold drifts
    assert!(report.nbti_delta_vth_mv > 5.0 && report.nbti_delta_vth_mv < 50.0);
    assert!(report.pbti_delta_vth_mv > 2.0 && report.pbti_delta_vth_mv < 40.0);
    assert!(report.path_delay_slowdown_pct > 1.0 && report.path_delay_slowdown_pct < 12.0);

    // Electro-thermal runaway safety margin
    assert!(report.thermal_dissipation_rate_w_k > report.power_temperature_coeff_w_k);
    assert!(report.thermal_runaway_safety_margin > 0.0);
    assert!(report.is_thermally_stable);
}

#[test]
fn test_full_wave_em_substrate_coupling_and_guard_ring() {
    let track = EmTrack::new(
        "CLK_TRUNK_16G",
        150.0, // 150 um length
        1.2,   // 1.2 um width
        0.8,   // 0.8 um thickness
        1.8,   // 1.8 um spacing to victim
        16.0,  // 16 GHz clock harmonic
        15.0,  // 15 mA/ps edge rate
    );

    let engine = EmCouplingEngine::new(10.0, 1.5);

    // Without guard ring: raw capacitive and inductive crosstalk
    let unshielded = engine.evaluate_coupling(&track, false);
    assert!(unshielded.skin_depth_um < 0.60); // At 16 GHz, skin depth ~ 0.51 um
    assert!(unshielded.ac_to_dc_resistance_ratio > 1.0);
    assert!(unshielded.mutual_inductance_ph > 10.0);
    assert!(unshielded.raw_inductive_crosstalk_mv > 10.0);

    // With grounded P+ guard ring: active attenuation
    let shielded = engine.evaluate_coupling(&track, true);
    assert!(shielded.guard_ring_attenuation_db <= -20.0); // > 20 dB isolation
    assert!(shielded.isolated_crosstalk_mv < unshielded.raw_inductive_crosstalk_mv);
    assert!(shielded.satisfies_em_isolation);
}
