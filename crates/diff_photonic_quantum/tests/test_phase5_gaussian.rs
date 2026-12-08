//! Phase 5 Verification Test Suite: Continuous-Variable Gaussian Quantum Photonics & Nonlinear Sources
//!
//! Validates Golden Benchmark Gates:
//! - BM-14: Micro-ring SFWM JSA Spectral Purity & Schmidt Decomposition P = 1/K
//! - BM-15: Canonical Symplectic Invariance ||S \Omega S^T - \Omega||_max < 1e-14
//! - BM-16: Hafnian Multi-Mode Two-Mode Squeezed Vacuum Photon Statistics P(n, n) = tanh^{2n}(r)/cosh^2(r)
//! - BM-17: Heralded Single-Photon Non-Gaussian Wigner Negativity W(0, 0) = -1/\pi and \delta > 0

use diff_photonic_core::{Complex, MatrixC64};
use diff_photonic_quantum::{
    GaussianBosonSampler, GaussianState, SfwmRingSource, WignerEvaluator,
};
use std::f64::consts::PI;

/// Golden Benchmark BM-14: Ring SFWM JSA & Schmidt Spectral Purity
#[test]
fn test_bm14_ring_sfwm_jsa_purity() {
    let radius_m = 10.0e-6; // 10 um radius micro-ring
    let pump_wavelength_m = 1550.0e-9; // 1550 nm pump

    // High-Q micro-ring with short pump pulse (broadband pump relative to cavity)
    // Produces nearly factorable, spectrally unentangled photon pairs
    let ring = SfwmRingSource::new(radius_m, pump_wavelength_m)
        .with_q_factor(30_000.0)
        .with_pulse_duration(0.8e-12); // 800 fs pulse

    let jsa = ring.compute_jsa(32, 4.0);

    assert_eq!(jsa.matrix_re.len(), 32);
    assert_eq!(jsa.matrix_im.len(), 32);

    // Verify spectral purity P = 1/K \in (0, 1]
    println!("BM-14 Ring SFWM Spectral Purity P = {:.4}, Schmidt K = {:.4}", jsa.spectral_purity, jsa.schmidt_number_k);
    assert!(
        jsa.spectral_purity > 0.80,
        "Expected high spectral purity for pulsed ring SFWM source, got {:.4}",
        jsa.spectral_purity
    );
    assert!(
        jsa.schmidt_number_k >= 1.0 && jsa.schmidt_number_k < 1.30,
        "Schmidt number must be close to 1 for unentangled single-mode pairs, got {:.4}",
        jsa.schmidt_number_k
    );

    // Verify JSI 2D array properties
    let jsi = jsa.joint_spectral_intensity();
    let mut total_jsi = 0.0;
    for row in &jsi {
        for &val in row {
            total_jsi += val;
        }
    }
    assert!(total_jsi > 0.99 && total_jsi < 1.01, "Normalized JSI integral must be ~1.0, got {:.4}", total_jsi);
}

/// Helper: constructs canonical symplectic form \Omega for M modes in interleaved basis (x_0, p_0, ..., x_{M-1}, p_{M-1})
fn canonical_symplectic_form(m: usize) -> Vec<Vec<f64>> {
    let dim = 2 * m;
    let mut omega = vec![vec![0.0; dim]; dim];
    for mode in 0..m {
        let idx = 2 * mode;
        omega[idx][idx + 1] = 1.0;
        omega[idx + 1][idx] = -1.0;
    }
    omega
}

/// Helper: checks ||S * \Omega * S^T - \Omega||_max
fn symplectic_error(s: &[Vec<f64>]) -> f64 {
    let dim = s.len();
    let m = dim / 2;
    let omega = canonical_symplectic_form(m);

    // Temp = S * \Omega
    let mut temp = vec![vec![0.0; dim]; dim];
    for r in 0..dim {
        for c in 0..dim {
            let mut sum = 0.0;
            for k in 0..dim {
                sum += s[r][k] * omega[k][c];
            }
            temp[r][c] = sum;
        }
    }

    // S_omega_st = Temp * S^T
    let mut max_err = 0.0;
    for r in 0..dim {
        for c in 0..dim {
            let mut sum = 0.0;
            for k in 0..dim {
                sum += temp[r][k] * s[c][k];
            }
            let diff = (sum - omega[r][c]).abs();
            if diff > max_err {
                max_err = diff;
            }
        }
    }

    max_err
}

/// Golden Benchmark BM-15: Canonical Symplectic Invariance Sp(2M, R)
#[test]
fn test_bm15_symplectic_invariance() {
    // 1. Single-mode squeezing S_1(r, \theta)
    let r: f64 = 0.85;
    let theta: f64 = PI / 3.0;
    let cosh_r = r.cosh();
    let sinh_r = r.sinh();
    let s1 = vec![
        vec![cosh_r - sinh_r * theta.cos(), -sinh_r * theta.sin()],
        vec![-sinh_r * theta.sin(), cosh_r + sinh_r * theta.cos()],
    ];
    let err1 = symplectic_error(&s1);
    assert!(err1 < 1e-14, "BM-15 Single-mode squeezing symplectic error: {err1:.3e}");

    // 2. Two-mode squeezing S_2(r, \theta)
    let mut s2 = vec![vec![0.0; 4]; 4];
    s2[0][0] = cosh_r;
    s2[1][1] = cosh_r;
    s2[2][2] = cosh_r;
    s2[3][3] = cosh_r;
    s2[0][2] = sinh_r * theta.cos();
    s2[0][3] = sinh_r * theta.sin();
    s2[1][2] = sinh_r * theta.sin();
    s2[1][3] = -sinh_r * theta.cos();
    s2[2][0] = sinh_r * theta.cos();
    s2[2][1] = sinh_r * theta.sin();
    s2[3][0] = sinh_r * theta.sin();
    s2[3][1] = -sinh_r * theta.cos();

    let err2 = symplectic_error(&s2);
    assert!(err2 < 1e-14, "BM-15 Two-mode squeezing symplectic error: {err2:.3e}");

    // 3. Passive unitary embedding: 3x3 unitary matrix (beamsplitter mesh)
    let mut state = GaussianState::vacuum(3);
    assert!(state.is_physical());

    let mut u3 = MatrixC64::zeros(3, 3);
    let inv_sqrt3 = 1.0 / (3.0_f64).sqrt();
    for r in 0..3 {
        for c in 0..3 {
            // Discrete Fourier Transform matrix (unitary)
            let phase = 2.0 * PI * (r * c) as f64 / 3.0;
            u3.set(r, c, Complex::from_polar(inv_sqrt3, phase));
        }
    }

    state.apply_passive_unitary(&u3).unwrap();
    assert!(state.is_physical());

    // Vacuum under passive unitary remains vacuum: V = 0.5 * I_6
    for i in 0..6 {
        for j in 0..6 {
            let expected = if i == j { 0.5 } else { 0.0 };
            assert!((state.cov[i][j] - expected).abs() < 1e-14);
        }
    }
}

/// Golden Benchmark BM-16: Hafnian Multi-Mode Two-Mode Squeezed Vacuum Photon Statistics
#[test]
fn test_bm16_hafnian_tmsv_photon_statistics() {
    let r = 0.65;
    let mut tmsv = GaussianState::vacuum(2);
    tmsv.apply_two_mode_squeezing(0, 1, r, 0.0);
    assert!(tmsv.is_physical());

    let cosh_r = r.cosh();
    let tanh_r = r.tanh();

    // Theoretical analytical probabilities for TMSV:
    // P(n, n) = \tanh^{2n}(r) / \cosh^2(r)
    // P(n_a, n_b) = 0 for n_a != n_b
    let p00_exact = 1.0 / (cosh_r * cosh_r);
    let p11_exact = (tanh_r.powi(2)) / (cosh_r * cosh_r);
    let p22_exact = (tanh_r.powi(4)) / (cosh_r * cosh_r);

    let p00_haf = GaussianBosonSampler::probability(&tmsv, &[0, 0]);
    let p11_haf = GaussianBosonSampler::probability(&tmsv, &[1, 1]);
    let p22_haf = GaussianBosonSampler::probability(&tmsv, &[2, 2]);

    println!("BM-16 TMSV (r = {r}):");
    println!("  P(0, 0): Exact = {p00_exact:.6}, Hafnian = {p00_haf:.6}");
    println!("  P(1, 1): Exact = {p11_exact:.6}, Hafnian = {p11_haf:.6}");
    println!("  P(2, 2): Exact = {p22_exact:.6}, Hafnian = {p22_haf:.6}");

    assert!(
        (p00_haf - p00_exact).abs() < 1e-4,
        "BM-16 P(0,0) mismatch: haf={p00_haf}, exact={p00_exact}"
    );
    assert!(
        (p11_haf - p11_exact).abs() < 1e-4,
        "BM-16 P(1,1) mismatch: haf={p11_haf}, exact={p11_exact}"
    );
    assert!(
        (p22_haf - p22_exact).abs() < 1e-4,
        "BM-16 P(2,2) mismatch: haf={p22_haf}, exact={p22_exact}"
    );

    // Cross photon numbers: P(1, 0) and P(0, 1) must be strictly 0
    let p10_haf = GaussianBosonSampler::probability(&tmsv, &[1, 0]);
    let p01_haf = GaussianBosonSampler::probability(&tmsv, &[0, 1]);
    assert!(p10_haf < 1e-10, "P(1, 0) must be 0 for TMSV, got {p10_haf}");
    assert!(p01_haf < 1e-10, "P(0, 1) must be 0 for TMSV, got {p01_haf}");

    // Test SNSPD threshold detector probabilities
    let p_unclicked = GaussianBosonSampler::threshold_probability(&tmsv, &[false, false]);
    assert!((p_unclicked - p00_exact).abs() < 1e-4);
}

/// Golden Benchmark BM-17: Heralded Single-Photon Non-Gaussian Wigner Negativity
#[test]
fn test_bm17_wigner_negativity_heralded_photon() {
    // 1. Single-photon Fock state |1>
    let num_points = 61;
    let grid_fock1 = WignerEvaluator::evaluate_fock_state(1, -3.0, 3.0, -3.0, 3.0, num_points);

    let origin_idx = num_points / 2; // (0.0, 0.0)
    let w_origin = grid_fock1.values[origin_idx][origin_idx];
    let expected_origin = -1.0 / PI;

    println!("BM-17 Single-Photon W(0, 0): got {w_origin:.6}, expected {expected_origin:.6}");
    assert!(
        (w_origin - expected_origin).abs() < 1e-5,
        "BM-17 Origin W(0, 0) must match -1/pi, got {w_origin:.6}, expected {expected_origin:.6}"
    );

    // Must have strictly negative minimum value
    assert!(
        grid_fock1.min_value < -0.318,
        "Wigner minimum must be <= -1/pi, got {:.5}",
        grid_fock1.min_value
    );

    // Golden Non-Gaussianity Metric: Wigner Negativity Volume \delta > 0
    println!("BM-17 Wigner Negativity Volume delta = {:.5}", grid_fock1.negativity_volume);
    assert!(
        grid_fock1.negativity_volume > 0.20,
        "Single-photon state must exhibit strictly positive Wigner negativity volume, got {:.5}",
        grid_fock1.negativity_volume
    );

    // 2. Compare against Vacuum Gaussian State (which must have ZERO negativity)
    let vacuum = GaussianState::vacuum(1);
    let grid_vac = WignerEvaluator::evaluate_gaussian_mode(&vacuum, 0, -3.0, 3.0, -3.0, 3.0, num_points);
    let w_vac_origin = grid_vac.values[origin_idx][origin_idx];
    let expected_vac_origin = 1.0 / PI;
    assert!((w_vac_origin - expected_vac_origin).abs() < 1e-5);
    assert_eq!(
        grid_vac.negativity_volume, 0.0,
        "Gaussian vacuum must have strictly zero Wigner negativity"
    );

    // 3. Schrödinger Cat State (Odd cat |\alpha> - |-\alpha>)
    let grid_cat = WignerEvaluator::evaluate_cat_state(1.5, -1.0, -4.0, 4.0, -4.0, 4.0, num_points);
    assert!(
        grid_cat.negativity_volume > 0.05,
        "Odd cat state must have non-zero Wigner negativity from quantum interference"
    );
}
