//! Benchmark BM-1: Silicon Strip Waveguide Mode Solver Validation.

use diff_photonic_solvers::ModeSolver2D;

#[test]
fn test_bm1_silicon_strip_waveguide_mode() {
    let wavelength_m = 1.55e-6; // 1550 nm
    let width_m = 0.45e-6;      // 450 nm width
    let height_m = 0.22e-6;     // 220 nm height
    let n_si = 3.476;           // Silicon core
    let n_sio2 = 1.444;         // SiO2 clad and substrate

    let solver = ModeSolver2D::new(wavelength_m, width_m, height_m, n_si, n_sio2, n_sio2)
        .with_resolution(0.010e-6, 0.010e-6)
        .with_margins(0.5e-6, 0.5e-6);

    let mode = solver.solve_fundamental_te().unwrap();

    // 1. Effective index verification
    // Analytical reference: neff ~ 2.445 +- 0.04
    let expected_neff = 2.445;
    let rel_error = (mode.effective_index - expected_neff).abs() / expected_neff;

    assert!(
        rel_error <= 0.02,
        "BM-1 Effective index error exceeds 2.0%: got {:.4}, expected {:.4}, err {:.4}",
        mode.effective_index,
        expected_neff,
        rel_error
    );

    // 2. Optical Confinement Factor in Silicon core: Gamma > 65%
    assert!(
        mode.confinement_factor > 0.65,
        "BM-1 Confinement factor too low: got {:.2}%, expected > 65%",
        mode.confinement_factor * 100.0
    );

    // 3. Group index verification: ng ~ 3.8 to 4.6 (nominal ~4.18)
    assert!(
        mode.group_index > 3.6 && mode.group_index < 4.6,
        "BM-1 Group index out of expected physical range: got {:.3}, expected ~4.18",
        mode.group_index
    );
}
