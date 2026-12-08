//! Optical Layout-Versus-Schematic (LVS) and Netlist Extraction Integration Tests.

use diff_photonic_circuit::CompiledCircuit;
use diff_photonic_core::{Complex, MatrixC64};
use diff_photonic_layout::{LayoutExtractor, LayoutOpticalPin, OpticalLvsEngine, PlacedCell};
use std::collections::HashMap;

#[test]
fn test_spatial_optical_pin_snapping() {
    let mut pins = Vec::new();

    // Waveguide 1: output port at (100.0000 um, 50.0000 um), angle 0.0 deg
    pins.push(LayoutOpticalPin::new(
        "wg1",
        "out",
        100.0000,
        50.0000,
        0.0,
        0.45,
    ));

    // Waveguide 2: input port at (100.0010 um, 50.0005 um) -> dist = 1.1 nm (< 1.5 nm tol)
    // Angle: 180.005 deg -> |180.005 - 180.0| = 0.005 deg (< 0.01 deg tol)
    pins.push(LayoutOpticalPin::new(
        "wg2",
        "in",
        100.0010,
        50.0005,
        180.005,
        0.45,
    ));

    // External exposed pins
    pins.push(LayoutOpticalPin::new("wg1", "in", 0.0, 50.0, 180.0, 0.45));
    pins.push(LayoutOpticalPin::new("wg2", "out", 200.0, 50.0, 0.0, 0.45));

    let declared_external = vec!["wg1.in".to_string(), "wg2.out".to_string()];

    let lvs = OpticalLvsEngine::new();
    let report = lvs.extract_connectivity(&pins, &declared_external).unwrap();

    assert!(report.is_drc_clean());
    assert_eq!(report.matched_connections.len(), 1);
    assert_eq!(report.matched_connections[0].pin_a, "wg1.out");
    assert_eq!(report.matched_connections[0].pin_b, "wg2.in");
    assert!(report.dangling_pins.is_empty());
    assert!(report.short_circuits.is_empty());
}

#[test]
fn test_optical_short_circuit_detection() {
    let mut pins = Vec::new();

    // Three pins meeting at identical coordinate: illegal 3-way short
    pins.push(LayoutOpticalPin::new("wg1", "out", 50.0, 50.0, 0.0, 0.45));
    pins.push(LayoutOpticalPin::new("wg2", "in", 50.0, 50.0, 180.0, 0.45));
    pins.push(LayoutOpticalPin::new("wg3", "in", 50.0, 50.0, 180.0, 0.45));

    let lvs = OpticalLvsEngine::new();
    let report = lvs.extract_connectivity(&pins, &[]).unwrap();

    assert!(!report.is_drc_clean());
    assert!(!report.short_circuits.is_empty());
    assert!(report.short_circuits[0].contains("Optical short circuit"));
}

#[test]
fn test_waveguide_width_mismatch_detection() {
    let mut pins = Vec::new();

    // Pin 1 has standard width 450 nm, Pin 2 has 550 nm width (100 nm mismatch > 10 nm tol)
    pins.push(LayoutOpticalPin::new("wg1", "out", 50.0, 50.0, 0.0, 0.45));
    pins.push(LayoutOpticalPin::new("wg2", "in", 50.0, 50.0, 180.0, 0.55));

    let lvs = OpticalLvsEngine::new();
    let report = lvs.extract_connectivity(&pins, &[]).unwrap();

    assert!(!report.is_drc_clean());
    assert!(!report.width_mismatches.is_empty());
    assert!(report.width_mismatches[0].contains("Width mismatch"));
}

#[test]
fn test_layout_to_circuit_end_to_end_mzi() {
    let extractor = LayoutExtractor::new();

    let mut cell_dc_in = PlacedCell::new("dc_in", "DirectionalCoupler");
    cell_dc_in.add_pin("in0", 0.0, 10.0, 180.0, 0.45);
    cell_dc_in.add_pin("in1", 0.0, -10.0, 180.0, 0.45);
    cell_dc_in.add_pin("out0", 20.0, 10.0, 0.0, 0.45);
    cell_dc_in.add_pin("out1", 20.0, -10.0, 0.0, 0.45);

    let mut cell_wg_top = PlacedCell::new("wg_top", "Waveguide");
    cell_wg_top.add_pin("in", 20.0, 10.0, 180.0, 0.45);
    cell_wg_top.add_pin("out", 120.0, 10.0, 0.0, 0.45);

    let mut cell_wg_bot = PlacedCell::new("wg_bot", "Waveguide");
    cell_wg_bot.add_pin("in", 20.0, -10.0, 180.0, 0.45);
    cell_wg_bot.add_pin("out", 120.0, -10.0, 0.0, 0.45);

    let mut cell_dc_out = PlacedCell::new("dc_out", "DirectionalCoupler");
    cell_dc_out.add_pin("in0", 120.0, 10.0, 180.0, 0.45);
    cell_dc_out.add_pin("in1", 120.0, -10.0, 180.0, 0.45);
    cell_dc_out.add_pin("out0", 140.0, 10.0, 0.0, 0.45);
    cell_dc_out.add_pin("out1", 140.0, -10.0, 0.0, 0.45);

    let cells = vec![cell_dc_in, cell_wg_top, cell_wg_bot, cell_dc_out];
    let external_pins = vec![
        ("opt_in0", "dc_in.in0"),
        ("opt_in1", "dc_in.in1"),
        ("opt_out0", "dc_out.out0"),
        ("opt_out1", "dc_out.out1"),
    ];

    let netlist = extractor
        .extract_circuit("extracted_mzi", &cells, &external_pins)
        .unwrap();

    assert_eq!(netlist.components.len(), 4);
    assert_eq!(netlist.connections.len(), 4);
    assert_eq!(netlist.external_ports.len(), 4);

    // Feed directly to diff_photonic_circuit Schur solver!
    let mut comp_ports = HashMap::new();
    comp_ports.insert("dc_in".into(), vec!["in0".into(), "in1".into(), "out0".into(), "out1".into()]);
    comp_ports.insert("wg_top".into(), vec!["in".into(), "out".into()]);
    comp_ports.insert("wg_bot".into(), vec!["in".into(), "out".into()]);
    comp_ports.insert("dc_out".into(), vec!["in0".into(), "in1".into(), "out0".into(), "out1".into()]);

    let compiled = CompiledCircuit::compile(&netlist, &comp_ports).unwrap();

    // 50:50 DC S-matrix
    let s02 = Complex::real((0.5_f64).sqrt());
    let s03 = Complex::imag(-(0.5_f64).sqrt());
    let mut dc = MatrixC64::zeros(4, 4);
    dc.set(0, 2, s02);
    dc.set(0, 3, s03);
    dc.set(1, 2, s03);
    dc.set(1, 3, s02);
    dc.set(2, 0, s02);
    dc.set(2, 1, s03);
    dc.set(3, 0, s03);
    dc.set(3, 1, s02);

    let mut wg = MatrixC64::zeros(2, 2);
    wg.set(0, 1, Complex::ONE);
    wg.set(1, 0, Complex::ONE);

    let mut comp_s = HashMap::new();
    comp_s.insert("dc_in".into(), dc.clone());
    comp_s.insert("wg_top".into(), wg.clone());
    comp_s.insert("wg_bot".into(), wg.clone());
    comp_s.insert("dc_out".into(), dc);

    let circuit_s = compiled.solve(&comp_s, 1.55e-6).unwrap();
    let p_cross = circuit_s.s("opt_out1", "opt_in0").unwrap().norm_sqr();

    // Balanced MZI from physical layout extracts and simulates 100% cross transmission!
    assert!((p_cross - 1.0).abs() < 1e-10);
}

#[test]
fn test_centerline_circular_and_euler_bend() {
    use diff_photonic_layout::BendGeometry;

    let eff_r = 5.0;
    let circ = BendGeometry::circular_90deg(eff_r, 81);
    let eul = BendGeometry::euler_90deg(eff_r, 81);

    assert!((circ.endpoint_x_um - eff_r).abs() < 1e-6);
    assert!((circ.endpoint_y_um - eff_r).abs() < 1e-6);
    assert!((eul.endpoint_x_um - eff_r).abs() < 1e-2);
    assert!((eul.endpoint_y_um - eff_r).abs() < 1e-2);

    assert!(
        (circ.junction_curvature_jump_inv_um - 1.0 / eff_r).abs() < 1e-6,
        "Circular bend must have 1/R curvature jump at s=0"
    );
    assert!(
        eul.junction_curvature_jump_inv_um < 1e-6,
        "Clothoid Euler bend must have zero curvature jump at s=0, got {}",
        eul.junction_curvature_jump_inv_um
    );
    assert!(
        eul.max_curvature_inv_um > circ.max_curvature_inv_um,
        "Equal-footprint Euler bend peaks at higher curvature midpoint than circular"
    );
}
