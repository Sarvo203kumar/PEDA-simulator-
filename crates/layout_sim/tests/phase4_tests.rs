use layout_sim::{
    Layout, Box2D,
    LayoutToNetlistExtractor, MosfetType,
    SchematicCircuit, SchematicMosfet, LvsEngine,
    OpcConfig, OpcEngine, LithoSimulator, Grid2D,
    TsvSpec, DieLayer3D, MultiDiePackage,
    layout_dpi_init, layout_dpi_cycle_step, layout_dpi_get_thermal_hotspot, layout_dpi_shutdown,
};

#[test]
fn test_lvs_formal_graph_isomorphism() {
    let mut layout = Layout::new(1e-9);
    let diff_idx = layout.get_or_create_layer(1, 0);
    let poly_idx = layout.get_or_create_layer(2, 0);

    let cell_idx = layout.create_cell("CMOS_INV_LVS");
    {
        let cell = layout.cell_mut(cell_idx).unwrap();
        // NMOS Diffusion: [200, 200] to [1800, 800] -> W = 600, L = 200
        cell.ensure_layer(diff_idx).insert_box(Box2D::from_coords(200, 200, 1800, 800));
        // PMOS Diffusion: [200, 1400] to [1800, 2600] -> W = 1200, L = 200
        cell.ensure_layer(diff_idx).insert_box(Box2D::from_coords(200, 1400, 1800, 2600));
        // Poly Gate: [800, 50] to [1000, 2750] -> L = 200
        cell.ensure_layer(poly_idx).insert_box(Box2D::from_coords(800, 50, 1000, 2750));
    }

    let cell = layout.cell(cell_idx).unwrap();
    let l2n = LayoutToNetlistExtractor::new(diff_idx, poly_idx);
    let extracted_circuit = l2n.extract_cell(cell);

    // 1. Build matching golden schematic
    let mut golden_schematic = SchematicCircuit::new("CMOS_INV_LVS");
    golden_schematic.add_mosfet(SchematicMosfet {
        name: "M1".to_string(),
        mos_type: MosfetType::Nmos,
        drain_net: "NET_D_0".to_string(),
        gate_net: "NET_G_0".to_string(),
        source_net: "VSS".to_string(),
        bulk_net: "VSS".to_string(),
        channel_length_nm: 200.0,
        channel_width_nm: 600.0,
    });
    golden_schematic.add_mosfet(SchematicMosfet {
        name: "M2".to_string(),
        mos_type: MosfetType::Pmos,
        drain_net: "NET_D_1".to_string(),
        gate_net: "NET_G_1".to_string(),
        source_net: "VDD".to_string(),
        bulk_net: "VDD".to_string(),
        channel_length_nm: 200.0,
        channel_width_nm: 1200.0,
    });

    let lvs = LvsEngine::default();
    let report = lvs.compare(&extracted_circuit, &golden_schematic);

    assert!(report.is_matched, "LVS should pass cleanly for matching inverter");
    assert_eq!(report.discrepancies.len(), 0);
    assert_eq!(report.matched_device_pairs.len(), 2);

    // 2. Test LVS parameter mismatch detection
    let mut mismatch_schematic = SchematicCircuit::new("CMOS_INV_LVS");
    mismatch_schematic.add_mosfet(SchematicMosfet {
        name: "M1".to_string(),
        mos_type: MosfetType::Nmos,
        drain_net: "NET_D_0".to_string(),
        gate_net: "NET_G_0".to_string(),
        source_net: "VSS".to_string(),
        bulk_net: "VSS".to_string(),
        channel_length_nm: 200.0,
        channel_width_nm: 900.0, // 900nm vs 600nm in layout (> 5% difference)
    });
    mismatch_schematic.add_mosfet(SchematicMosfet {
        name: "M2".to_string(),
        mos_type: MosfetType::Pmos,
        drain_net: "NET_D_1".to_string(),
        gate_net: "NET_G_1".to_string(),
        source_net: "VDD".to_string(),
        bulk_net: "VDD".to_string(),
        channel_length_nm: 200.0,
        channel_width_nm: 1200.0,
    });

    let mismatch_report = lvs.compare(&extracted_circuit, &mismatch_schematic);
    assert!(!mismatch_report.is_matched, "LVS should fail on parameter discrepancy");
    assert!(mismatch_report.discrepancies.len() > 0);
}

#[test]
fn test_optical_proximity_correction_and_epe() {
    let wire = Box2D::from_coords(100, 100, 200, 1000); // 100nm wide vertical wire
    let opc = OpcEngine::new(OpcConfig {
        serif_size_nm: 20,
        hammerhead_ext_nm: 25,
        hammerhead_delta_w_nm: 10,
        min_feature_size_nm: 50,
    });

    let corrected_region = opc.correct_box(&wire);
    // Should have: 1 core box + 4 corner serifs + 2 line-end hammerheads = 7 shapes
    assert_eq!(corrected_region.polygons.len(), 7);

    // Evaluate Litho EPE reduction
    let litho = LithoSimulator::new(0.045, 0.38);
    let mut orig_mask = Grid2D::new(40, 40, 0.025, 0.025, 0.0f64);
    let mut corr_mask = Grid2D::new(40, 40, 0.025, 0.025, 0.0f64);

    for y in 10..=30 {
        for x in 18..=22 {
            orig_mask.set(x, y, 1.0);
            corr_mask.set(x, y, 1.0);
        }
    }
    // Add serifs to corr_mask
    corr_mask.set(17, 9, 1.0);
    corr_mask.set(23, 9, 1.0);
    corr_mask.set(17, 31, 1.0);
    corr_mask.set(23, 31, 1.0);

    let eval = opc.evaluate_opc(&orig_mask, &corr_mask, &litho);
    assert!(eval.epe_improvement_pct > 50.0);
    assert!(eval.corrected_corner_rounding_error_nm < eval.original_corner_rounding_error_nm);
}

#[test]
fn test_3d_ic_packaging_and_tsv_parasitics() {
    let spec = TsvSpec {
        diameter_um: 5.0,
        height_um: 50.0,
        liner_thickness_nm: 200.0,
        pitch_um: 25.0,
    };
    let mut pkg = MultiDiePackage::new(spec, 1024);

    let tsv_p = pkg.extract_tsv_parasitics();
    // Typical 5um x 50um Cu TSV: R ~ 40-50 mOhm, C ~ 50-80 fF
    assert!(tsv_p.resistance_mohm > 20.0 && tsv_p.resistance_mohm < 80.0);
    assert!(tsv_p.capacitance_ff > 30.0 && tsv_p.capacitance_ff < 150.0);
    assert!(tsv_p.thermal_conductance_w_k > 0.0);

    // Add 3D stack: Interposer + Compute Die + HBM Memory Die
    pkg.add_die(DieLayer3D::new("SILICON_INTERPOSER", 100.0, 5.0)); // 5 W interposer
    pkg.add_die(DieLayer3D::new("COMPUTE_CORE_DIE", 50.0, 45.0));   // 45 W compute die
    pkg.add_die(DieLayer3D::new("HBM3_MEMORY_STACK", 80.0, 15.0));  // 15 W HBM stack

    let temps = pkg.solve_thermal_stack(25.0);
    assert_eq!(temps.len(), 3);
    // Highest temperature should be in the compute die or top memory stack
    assert!(temps[1] > 25.0);
    assert!(temps[2] > 25.0);
    assert!(temps[1] > temps[0]); // Core hotter than interposer
}

#[test]
fn test_questasim_dpi_c_runtime_bridge() {
    layout_dpi_init();

    // Simulate 10 clock cycles with varying toggle counts
    let mut max_observed_vdrop = 0.0;
    for cycle in 1..=10 {
        let toggles = cycle * 12; // 12, 24, 36... toggles
        let vdrop_mv = layout_dpi_cycle_step(cycle as u64, toggles as u32);
        if vdrop_mv > max_observed_vdrop {
            max_observed_vdrop = vdrop_mv;
        }
    }

    assert!(max_observed_vdrop > 0.0);
    let temp_c = layout_dpi_get_thermal_hotspot();
    assert!(temp_c >= 25.0);

    layout_dpi_shutdown();
}
