//! Phase 6 Quantum Verification Suite:
//! - BM-21: Displaced Gaussian Boson Sampling via Loop Hafnians,
//!          chi(2) PPLN SPDC Quasi-Phase-Matched Waveguide JSA,
//!          and Ornstein-Uhlenbeck Stochastic Phase Noise Trajectories.

use diff_photonic_core::{Complex, MatrixC64};
use diff_photonic_quantum::{
    compute_loop_hafnian, GaussianBosonSampler, GaussianState, OrnsteinUhlenbeckNoise,
    SpdcWaveguideSource,
};
use std::f64::consts::PI;

fn factorial(n: usize) -> f64 {
    (1..=n).fold(1.0, |acc, x| acc * x as f64)
}

/// Golden Benchmark BM-21a: Loop Hafnian Exact Poisson Statistics on Displaced Coherent & Squeezed States
#[test]
fn test_bm21_loop_hafnian_displaced_gbs() {
    let alpha = Complex::new(0.70, 0.40);
    let mut coh = GaussianState::vacuum(1);
    coh.displace(0, alpha);
    assert!(coh.is_physical());

    let mean_n = alpha.norm_sqr();
    for n in 0..=4 {
        let p_exact = (-mean_n).exp() * mean_n.powi(n as i32) / factorial(n);
        let p_lhaf = GaussianBosonSampler::probability(&coh, &[n]);
        let err = (p_lhaf - p_exact).abs();
        println!(
            "BM-21 Coherent |alpha> P({n}): exact = {p_exact:.12}, loop_haf = {p_lhaf:.12}, err = {err:.2e}"
        );
        assert!(
            err < 1e-10,
            "BM-21 Loop Hafnian coherent state P({n}) error {err:.2e} >= 1e-10"
        );
    }

    // Displaced squeezed state verification
    let mut disp_sq = GaussianState::vacuum(1);
    disp_sq.apply_squeezing(0, 0.40, 0.0);
    disp_sq.displace(0, Complex::new(0.60, 0.30));
    assert!(disp_sq.is_physical());

    let mut total_prob = 0.0;
    for n in 0..=5 {
        total_prob += GaussianBosonSampler::probability(&disp_sq, &[n]);
    }
    assert!(
        total_prob > 0.99 && total_prob <= 1.0 + 1e-10,
        "Displaced squeezed truncated Fock sum out of bounds: {total_prob}"
    );

    // Direct Loop Hafnian identity check on a 2x2 symmetric matrix with self-loops
    let mat2 = vec![
        vec![Complex::new(2.0, 0.0), Complex::new(3.0, 0.0)],
        vec![Complex::new(3.0, 0.0), Complex::new(5.0, 0.0)],
    ];
    // lHaf = a00 * a11 + a01 = 2*5 + 3 = 13
    let lhaf2 = compute_loop_hafnian(&mat2);
    assert!((lhaf2.re - 13.0).abs() < 1e-12 && lhaf2.im.abs() < 1e-12);
}

/// Golden Benchmark BM-21b: chi(2) PPLN SPDC Waveguide Quasi-Phase-Matching & JSA
#[test]
fn test_bm21_spdc_ppln_qpm_jsa() {
    let spdc = SpdcWaveguideSource::ppln_default(10.0e-3, 775.0e-9)
        .with_group_indices(2.28, 2.15, 2.21)
        .with_pulse_duration(1.2e-12);

    let c = 299_792_458.0;
    let omega_p0 = 2.0 * PI * c / 775.0e-9;
    let omega_half = 0.5 * omega_p0;

    // At degenerate resonance, QPM period yields strictly zero phase mismatch
    let db0 = spdc.phase_mismatch(omega_half, omega_half);
    assert!(
        db0.abs() < 1e-6,
        "QPM phase mismatch at center resonance must be 0, got {db0:.3e}"
    );

    let jsa = spdc.compute_jsa(32, 8.0e12);
    let jsi = jsa.joint_spectral_intensity();
    let jsi_sum: f64 = jsi.iter().flatten().sum();
    assert!((jsi_sum - 1.0).abs() < 1e-9);

    println!(
        "BM-21 SPDC PPLN JSA: purity P = {:.4}, Schmidt K = {:.4}",
        jsa.spectral_purity, jsa.schmidt_number_k
    );
    assert!(jsa.spectral_purity > 0.0 && jsa.spectral_purity <= 1.0);
    assert!((jsa.schmidt_number_k - 1.0 / jsa.spectral_purity).abs() < 1e-9);
}

/// Ornstein-Uhlenbeck Stochastic Phase Noise Variance & QPU Fidelity Decay
#[test]
fn test_ornstein_uhlenbeck_phase_noise_and_fidelity_decay() {
    let sigma = 0.12;
    let tau_c = 2.0e-6;
    let dt = 0.1e-6;
    let ou = OrnsteinUhlenbeckNoise::new(tau_c, sigma);

    let traj = ou.sample_trajectory(dt, 10_000, 42);
    let mean = traj.iter().sum::<f64>() / traj.len() as f64;
    let var = traj.iter().map(|&x| (x - mean).powi(2)).sum::<f64>() / traj.len() as f64;
    let std_emp = var.sqrt();
    println!("OU Trajectory: mean = {mean:.4}, std = {std_emp:.4} (expected {sigma:.4})");
    assert!(mean.abs() < 0.015);
    assert!((std_emp - sigma).abs() < 0.02);

    // 4-mode QFT unitary fidelity decay under increasing OU phase noise
    let mut qft4 = MatrixC64::zeros(4, 4);
    for r in 0..4 {
        for c in 0..4 {
            let phase = 2.0 * PI * (r * c) as f64 / 4.0;
            qft4.set(r, c, Complex::from_polar(0.5, phase));
        }
    }

    let ou_low = OrnsteinUhlenbeckNoise::new(tau_c, 0.05);
    let ou_high = OrnsteinUhlenbeckNoise::new(tau_c, 0.35);
    let fid_low = ou_low.evaluate_unitary_fidelity_decay(&qft4, 400, dt, 20, 123);
    let fid_high = ou_high.evaluate_unitary_fidelity_decay(&qft4, 400, dt, 20, 123);
    println!("OU QFT4 Fidelity: low-noise = {fid_low:.4}, high-noise = {fid_high:.4}");
    assert!(fid_low > 0.99);
    assert!(fid_high < fid_low - 0.05);
}

#[test]
fn test_bm24_lossy_heralded_tmsv_wigner_threshold() {
    use diff_photonic_quantum::WignerEvaluator;
    use std::f64::consts::PI;

    let res_pure = WignerEvaluator::heralded_tmsv_wigner(
        0.15, 0.99, 0.99, 1, 14, -3.5, 3.5, -3.5, 3.5, 51,
    );
    let res_high_eff = WignerEvaluator::heralded_tmsv_wigner(
        0.25, 0.85, 0.85, 1, 14, -3.5, 3.5, -3.5, 3.5, 51,
    );
    let res_below_thresh = WignerEvaluator::heralded_tmsv_wigner(
        0.25, 0.45, 0.85, 1, 14, -3.5, 3.5, -3.5, 3.5, 51,
    );

    let inv_pi = -1.0 / PI;
    println!(
        "BM-24 Heralded TMSV Wigner: pure W(0)={:.4} (-1/pi={:.4}), high W(0)={:.4} (neg={:.4}), low W(0)={:.4} (neg={:.4})",
        res_pure.origin_value,
        inv_pi,
        res_high_eff.origin_value,
        res_high_eff.negativity_volume,
        res_below_thresh.origin_value,
        res_below_thresh.negativity_volume
    );

    assert!(
        (res_pure.origin_value - inv_pi).abs() < 0.05,
        "High-purity weak-pumped single-photon heralded W(0) should approach -1/pi"
    );
    assert!(
        res_high_eff.origin_value < -0.15 && res_high_eff.negativity_volume > 0.05,
        "Above 50% efficiency threshold must retain Wigner negativity"
    );
    assert!(
        res_below_thresh.origin_value > 0.0 && res_below_thresh.negativity_volume == 0.0,
        "Below 50% signal efficiency threshold must completely lose Wigner negativity"
    );
}
