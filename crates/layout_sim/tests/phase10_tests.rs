//! Phase 10 Integration Tests: Ferroelectric FeFET / NC-FET, MTJ STT/SOT MRAM,
//! EUV Pellicle Thermo-Mechanical Multiphysics, and Superconducting Interconnects

use layout_sim::{
    FefetMaterial, FefetSpec, FefetEngine,
    MramSpec, MramEngine,
    PellicleMaterial, EuvPellicleConfig, EuvPellicleEngine,
    SuperconductorMaterial, SuperconductingCpwConfig, SuperconductingEngine,
};

#[test]
fn test_fefet_negative_capacitance_and_memory_window() {
    let spec = FefetSpec {
        material: FefetMaterial::HZO,
        ferroelectric_thickness_nm: 6.0,
        interfacial_eot_nm: 0.60,
        channel_length_nm: 12.0,
        channel_width_nm: 50.0,
        supply_voltage_vdd: 0.75,
    };

    let engine = FefetEngine::new();
    let report = engine.evaluate_fefet(&spec);

    // 1. Remnant Polarization & Coercive Field
    assert_eq!(report.remnant_polarization_uc_cm2, 18.5);
    assert_eq!(report.coercive_field_mv_cm, 1.25);

    // 2. Non-Volatile Memory Window: MW = 2 * E_c * t_FE = 2 * 1.25e8 * 6e-9 = 1.50 V
    assert!((report.memory_window_v - 1.50).abs() < 1e-3,
        "Memory window should be 1.50 V, got {:.3} V", report.memory_window_v);

    // 3. Internal Voltage Amplification Factor: A_v > 1.0 (Negative Capacitance effect)
    assert!(report.voltage_amplification_factor > 1.2,
        "Voltage amplification should exceed 1.2x, got {:.2}x", report.voltage_amplification_factor);
    assert!(report.is_nc_amplified);

    // 4. Steep Sub-Thermionic Subthreshold Swing: S < 60.0 mV/dec (Boltzmann tyranny break)
    assert!(report.subthreshold_swing_mv_per_dec < 55.0,
        "Subthreshold swing should be sub-thermionic (< 55 mV/dec), got {:.1} mV/dec",
        report.subthreshold_swing_mv_per_dec);
    assert!(report.is_sub_thermionic);
    assert!(report.is_fefet_signoff_clean, "FeFET / NC-FET must achieve clean signoff");
}

#[test]
fn test_mram_stt_sot_switching_currents_and_tmr() {
    let spec = MramSpec {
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
    };

    let engine = MramEngine::new();
    let report = engine.evaluate_mram(&spec);

    // 1. Resistance States & TMR Ratio
    assert!(report.resistance_parallel_ohms > 4500.0 && report.resistance_parallel_ohms < 6000.0,
        "R_P should be ~5.34 kOhm, got {:.1} Ohm", report.resistance_parallel_ohms);
    let expected_rap = report.resistance_parallel_ohms * 2.80;
    assert!((report.resistance_antiparallel_ohms - expected_rap).abs() < 1.0,
        "R_AP must equal R_P * (1 + TMR)");

    // 2. Read Current Margin: Delta_I > 15 uA
    assert!(report.read_current_margin_ua > 15.0,
        "Read margin should exceed 15 uA, got {:.2} uA", report.read_current_margin_ua);

    // 3. STT vs SOT Critical Switching Currents
    assert!(report.stt_switching_current_ua > 40.0,
        "STT critical current should be ~50 uA, got {:.2} uA", report.stt_switching_current_ua);
    assert!(report.sot_switching_current_ua < report.stt_switching_current_ua,
        "SOT write assist must reduce switching current below STT alone");
    assert!(report.sot_switching_current_ua < 35.0,
        "SOT switching current should be ~26 uA, got {:.2} uA", report.sot_switching_current_ua);

    // 4. Ultrafast SOT Switching Time (< 500 ps)
    assert!(report.sot_switching_speed_ps <= 400.0,
        "SOT switching speed should be <= 400 ps, got {:.1} ps", report.sot_switching_speed_ps);
    assert!(report.is_mram_signoff_clean, "MTJ MRAM must achieve clean signoff");
}

#[test]
fn test_euv_pellicle_thermal_radiation_and_mechanical_sag() {
    let config = EuvPellicleConfig {
        material: PellicleMaterial::CarbonNanotube,
        membrane_thickness_nm: 25.0,
        membrane_width_mm: 110.0,
        membrane_length_mm: 140.0,
        euv_source_power_w: 600.0,
        euv_transmission_pct: 90.0, // 10% absorbed = 60W
        ambient_temp_c: 22.0,
        max_allowed_sag_um: 400.0,
    };

    let engine = EuvPellicleEngine::new();
    let report = engine.evaluate_pellicle(&config);

    // 1. Absorbed Power: 600W * 10% = 60W
    assert_eq!(report.absorbed_power_w, 60.0);

    // 2. Stefan-Boltzmann Vacuum Thermal Equilibrium Temperature
    assert!(report.equilibrium_temp_c > 180.0 && report.equilibrium_temp_c < 300.0,
        "Radiative equilibrium temperature should be ~220-250 °C, got {:.1} °C",
        report.equilibrium_temp_c);

    // 3. Non-Linear Out-of-Plane Central Sag (< 400 um Standoff Limit)
    assert!(report.central_sag_um > 80.0 && report.central_sag_um < 300.0,
        "Membrane sag should be ~120-200 um, got {:.1} um", report.central_sag_um);
    assert!(report.is_sag_compliant, "Pellicle central sag must not breach reticle standoff clearance");

    // 4. Thermo-Mechanical Stress & Fracture Margin
    assert!(report.von_mises_stress_mpa < 200.0,
        "Thermal stress should remain < 200 MPa, got {:.1} MPa", report.von_mises_stress_mpa);
    assert!(report.fracture_safety_factor > 5.0,
        "Fracture safety factor should exceed 5x, got {:.1}x", report.fracture_safety_factor);
    assert!(report.is_thermal_stress_safe);
    assert!(report.is_pellicle_signoff_clean, "EUV pellicle membrane must achieve signoff");
}

#[test]
fn test_superconducting_cpw_kinetic_inductance_and_q_factor() {
    let config = SuperconductingCpwConfig {
        material: SuperconductorMaterial::Niobium,
        operating_temp_k: 0.020, // 20 mK
        center_trace_width_um: 10.0,
        gap_width_um: 6.0,
        film_thickness_nm: 100.0,
        substrate_dielectric_er: 11.7,
        carrier_frequency_ghz: 6.5,
        signal_current_ua: 5.0,
    };

    let engine = SuperconductingEngine::new();
    let report = engine.evaluate_cpw(&config);

    // 1. London Penetration Depth at T << T_c
    assert!((report.london_penetration_depth_nm - 39.0).abs() < 0.1,
        "London depth should be ~39.0 nm at 20 mK, got {:.2} nm", report.london_penetration_depth_nm);

    // 2. Kinetic Inductance Fraction: L_k / L_tot > 5%
    assert!(report.kinetic_inductance_fraction_pct > 5.0 && report.kinetic_inductance_fraction_pct < 20.0,
        "Kinetic inductance fraction should be ~8%, got {:.2}%", report.kinetic_inductance_fraction_pct);

    // 3. Characteristic Impedance: 50.0 Ohm +/- 5.0 Ohm
    assert!(report.characteristic_impedance_ohms >= 45.0 && report.characteristic_impedance_ohms <= 55.0,
        "CPW characteristic impedance should be ~50 Ohm, got {:.2} Ohm", report.characteristic_impedance_ohms);

    // 4. Exact Zero DC Resistance
    assert_eq!(report.dc_resistance_ohms, 0.0);

    // 5. Internal Microwave Quality Factor Q_i > 100,000
    assert!(report.internal_quality_factor_qi > 100_000.0,
        "Quality factor should exceed 100,000, got {:.0}", report.internal_quality_factor_qi);

    // 6. Superconducting Quench Safety Margin: I_c >> I_signal
    assert!(report.critical_current_ma > 100.0,
        "Critical current should exceed 100 mA, got {:.1} mA", report.critical_current_ma);
    assert!(report.quench_safety_margin_ratio > 10_000.0,
        "Quench safety margin should exceed 10,000x, got {:.0}x", report.quench_safety_margin_ratio);
    assert!(report.is_quench_safe);
    assert!(report.is_superconducting_clean, "Superconducting CPW must achieve clean signoff");
}
