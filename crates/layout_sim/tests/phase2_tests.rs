use layout_sim::{
    Layout, Box2D, Region,
    LayerTech, ParasiticExtractor,
    Grid2D, IrDropSimulator,
    TransientThermalSimulator,
};

#[test]
fn test_pex_3d_parasitics_and_elmore_delay() {
    let mut layout = Layout::new(1e-9); // 1 nm DBU
    let m1_idx = layout.get_or_create_layer(1, 0);
    let m2_idx = layout.get_or_create_layer(2, 0);

    let cell_idx = layout.create_cell("CRITICAL_PATH_NET");
    {
        let cell = layout.cell_mut(cell_idx).unwrap();
        // M1 line: 100 nm width, 10,000 nm (10 um) length
        let m1_store = cell.ensure_layer(m1_idx);
        m1_store.insert_box(Box2D::from_coords(0, 0, 100, 10000));

        // M2 line: 200 nm width, 20,000 nm (20 um) length
        let m2_store = cell.ensure_layer(m2_idx);
        m2_store.insert_box(Box2D::from_coords(100, 10000, 20100, 10200));
    }

    let tech_layers = vec![
        LayerTech::new(m1_idx, "M1", 0.08, 100.0, 150.0, 3.9), // 0.08 Ohm/sq, 150 nm SiO2 ILD
        LayerTech::new(m2_idx, "M2", 0.04, 150.0, 200.0, 3.0), // 0.04 Ohm/sq, 200 nm Low-k ILD
    ];

    let pex = ParasiticExtractor::new(1e-9, tech_layers);
    let cell = layout.cell(cell_idx).unwrap();

    let m1_wires = pex.extract_layer_parasitics(cell, &pex.tech_layers[0]);
    assert_eq!(m1_wires.len(), 1);
    let w1 = &m1_wires[0];
    // R = 0.08 * (10000 / 100) = 8.0 Ohms
    assert!((w1.resistance_ohms - 8.0).abs() < 1e-6);
    // Area C: (3.9 * 8.854e-12 / 150e-9) * (100e-9 * 10000e-9) = 2.302e-16 F = ~0.23 fF
    assert!(w1.area_capacitance_ff > 0.20 && w1.area_capacitance_ff < 0.25);
    // Fringe C: 2 * 0.085 * 10 um = 1.70 fF
    assert!((w1.fringe_capacitance_ff - 1.70).abs() < 1e-6);
    assert!(w1.total_capacitance_ff > 1.90);
    assert!(w1.rc_delay_ps > 0.005);

    let summary = pex.extract_cell_summary(cell);
    assert_eq!(summary.segments.len(), 2);
    assert!(summary.total_resistance_ohms > 11.0); // 8.0 (M1) + 4.0 (M2) = 12.0 Ohms
    assert!(summary.total_capacitance_ff > 4.0);
    assert!(summary.elmore_delay_ps > 0.0);
}

#[test]
fn test_ir_drop_and_electromigration_solver() {
    let w = 20;
    let h = 20;
    let mut metal_density = Grid2D::new(w, h, 10.0, 10.0, 0.40); // 40% uniform power grid metal fill
    let mut current_draw = Grid2D::new(w, h, 10.0, 10.0, 0.10);  // 0.10 mA leakage baseline

    // Core hotspot sinks 15 mA dynamic current in a 4x4 region
    for y in 8..12 {
        for x in 8..12 {
            current_draw.set(x, y, 15.0);
            metal_density.set(x, y, 0.70); // 70% thick straps
        }
    }

    // Power pads placed at the four corners
    let power_pads = vec![(0, 0), (19, 0), (0, 19), (19, 19)];

    let solver = IrDropSimulator {
        nominal_vdd: 1.0,
        em_limit_ma_per_um2: 1.5,
        metal_resistivity_ohm_m: 1.7e-8,
        metal_thickness_nm: 100.0,
        max_iterations: 1000,
        tolerance: 1e-5,
    };

    let results = solver.solve_ir_drop(&metal_density, &current_draw, &power_pads);

    // Assertions on power integrity
    assert!(results.max_voltage_drop_mv > 0.0);
    assert!(results.min_rail_voltage_v < 1.0);
    assert!(results.min_rail_voltage_v >= 0.80); // Ensure no catastrophic collapse
    assert_eq!(*results.voltage_grid.get(0, 0), 1.0); // Pad pinned to 1.0 V
    assert_eq!(*results.voltage_grid.get(19, 19), 1.0);

    // Center nodes should experience significant voltage drop
    let center_drop = *results.ir_drop_grid.get(10, 10);
    assert!(center_drop > 0.0);

    // Check EM current density
    let em_center = *results.current_density_grid.get(10, 10);
    assert!(em_center > 0.0);
}

#[test]
fn test_transient_thermal_diffusion() {
    let w = 15;
    let h = 15;
    let metal_density = Grid2D::new(w, h, 10e-6, 10e-6, 0.30); // 10 um pitch, 30% metal density
    let mut base_power = Grid2D::new(w, h, 10e-6, 10e-6, 1e7);   // 10 MW/m^3 background

    // High power density core (500 MW/m^3) at center
    for y in 6..9 {
        for x in 6..9 {
            base_power.set(x, y, 5e8);
        }
    }

    // Dynamic toggle activity: heating burst followed by cooling idle period
    let toggle_activity = vec![1.0, 1.2, 1.5, 1.8, 2.0, 1.5, 0.8, 0.0, 0.0, 0.0, 0.0, 0.0];
    let dt_step = 1e-4; // 100 us steps

    let sim = TransientThermalSimulator {
        ambient_temp_k: 300.0,
        substrate_thickness_m: 100e-6,
        heatsink_htc_w_m2k: 30000.0,
        ..Default::default()
    };

    let results = sim.simulate_transient(&metal_density, &base_power, &toggle_activity, dt_step);

    assert_eq!(results.time_points_s.len(), 13);
    assert_eq!(results.peak_temperature_history_k.len(), 13);

    // Temperature should reach a peak and then cool during idle
    let peak_max = *results.peak_temperature_history_k.iter().max_by(|a, b| a.partial_cmp(b).unwrap()).unwrap();
    let peak_at_end = *results.peak_temperature_history_k.last().unwrap();

    assert!(peak_max > 300.0);
    assert!(peak_max > peak_at_end); // Cooled down
    assert!(peak_at_end < peak_max);
    assert!(results.thermal_time_constant_ms > 0.0);
}

#[test]
fn test_scanline_polygon_booleans() {
    let mut reg_a = Region::new();
    let mut reg_b = Region::new();

    // Box A: [0, 0] to [100, 100]
    reg_a.insert_box(&Box2D::from_coords(0, 0, 100, 100));
    // Box B: [50, 0] to [150, 100]
    reg_b.insert_box(&Box2D::from_coords(50, 0, 150, 100));

    // 1. AND: Overlap is [50, 0] to [100, 100] -> Area = 50 * 100 = 5000
    let reg_and = reg_a.and(&reg_b);
    assert_eq!(reg_and.total_area(), 5000.0);

    // 2. OR: Combined span [0, 0] to [150, 100] -> Area = 150 * 100 = 15000
    let reg_or = reg_a.or(&reg_b);
    assert_eq!(reg_or.total_area(), 15000.0);

    // 3. NOT: A \ B is [0, 0] to [50, 100] -> Area = 50 * 100 = 5000
    let reg_not = reg_a.not(&reg_b);
    assert_eq!(reg_not.total_area(), 5000.0);

    // 4. XOR: (A \ B) + (B \ A) -> Area = 5000 + 5000 = 10000
    let reg_xor = reg_a.xor(&reg_b);
    assert_eq!(reg_xor.total_area(), 10000.0);
}
