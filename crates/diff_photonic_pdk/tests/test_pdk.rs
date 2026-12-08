//! Comprehensive Integration Tests and Benchmark BM-13 for Foundry Photonic PDKs.

use diff_photonic_core::{Complex, MatrixC64};
use diff_photonic_pdk::{
    DirectionalCoupler5050Cell, Foundry, GdsStreamWriter, LayerPurpose, MziClementsCell,
    PdkDrcEngine, PdkLvsEngine, PhotonicPdk, QpuMeshLayoutSynthesizer, StripWaveguideCell,
    ThermalPhaseShifterCell,
};
use diff_photonic_quantum::clements::ClementsMesh;

#[test]
fn test_foundry_pdk_specifications() {
    let siepic = PhotonicPdk::siepic_ubc();
    assert_eq!(siepic.foundry, Foundry::SiEpicUbc);
    assert_eq!(siepic.get_layer(LayerPurpose::WaveguideCore), Some((1, 0)));
    assert_eq!(siepic.get_layer(LayerPurpose::HeaterDoped), Some((11, 0)));
    assert_eq!(siepic.get_layer(LayerPurpose::PinRec), Some((1, 10)));
    assert_eq!(siepic.rules.min_waveguide_width_nm, 350.0);
    assert_eq!(siepic.rules.min_coupling_gap_nm, 200.0);

    let aim = PhotonicPdk::aim_photonics();
    assert_eq!(aim.foundry, Foundry::AimPhotonics);
    assert_eq!(aim.get_layer(LayerPurpose::WaveguideCore), Some((20, 0)));

    let gf = PhotonicPdk::gf_fotonix();
    assert_eq!(gf.foundry, Foundry::GfFotonix);
    assert_eq!(gf.get_layer(LayerPurpose::WaveguideCore), Some((100, 0)));
}

#[test]
fn test_gdsii_binary_stream_generation() {
    let mut gds = GdsStreamWriter::new("TEST_LIB");
    gds.start_structure("TOP_CELL");
    gds.add_box(1, 0, 0.0, 0.0, 100.0, 50.0);
    gds.add_path(1, 0, 0.50, &[(0.0, 0.0), (50.0, 0.0), (100.0, 20.0)]);
    gds.add_text(10, 10.0, 10.0, "CHIP_REV_A");
    gds.end_structure();

    let bytes = gds.finalize();
    assert!(!bytes.is_empty());
    // First 4 bytes must be HEADER record: length = 6 (0x0006), type = 0x0002
    assert_eq!(bytes[0..4], [0x00, 0x06, 0x00, 0x02]);
    // Next 2 bytes are GDS version = 7 (0x0007)
    assert_eq!(bytes[4..6], [0x00, 0x07]);
}

#[test]
fn test_standard_cells_layout() {
    let pdk = PhotonicPdk::siepic_ubc();
    let mut gds = GdsStreamWriter::new("CELLS_LIB");
    gds.start_structure("CELLS_TOP");

    let wg = StripWaveguideCell::new(100.0, 0.50);
    wg.draw(&mut gds, &pdk, 0.0, 0.0);
    let placed_wg = wg.to_placed_cell("wg_0", 0.0, 0.0);
    assert_eq!(placed_wg.pins.len(), 2);

    let coupler = DirectionalCoupler5050Cell::default();
    coupler.draw(&mut gds, &pdk, 120.0, 0.0);
    let placed_coupler = coupler.to_placed_cell("dc_0", 120.0, 0.0);
    assert_eq!(placed_coupler.pins.len(), 4);

    let heater = ThermalPhaseShifterCell::default();
    heater.draw(&mut gds, &pdk, 200.0, 0.0);
    let placed_heater = heater.to_placed_cell("ht_0", 200.0, 0.0);
    assert_eq!(placed_heater.pins.len(), 2);

    let mzi = MziClementsCell::default();
    mzi.draw(&mut gds, &pdk, 400.0, 0.0);
    let placed_mzi = mzi.to_placed_cell("mzi_0", 400.0, 0.0);
    assert_eq!(placed_mzi.pins.len(), 4);

    gds.end_structure();
    let bytes = gds.finalize();
    assert!(bytes.len() > 1024);
}

/// Benchmark BM-13: 4-Mode Clements QPU GDSII Mask Generation, DRC & Optical LVS
#[test]
fn test_bm13_clements_qpu_gdsii_drc_lvs_cleanliness() {
    // 1. Synthesize 4-mode Clements mesh from target 4-point QFT unitary
    let mut f4 = MatrixC64::zeros(4, 4);
    for j in 0..4 {
        for k in 0..4 {
            let p = (j * k) % 4;
            let val = match p {
                0 => Complex::new(0.5, 0.0),
                1 => Complex::new(0.0, 0.5),
                2 => Complex::new(-0.5, 0.0),
                3 => Complex::new(0.0, -0.5),
                _ => unreachable!(),
            };
            f4.set(j, k, val);
        }
    }

    let mesh = ClementsMesh::decompose(&f4).expect("Mesh decomposition failed");
    assert_eq!(mesh.num_cells(), 6);

    // Expected schematic netlist
    let schematic_netlist = mesh.to_circuit_netlist("clements_4x4_schematic");
    assert_eq!(schematic_netlist.components.len(), 6);
    assert_eq!(schematic_netlist.external_ports.len(), 8);

    // 2. Synthesize physical GDSII layout on SiEPIC PDK
    let pdk = PhotonicPdk::siepic_ubc();
    let synth = QpuMeshLayoutSynthesizer::new(pdk.clone());
    let (mut gds, placed_cells, ext_pins) = synth.synthesize(&mesh, "CLEMENTS_QPU_4X4");

    assert_eq!(placed_cells.len(), 6);
    assert_eq!(ext_pins.len(), 8);

    // 3. Write GDSII stream to disk
    let gds_path = std::env::temp_dir().join("clements_4x4_qpu.gds");
    let gds_path_str = gds_path.to_str().unwrap();
    gds.write_to_file(gds_path_str).expect("Failed to write GDSII mask file");

    let file_metadata = std::fs::metadata(&gds_path).expect("GDSII file must exist");
    assert!(
        file_metadata.len() > 2048,
        "GDSII file size too small: got {} bytes",
        file_metadata.len()
    );

    // 4. Physical DRC Verification
    let drc_engine = PdkDrcEngine::new(&pdk);
    let drc_report = drc_engine.verify_drc(&placed_cells);

    println!(
        "BM-13 DRC Verification: Clean = {}, Rules Checked = {}, Violations = {}",
        drc_report.is_clean,
        drc_report.rules_checked,
        drc_report.violations.len()
    );

    assert!(
        drc_report.is_clean,
        "BM-13 DRC failed with violations: {:?}",
        drc_report.violations
    );

    // 5. Optical LVS Verification
    let lvs_engine = PdkLvsEngine::new();
    let lvs_res = lvs_engine.verify_lvs("clements_4x4_extracted", &placed_cells, &ext_pins, &schematic_netlist);

    println!("BM-13 Optical LVS Verification: Result = {:?}", lvs_res);

    assert!(
        lvs_res.is_ok(),
        "BM-13 Optical LVS verification failed: {:?}",
        lvs_res.err()
    );

    println!(
        "BM-13 GDSII Tapeout Successful: Mask size = {} bytes, 100% DRC Clean, 100% LVS Clean",
        file_metadata.len()
    );
}
