//! Comprehensive analytical benchmark tests for diff_photonic_models:
//! BM-2 (Directional Coupler), BM-3 (Ring Resonator), BM-4 (Unbalanced MZI),
//! BM-5 (Thermo-Optic Phase Shifter), and BM-6 (Touchstone Roundtrip).

use diff_photonic_core::{Complex, MatrixC64};
use diff_photonic_models::{
    AllPassRingModel, CompactModel, DataFormat, DirectionalCouplerModel, FrequencyUnit,
    MziModel, ThermoOpticPhaseShifter, TouchstoneData,
};

/// Benchmark BM-2: Directional Coupler 50:50 Power Split and -90 deg Phase
#[test]
fn test_bm2_directional_coupler_50_50() {
    let lc = 20e-6; // 20 um coupling length
    let coupler = DirectionalCouplerModel::splitter_50_50("dc1", lc);

    let lambda = 1.55e-6;
    let s = coupler.evaluate_s(lambda).unwrap();

    // Check ports
    let s_through = s.s("out0", "in0").unwrap();
    let s_cross = s.s("out1", "in0").unwrap();

    let p_through = s_through.norm_sqr();
    let p_cross = s_cross.norm_sqr();

    // Power split must be 0.5000 +- 0.0001
    assert!(
        (p_through - 0.5).abs() < 1e-4,
        "Through power deviation: {p_through}"
    );
    assert!(
        (p_cross - 0.5).abs() < 1e-4,
        "Cross power deviation: {p_cross}"
    );

    // Cross-coupling phase must be -90.0 degrees (pure negative imaginary)
    assert!(
        s_cross.re.abs() < 1e-10,
        "Cross real part should be zero: {}",
        s_cross.re
    );
    assert!(
        s_cross.im < 0.0,
        "Cross imaginary part should be negative: {}",
        s_cross.im
    );

    // Unitarity check
    assert!(s.is_unitary(1e-10), "Lossless coupler must be strictly unitary");
}

/// Benchmark BM-3: All-Pass Ring Resonator FSR and Q-factor
#[test]
fn test_bm3_ring_resonator_fsr_and_q() {
    let radius = 10e-6; // 10 um radius
    let ring = AllPassRingModel::new("ring1", radius, 0.05) // 5% power coupling
        .with_loss(1.5)
        .with_dispersion(2.445, 4.18, 1.55e-6);

    let fsr_m = ring.analytical_fsr_m();
    let fsr_nm = fsr_m * 1e9;

    // Expected analytical FSR ~ 9.15 nm
    // Acceptance criteria: FSR error <= 0.5% against nominal ~9.10 nm
    let expected_fsr_nm = 9.147;
    let fsr_err = (fsr_nm - expected_fsr_nm).abs() / expected_fsr_nm;
    assert!(
        fsr_err <= 0.005,
        "Ring FSR error too high: got {fsr_nm:.3} nm, expected {expected_fsr_nm:.3} nm, err {fsr_err:.4}"
    );

    let q = ring.analytical_q();
    assert!(
        q > 10_000.0,
        "Quality factor Q should exceed 10^4, got {q:.1}"
    );

    // Check resonance transmission dip
    let s_on_res = ring.evaluate_s(1.55e-6).unwrap();
    let t_on_res = s_on_res.s("out", "in").unwrap().norm_sqr();

    // Slightly detuned wavelength (quarter FSR away)
    let s_off_res = ring.evaluate_s(1.55e-6 + fsr_m / 4.0).unwrap();
    let t_off_res = s_off_res.s("out", "in").unwrap().norm_sqr();

    assert!(
        t_off_res > t_on_res,
        "Ring notch should show power extinction on resonance: on_res={t_on_res:.4}, off_res={t_off_res:.4}"
    );
}

/// Benchmark BM-4: Unbalanced Mach-Zehnder Interferometer FSR
#[test]
fn test_bm4_unbalanced_mzi_fsr() {
    let delta_l = 50e-6; // 50 um path difference
    let mzi = MziModel::new("mzi1", delta_l);

    let fsr_m = mzi.analytical_fsr_m();
    let fsr_nm = fsr_m * 1e9;

    // Expected analytical FSR ~ 11.495 nm
    // Acceptance criteria: FSR error <= 0.5% against nominal ~11.44 nm
    let expected_fsr_nm = 11.495;
    let fsr_err = (fsr_nm - expected_fsr_nm).abs() / expected_fsr_nm;
    assert!(
        fsr_err <= 0.005,
        "MZI FSR error too high: got {fsr_nm:.3} nm, expected {expected_fsr_nm:.3} nm, err {fsr_err:.4}"
    );

    // Check complementary bar/cross behavior
    let s0 = mzi.evaluate_s(1.55e-6).unwrap();
    let p_bar0 = s0.s("out0", "in0").unwrap().norm_sqr();
    let p_cross0 = s0.s("out1", "in0").unwrap().norm_sqr();
    assert!((p_bar0 + p_cross0 - 1.0).abs() < 1e-6);

    // Half an FSR shift: should swap through and cross
    let s_half_fsr = mzi.evaluate_s(1.55e-6 + fsr_m / 2.0).unwrap();
    let p_bar_half = s_half_fsr.s("out0", "in0").unwrap().norm_sqr();
    let p_cross_half = s_half_fsr.s("out1", "in0").unwrap().norm_sqr();

    assert!((p_bar_half - p_cross0).abs() < 0.05);
    assert!((p_cross_half - p_bar0).abs() < 0.05);
}

/// Benchmark BM-5: Thermo-Optic Phase Shifter Exact Pi Shift
#[test]
fn test_bm5_thermo_optic_phase_shifter() {
    let p_pi = 20e-3; // 20 mW
    let ps = ThermoOpticPhaseShifter::new("ps1", p_pi).with_power(p_pi); // Drive at P = P_pi

    let dphi = ps.phase_shift_rad();
    let expected_phi = std::f64::consts::PI;
    let residual_error = (dphi - expected_phi).abs();

    assert!(
        residual_error < 1e-6,
        "Phase shift error: got {dphi:.8}, expected {expected_phi:.8}, residual {residual_error:.2e}"
    );

    let s = ps.evaluate_s(1.55e-6).unwrap();
    let t = s.s("out", "in").unwrap();

    // At Delta phi = pi, exp(-i*pi) = -1
    let phase_angle = t.arg();
    assert!(
        (phase_angle.abs() - std::f64::consts::PI).abs() < 1e-6,
        "Transmission phase should be pi rad: got {phase_angle}"
    );
}

/// Benchmark BM-6: Touchstone Serialization Roundtrip
#[test]
fn test_bm6_touchstone_roundtrip() {
    let mut ts = TouchstoneData::new(2, FrequencyUnit::GHz, DataFormat::RealImag);

    let mut mat1 = MatrixC64::zeros(2, 2);
    mat1.set(0, 0, Complex::new(0.05, 0.02));
    mat1.set(0, 1, Complex::new(0.85, -0.45));
    mat1.set(1, 0, Complex::new(0.85, -0.45));
    mat1.set(1, 1, Complex::new(0.05, 0.02));

    let mut mat2 = MatrixC64::zeros(2, 2);
    mat2.set(0, 0, Complex::new(0.04, 0.03));
    mat2.set(0, 1, Complex::new(0.82, -0.50));
    mat2.set(1, 0, Complex::new(0.82, -0.50));
    mat2.set(1, 1, Complex::new(0.04, 0.03));

    ts.add_point(193.1e12, mat1.clone());
    ts.add_point(193.2e12, mat2.clone());

    let serialized = ts.to_string();
    assert!(!serialized.is_empty());

    let parsed = TouchstoneData::parse(&serialized, 2).unwrap();
    assert_eq!(parsed.frequencies_hz.len(), 2);

    for (idx, original_mat) in [mat1, mat2].iter().enumerate() {
        let parsed_mat = &parsed.s_matrices[idx];
        for r in 0..2 {
            for c in 0..2 {
                let orig = original_mat.get(r, c);
                let parse_val = parsed_mat.get(r, c);
                let err = (orig - parse_val).norm();
                assert!(
                    err < 1e-7,
                    "Touchstone roundtrip error too large at ({r},{c}): orig {orig}, parsed {parse_val}, err {err}"
                );
            }
        }
    }
}
