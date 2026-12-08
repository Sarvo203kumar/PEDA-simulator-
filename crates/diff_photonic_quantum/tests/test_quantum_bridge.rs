//! Comprehensive analytical benchmark tests for diff_photonic_quantum:
//! BM-7 (Bosonic Commutation Invariant), BM-8 (Hong-Ou-Mandel Dip Visibility),
//! and BM-9 (Single-Photon Antibunching).

use diff_photonic_core::{Complex, MatrixC64};
use diff_photonic_quantum::{
    BosonSampler, ClementsMesh, HongOuMandelEngine, PnrdDetector, SnspdDetector, UnitaryDilation,
};

/// Benchmark BM-7: Lossy Bosonic Commutation Invariant Preservation
#[test]
fn test_bm7_bosonic_commutation_dilation() {
    // Construct a lossy 2x2 optical directional coupler with 1.5 dB insertion loss
    let loss_amp = 10.0_f64.powf(-1.5 / 20.0); // ~0.8414
    let mut lossy_s = MatrixC64::zeros(2, 2);
    let s01 = Complex::real(loss_amp * (0.5_f64).sqrt());
    let s02 = Complex::imag(-loss_amp * (0.5_f64).sqrt());
    lossy_s.set(0, 0, Complex::ZERO);
    lossy_s.set(0, 1, s01);
    lossy_s.set(1, 0, s01);
    lossy_s.set(1, 1, s02);

    // Compute Halmos-Stinespring 4x4 unitary dilation U(S)
    let dilation = UnitaryDilation::from_s_matrix(&lossy_s).unwrap();
    assert_eq!(dilation.dilated_dim, 4);

    // Check bosonic commutation preservation: ||U * U^H - I||_max < 1e-12
    let error = dilation.commutation_error();
    assert!(
        error < 1e-12,
        "BM-7 Commutation error too large: got {error:.3e}, expected < 1e-12"
    );
}

/// Benchmark BM-8: Hong-Ou-Mandel Two-Photon Interference Visibility
#[test]
fn test_bm8_hom_visibility() {
    // Ideal 50:50 beamsplitter matrix
    let s00 = Complex::real((0.5_f64).sqrt());
    let s01 = Complex::imag(-(0.5_f64).sqrt());
    let s10 = Complex::imag(-(0.5_f64).sqrt());
    let s11 = Complex::real((0.5_f64).sqrt());

    let mut bs = MatrixC64::zeros(2, 2);
    bs.set(0, 0, s00);
    bs.set(0, 1, s01);
    bs.set(1, 0, s10);
    bs.set(1, 1, s11);

    let coherence_time_ps = 1.0;
    let distinguishability = 0.0; // Indistinguishable photons

    let hom = HongOuMandelEngine::simulate_dip(
        &bs,
        coherence_time_ps,
        distinguishability,
        (-5.0, 5.0),
        101,
    );

    // At zero delay, destructive quantum interference gives zero coincidences
    assert!(
        hom.p_coinc_zero_delay < 1e-12,
        "Zero-delay coincidences should be zero: got {:.3e}",
        hom.p_coinc_zero_delay
    );

    // At infinite delay, coincidences approach 0.5
    assert!(
        (hom.p_coinc_infinite_delay - 0.5).abs() < 1e-10,
        "Infinite-delay coincidences should be 0.5: got {:.6}",
        hom.p_coinc_infinite_delay
    );

    // Visibility V_HOM = (P_inf - P_0) / P_inf = 1.0000 +- 0.0001
    assert!(
        (hom.visibility - 1.0).abs() < 1e-4,
        "BM-8 Visibility mismatch: got {:.6}, expected 1.0000",
        hom.visibility
    );
}

/// Benchmark BM-9: Single-Photon Antibunching g^(2)(0)
#[test]
fn test_bm9_single_photon_antibunching() {
    // Pure single-photon Fock state |1>: P(1) = 1.0, P(n != 1) = 0.0
    let fock_1 = vec![0.0, 1.0, 0.0, 0.0];
    let g2_fock1 = SnspdDetector::evaluate_g2_zero(&fock_1);

    // True single-photon emitter must satisfy g^(2)(0) = 0.0000 <= 1e-6
    assert!(
        g2_fock1 <= 1e-6,
        "BM-9 Single-photon antibunching failed: got g2(0) = {g2_fock1:.6}, expected 0.0000"
    );

    // Coherent laser state with mean photon number mu = 0.5
    // Poissonian distribution: P(n) = exp(-mu) * mu^n / n!
    let mu: f64 = 0.5;
    let mut coherent = Vec::new();
    let mut p_term = (-mu).exp();
    coherent.push(p_term);
    for n in 1..=10 {
        p_term = p_term * mu / (n as f64);
        coherent.push(p_term);
    }
    let g2_coherent = SnspdDetector::evaluate_g2_zero(&coherent);

    // Coherent light has g^(2)(0) = 1.0
    assert!(
        (g2_coherent - 1.0).abs() < 1e-4,
        "Coherent state should have g2(0) ~ 1.0: got {g2_coherent:.6}"
    );
}



#[test]
fn test_pnrd_povm_completeness() {
    let pnrd = PnrdDetector::new(0.85, 5); // 85% quantum efficiency

    for n in 0..=4 {
        let sum_p = pnrd.verify_completeness(n);
        assert!(
            (sum_p - 1.0).abs() < 1e-12,
            "PNRD POVM completeness violated for n={n}: sum P = {sum_p:.14}"
        );
    }
}

/// Benchmark BM-10: Clements 4x4 Unitary Mesh Synthesis & Calibration
#[test]
fn test_bm10_clements_unitary_mesh_and_calibration() {
    // 4-point Quantum Fourier Transform unitary matrix F4: F_jk = (1/2) * i^(j * k)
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

    // Verify target matrix is unitary: F4 * F4^H = I_4
    let f4_dagger = f4.dagger();
    let prod = f4.matmul(&f4_dagger);
    for r in 0..4 {
        for c in 0..4 {
            let expected = if r == c { Complex::ONE } else { Complex::ZERO };
            let diff = prod.get(r, c) - expected;
            assert!(diff.norm() < 1e-12, "Target F4 must be strictly unitary");
        }
    }

    // Synthesize Clements mesh
    let mut mesh = ClementsMesh::decompose(&f4).expect("Decomposition must succeed");
    assert_eq!(mesh.num_cells(), 6, "4-mode Clements mesh must have 6 MZI cells");

    // Evaluate initial matrix fidelity
    let initial_fidelity = mesh.evaluate_fidelity(&f4);
    assert!(
        initial_fidelity > 0.9999,
        "BM-10 Synthesis failed: initial fidelity = {initial_fidelity:.6}, expected > 0.9999"
    );

    // Now introduce hardware fabrication imperfections (+-5% coupler split error)
    for cell in &mut mesh.cells {
        cell.kappa1 = 0.525; // 5% over-coupling
        cell.kappa2 = 0.485; // 3% under-coupling
    }

    let perturbed_fidelity = mesh.evaluate_fidelity(&f4);
    assert!(
        perturbed_fidelity < 0.999,
        "Coupler errors should degrade fidelity: got {perturbed_fidelity:.4}"
    );

    // Calibrate mesh phase shifters to target unitary using gradient descent
    let calibrated_fidelity = mesh.calibrate_to_target(&f4, 200, 0.08);
    assert!(
        calibrated_fidelity > 0.9999,
        "BM-10 Calibration failed: calibrated fidelity = {calibrated_fidelity:.6}, expected > 0.9999"
    );

    println!(
        "BM-10 Clements QPU: Initial Fid = {:.6}, Perturbed = {:.4}, Calibrated = {:.6}",
        initial_fidelity, perturbed_fidelity, calibrated_fidelity
    );

    // Test conversion to physical circuit netlist
    let netlist = mesh.to_circuit_netlist("clements_4x4_qpu");
    assert_eq!(netlist.components.len(), 6);
    assert_eq!(netlist.external_ports.len(), 8); // 4 in, 4 out
}

/// Benchmark BM-11: 4-Mode Boson Sampling under Distinguishability & Loss
#[test]
fn test_bm11_boson_sampling_and_loss_transition() {
    // 4-point Hadamard-like unitary matrix
    let mut u = MatrixC64::zeros(4, 4);
    let s = 0.5;
    let hadamard_vals = [
        [ s,  s,  s,  s],
        [ s, -s,  s, -s],
        [ s,  s, -s, -s],
        [ s, -s, -s,  s],
    ];
    for r in 0..4 {
        for c in 0..4 {
            u.set(r, c, Complex::new(hadamard_vals[r][c], 0.0));
        }
    }

    // Input state: 2 photons in first two modes |1, 1, 0, 0>
    let input_fock = vec![1, 1, 0, 0];

    // Case A: Ideal quantum indistinguishable photons (D = 0.0)
    let sampler_q = BosonSampler::new(4).with_distinguishability(0.0);
    let dist_q = sampler_q
        .compute_full_distribution(&u, &input_fock)
        .expect("Distribution calculation must succeed");

    // Total probability across all 10 output configurations must sum to 1.000000000000
    let sum_p_q: f64 = dist_q.iter().map(|(_, p)| p).sum();
    assert!(
        (sum_p_q - 1.0).abs() < 1e-12,
        "BM-11 Probability conservation violated: sum P = {sum_p_q:.14}"
    );

    // Case B: Completely distinguishable classical particles (D = 1.0)
    let sampler_c = BosonSampler::new(4).with_distinguishability(1.0);
    let dist_c = sampler_c
        .compute_full_distribution(&u, &input_fock)
        .expect("Distribution calculation must succeed");

    let sum_p_c: f64 = dist_c.iter().map(|(_, p)| p).sum();
    assert!(
        (sum_p_c - 1.0).abs() < 1e-12,
        "BM-11 Classical probability conservation violated: sum P = {sum_p_c:.14}"
    );

    // Verify difference between quantum and classical distribution due to quantum interference:
    // In Hadamard mesh with |1, 1, 0, 0>, bunching into |2, 0, 0, 0> is enhanced in quantum
    let p_bunch_q = dist_q.iter().find(|(s, _)| s == &[2, 0, 0, 0]).unwrap().1;
    let p_bunch_c = dist_c.iter().find(|(s, _)| s == &[2, 0, 0, 0]).unwrap().1;

    assert!(
        (p_bunch_q - p_bunch_c).abs() > 0.01,
        "Quantum interference must produce distinguishable statistics from classical: P_q = {p_bunch_q}, P_c = {p_bunch_c}"
    );

    println!(
        "BM-11 Boson Sampling: Sum P(q) = {:.12}, Sum P(c) = {:.12}, Bunching P_q = {:.4}, P_c = {:.4}",
        sum_p_q, sum_p_c, p_bunch_q, p_bunch_c
    );
}
