use layout_sim::{
    Layout, Box2D, Point,
    LayoutToNetlistExtractor,
    FillConfig, DummyMetalFillEngine,
    ClockSink, ClockTreeConfig, ClockTreeEngine,
    AntennaRule, AntennaEngine,
    PhotonicWaveguide, CpoMicroring, CpoEngine,
    Grid2D,
};

#[test]
fn test_dummy_metal_fill_and_cmp_density() {
    let mut layout = Layout::new(1e-9);
    let m1_idx = layout.get_or_create_layer(4, 0);

    let cell_idx = layout.create_cell("CMP_TEST_CELL");
    {
        let cell = layout.cell_mut(cell_idx).unwrap();
        // A sparse active wire in the corner
        cell.ensure_layer(m1_idx).insert_box(Box2D::from_coords(2000, 2000, 6000, 4000));
    }

    let cell = layout.cell(cell_idx).unwrap();
    let die_bbox = Box2D::from_coords(0, 0, 40000, 40000); // 40 um x 40 um die

    let engine = DummyMetalFillEngine::new(FillConfig {
        tile_width_dbu: 1000,
        tile_height_dbu: 1000,
        tile_space_x_dbu: 1000,
        tile_space_y_dbu: 1000,
        keepout_halo_dbu: 1500,
        min_density_target: 0.15,
        max_density_target: 0.70,
        window_size_dbu: 10000,
        window_step_dbu: 5000,
    });

    let (fill_tiles, report) = engine.generate_fill(cell, m1_idx, &die_bbox);

    assert!(fill_tiles.len() > 100, "Should generate dense array of dummy fill tiles");
    assert!(report.total_fill_area_um2 > 50.0);
    assert!(report.filled_density_min >= report.original_density_min);

    // Verify halo keepout: no fill tile should overlap with expanded active box
    let active_box = Box2D::from_coords(2000, 2000, 6000, 4000);
    let halo_box = Box2D::from_coords(
        active_box.min.x - 1500,
        active_box.min.y - 1500,
        active_box.max.x + 1500,
        active_box.max.y + 1500,
    );
    for tile in &fill_tiles {
        assert!(!halo_box.intersects(tile), "Fill tile must never encroach on keep-out halo");
    }
}

#[test]
fn test_clock_tree_synthesis_and_thermal_skew() {
    let die_bbox = Box2D::from_coords(0, 0, 50000, 50000); // 50 um x 50 um

    let sinks = vec![
        ClockSink::new("FF_R0_C0", 5000, 5000, 4.0),
        ClockSink::new("FF_R0_C1", 45000, 5000, 4.0),
        ClockSink::new("FF_R1_C0", 5000, 45000, 4.0),
        ClockSink::new("FF_R1_C1", 45000, 45000, 4.0),
        ClockSink::new("FF_MID_0", 20000, 25000, 3.5),
        ClockSink::new("FF_MID_1", 30000, 25000, 3.5),
    ];

    let mut thermal_grid = Grid2D::new(10, 10, 5e-6, 5e-6, 25.0f64);
    // Create thermal gradient: bottom-left cool (25C), top-right hot (85C)
    for y in 0..10 {
        for x in 0..10 {
            thermal_grid.set(x, y, 25.0 + (x + y) as f64 * 3.0);
        }
    }

    let cts_engine = ClockTreeEngine::new(ClockTreeConfig::default());
    let (wires, report) = cts_engine.synthesize_h_tree(&sinks, &die_bbox, Some(&thermal_grid));

    assert!(!wires.is_empty(), "H-Tree wires must be generated");
    assert_eq!(report.total_sinks, 6);
    assert!(report.max_latency_ps > report.min_latency_ps);
    assert!(report.clock_skew_ps > 0.0);
    assert!(report.thermal_jitter_ps > 0.0);
}

#[test]
fn test_antenna_ratio_rule_checking() {
    let mut layout = Layout::new(1e-9);
    let diff_idx = layout.get_or_create_layer(1, 0);
    let poly_idx = layout.get_or_create_layer(2, 0);

    let cell_idx = layout.create_cell("ANTENNA_CELL");
    {
        let cell = layout.cell_mut(cell_idx).unwrap();
        // Thin gate: L=100nm, W=200nm -> A_ox = 0.02 um^2
        cell.ensure_layer(diff_idx).insert_box(Box2D::from_coords(1000, 1000, 2000, 1200));
        cell.ensure_layer(poly_idx).insert_box(Box2D::from_coords(1400, 800, 1500, 1400));
    }

    let cell = layout.cell(cell_idx).unwrap();
    let l2n = LayoutToNetlistExtractor::new(diff_idx, poly_idx);
    let circuit = l2n.extract_cell(cell);

    // Large metal wires creating huge antenna collection area
    let m1_wires = vec![Box2D::from_coords(0, 0, 10000, 2000)]; // 20 um^2
    let m2_wires = vec![Box2D::from_coords(0, 0, 30000, 2000)]; // 60 um^2

    let engine = AntennaEngine::new(AntennaRule {
        max_ratio_m1: 250.0,
        max_ratio_m2: 400.0,
        max_ratio_m3: 500.0,
        diode_protection_factor: 2.5,
    });

    // Case A: Without protection diode -> should flag violation
    let report_unprotected = engine.check_circuit_antenna(&circuit, &m1_wires, &m2_wires, false);
    assert!(!report_unprotected.is_clean);
    assert!(report_unprotected.violations_count > 0);
    assert!(report_unprotected.max_observed_ratio > 400.0);

    // Case B: With reverse-biased substrate clamp diode -> relaxed threshold protects gate
    let small_m1 = vec![Box2D::from_coords(0, 0, 2000, 1000)];
    let small_m2 = vec![Box2D::from_coords(0, 0, 2000, 1000)];
    let report_protected = engine.check_circuit_antenna(&circuit, &small_m1, &small_m2, true);
    assert!(report_protected.is_clean);
    assert_eq!(report_protected.violations_count, 0);
}

#[test]
fn test_co_packaged_optics_thermo_optic_drift() {
    let waveguides = vec![
        PhotonicWaveguide::new("WG_BUS_0", Point::new(1000, 2000), Point::new(45000, 2000), 450),
        PhotonicWaveguide::new("WG_BUS_1", Point::new(1000, 4000), Point::new(45000, 4000), 450),
    ];
    let microrings = vec![
        CpoMicroring::new("RING_MOD_0", Point::new(15000, 2000), 5.0, 1550.0),
        CpoMicroring::new("RING_MOD_1", Point::new(30000, 2000), 5.0, 1550.0),
    ];

    // Thermal grid with a 45 °C delta (25 C to 70 C)
    let mut thermal_grid = Grid2D::new(16, 16, 3e-6, 3e-6, 25.0f64);
    for y in 6..=10 {
        for x in 6..=10 {
            thermal_grid.set(x, y, 70.0);
        }
    }

    let cpo = CpoEngine::default();
    let report = cpo.evaluate_thermo_optic_coupling(&waveguides, &microrings, &thermal_grid);

    assert_eq!(report.waveguides_count, 2);
    assert_eq!(report.microrings_count, 2);
    assert!(report.temp_delta_c >= 45.0);
    assert!(report.dn_eff > 0.007); // ~ 1.86e-4 * 45 = 0.00837
    assert!(report.phase_shift_rad > 0.0);
    assert!(report.resonance_wavelength_shift_nm > 2.5); // ~ 3.0 nm shift
    assert!(report.optical_tuning_power_mw > 0.0);
}
