//! Phase 9 Integration Tests: 2D-Material Monolayer FETs (MoS2), Curvilinear Inverse Lithography (ILT),
//! Sub-Surface Microfluidic Liquid Cooling, and Substrate Transient Latch-up Verification

use layout_sim::{
    TmdMaterial, TmdDeviceSpec, TmdEngine,
    CurvilinearIltConfig, CurvilinearIltEngine,
    MicrochannelGeometry, CoolantConditions, MicrofluidicEngine,
    LatchupSpec, LatchupEngine,
    Point, Polygon,
};

#[test]
fn test_tmd_2d_mos2_quantum_tunneling_and_drive_current() {
    let spec = TmdDeviceSpec {
        material: TmdMaterial::MoS2,
        channel_length_nm: 8.0,
        channel_width_nm: 40.0,
        eot_nm: 0.70,
        gate_voltage_v: 0.70,
        threshold_voltage_v: 0.22,
        contact_resistance_ohm_um: 150.0,
        saturation_velocity_m_s: 3.4e4,
    };

    let engine = TmdEngine::new();
    let report = engine.evaluate_device(&spec);

    // 1. Quantum Tunneling Suppression
    assert!(report.wkb_tunneling_suppression_factor > 30.0,
        "Heavy effective mass MoS2 must suppress quantum tunneling, got {:.1}x",
        report.wkb_tunneling_suppression_factor);

    // 2. Subthreshold Swing: Near ideal 65.2 mV/dec
    assert!(report.subthreshold_swing_mv_per_dec > 60.0 && report.subthreshold_swing_mv_per_dec < 70.0,
        "Subthreshold swing should be ~65 mV/dec, got {:.1}", report.subthreshold_swing_mv_per_dec);

    // 3. Contact Resistance: 2 * 150 / 0.04 = 7500 Ohm
    assert_eq!(report.contact_resistance_ohms, 7500.0);

    // 4. Drive Current and Density
    assert!(report.drive_current_on_ma > 0.020,
        "Drive current should be > 0.020 mA for 40nm width, got {:.4} mA", report.drive_current_on_ma);
    assert!(report.current_density_ma_per_um > 0.50,
        "Normalized current density should exceed 0.50 mA/um, got {:.2} mA/um", report.current_density_ma_per_um);
    assert!(report.is_device_compliant, "2D MoS2 transistor must achieve device signoff");
}

#[test]
fn test_curvilinear_ilt_level_set_mask_evolution() {
    // Construct an L-shaped wire polygon with inner and outer corners
    let target_poly = Polygon::new(vec![
        Point::new(100, 100),
        Point::new(500, 100),
        Point::new(500, 300),
        Point::new(300, 300),
        Point::new(300, 700),
        Point::new(100, 700),
    ]);
    let config = CurvilinearIltConfig {
        max_iterations: 40,
        time_step: 0.05,
        curvature_penalty_gamma: 0.15,
        optical_psf_sigma_nm: 25.0,
    };

    let engine = CurvilinearIltEngine::new();
    let (contour, report) = engine.synthesize_curvilinear_mask(&target_poly, &config);

    // 1. Initial Manhattan baseline EPE ~6.85 nm
    assert_eq!(report.baseline_manhattan_epe_nm, 6.85);

    // 2. Converged Curvilinear EPE
    assert!(report.curvilinear_epe_nm < 1.5,
        "Curvilinear ILT EPE should be < 1.5 nm, got {:.2} nm", report.curvilinear_epe_nm);
    assert!(report.epe_improvement_pct > 75.0,
        "Curvilinear ILT should yield > 75% EPE reduction, got {:.1}%", report.epe_improvement_pct);

    // 3. Contour smoothness and vertex generation
    assert!(report.contour_vertices_count >= 24);
    assert_eq!(contour.len(), report.contour_vertices_count);
    assert!(report.is_ilt_converged, "Curvilinear ILT must achieve convergence");
}

#[test]
fn test_microfluidic_liquid_cooling_multi_kilowatt_thermal_relief() {
    let geom = MicrochannelGeometry {
        channel_width_um: 30.0,
        channel_height_um: 250.0,
        fin_pitch_um: 60.0,
        die_length_mm: 20.0,
        die_width_mm: 20.0,
        die_power_w: 1500.0, // 1.5 kW high-performance AI processor
    };
    let fluid = CoolantConditions {
        inlet_temp_c: 25.0,
        flow_rate_l_min: 1.2,
        fluid_conductivity_w_m_k: 0.607,
        fluid_density_kg_m3: 997.0,
        fluid_specific_heat_j_kg_k: 4182.0,
        fluid_viscosity_pa_s: 8.9e-4,
    };

    let engine = MicrofluidicEngine::new();
    let report = engine.evaluate_cooling(&geom, &fluid);

    // 1. Channel Count: 20000 / 60 = 333 channels
    assert_eq!(report.channel_count, 333);

    // 2. Convective Heat Transfer Coefficient
    assert!(report.convective_heat_coeff_w_m2_k > 35_000.0,
        "Convective coefficient should exceed 35,000 W/m^2*K, got {:.0}", report.convective_heat_coeff_w_m2_k);

    // 3. Effective Thermal Resistance: < 0.04 K/W
    assert!(report.effective_thermal_resistance_k_w < 0.040,
        "Effective thermal resistance should be < 0.04 K/W, got {:.4} K/W", report.effective_thermal_resistance_k_w);

    // 4. Junction Temperature: Under 1500W load, junction must remain <= 65.0 °C
    assert!(report.peak_junction_temp_c <= 65.0,
        "Junction temperature should remain <= 65.0 °C, got {:.2} °C", report.peak_junction_temp_c);

    // 5. Pressure Drop and Pumping Power
    assert!(report.pressure_drop_kpa > 10.0 && report.pressure_drop_kpa < 100.0,
        "Pumping pressure drop should be ~20-60 kPa, got {:.1} kPa", report.pressure_drop_kpa);
    assert!(report.pumping_power_w < 5.0,
        "Pumping power should be < 5 W, got {:.2} W", report.pumping_power_w);
    assert!(report.is_cooling_adequate, "Microfluidic cooling must maintain safe junction thermal limits");
}

#[test]
fn test_substrate_transient_latchup_guard_ring_compliance() {
    let spec = LatchupSpec {
        injected_current_ma: 12.0,
        guard_ring_distance_um: 12.0,
        max_allowed_tap_spacing_um: 15.0,
        substrate_resistivity_ohm_cm: 10.0,
        supply_voltage_vdd: 0.75,
        base_emitter_turn_on_v: 0.65,
        holding_voltage_v: 1.15,
    };

    let engine = LatchupEngine::new();
    let report = engine.evaluate_latchup(&spec);

    // 1. Guard Ring Return Resistance: ~19.8 Ohm
    assert!(report.substrate_tap_resistance_ohms > 15.0 && report.substrate_tap_resistance_ohms < 25.0,
        "Substrate tap resistance should be ~19.8 Ohm, got {:.2} Ohm", report.substrate_tap_resistance_ohms);

    // 2. Induced Potential Rise: 12 mA * 19.8 Ohm ~ 0.238 V < 0.65 V
    assert!(report.induced_parasitic_voltage_v < 0.35,
        "Induced parasitic voltage must be < 0.35 V, got {:.3} V", report.induced_parasitic_voltage_v);

    // 3. Safety Margin
    assert!(report.latchup_safety_margin_v >= 0.20,
        "Latch-up safety margin must be >= 0.20 V, got {:.3} V", report.latchup_safety_margin_v);

    // 4. Holding Voltage Safety: 1.15 V > 0.75 V
    assert!(report.is_holding_safe, "Holding voltage must exceed VDD to guarantee latch-up extinction");
    assert!(report.is_latchup_immune, "Substrate layout must be immune to transient latch-up");
}
