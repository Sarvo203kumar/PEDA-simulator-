use std::f64::consts::PI;
use photonic_qpu::complex::Complex;
use photonic_qpu::fock::FockState;
use photonic_qpu::gates::PhotonicGate;
use photonic_qpu::circuit::PhotonicCircuit;
use photonic_qpu::simulator::QuantumSimulator;
use photonic_qpu::hardware::HardwareCompiler;
use photonic_qpu::gds::compile_circuit_to_gds;
use photonic_qpu::drc::PhotonicDrcEngine;
use photonic_qpu::continuous_variable::GaussianState;
use photonic_qpu::tdc::HardwareTdcEmulator;
use photonic_qpu::gbs::{HafnianEngine, GaussianBosonSampler};
use photonic_qpu::mbqc::{ClusterStateGraph, OpticalFusionEngine};
use photonic_qpu::noise::DensityMatrix;
use photonic_qpu::qec::{DualRailQubit, PhotonicErasureCode};
use photonic_qpu::vqe::{MolecularHamiltonian, PhotonicVqeEngine};
use photonic_qpu::feedforward::{OpticalDelayLine, ElectronicControlBudget, ActiveFeedForwardEngine};
use photonic_qpu::clements::ClementsMesh;
use photonic_qpu::qkd::QkdSimulator;
use photonic_qpu::cavity_qed::{CavityQedParameters, CavityQedEngine};
use photonic_qpu::rhg_lattice::{RhgLattice, RhgCoord, FaceOrientation};
use photonic_qpu::qnn::{PhotonicNeuralNetwork, PhotonicLinearLayer, PhotonicActivation};
use photonic_qpu::thermal_decoupling::{ThermalCrossTalkModel, ThermalPidController};
use photonic_qpu::matrix::UnitaryMatrix;
use photonic_qpu::gkp::{GkpState, GkpBasisState};
use photonic_qpu::tomography::{TomographyCounts, TomographyEngine};
use photonic_qpu::qrng::QrngEngine;
use photonic_qpu::bqc::BqcEngine;
use photonic_qpu::solovay_kitaev::SolovayKitaevCompiler;
use photonic_qpu::snspd::{SnspdEngine, SnspdParameters};
use photonic_qpu::multi_chip_interconnect::{CouplerType, OpticalFiberLink, MultiChipInterconnect};
use photonic_qpu::qaoa::{Graph, PhotonicQaoaAnsatz};
use photonic_qpu::foundry_process_pdk::PhotonicFoundrySimulator;
use photonic_qpu::lattice_surgery::{LogicalQubitState, PlanarCodePatch, LatticeSurgeryCoordinator};
use photonic_qpu::qpe::QpeEngine;
use photonic_qpu::eom_traveling_wave::TflnModulatorConfig;
use photonic_qpu::time_bin_multiplexer::{TemporalPhotonPulse, TimeBinDemultiplexer};
use photonic_qpu::gbs_vibronic::{MolecularVibrationalProfile, GbsVibronicEngine};
use photonic_qpu::wdm_frequency_comb::{MicroRingConfig, WdmFilterBank};
use photonic_qpu::magic_state_distillation::{MagicState, MagicStateDistillationFactory};
use photonic_qpu::quantum_walk::{QuantumRandomWalk1D, SshTopologicalLattice};
use photonic_qpu::cryo_cmos_driver::CryoCmosAsicConfig;
use photonic_qpu::quantum_memory::{QuantumMemoryMaterial, QuantumMemoryEngine};
use photonic_qpu::quantum_repeater::{RepeaterNodeConfig, QuantumRepeaterEngine};
use photonic_qpu::qudit::{QuditState, QuditEngine};
use photonic_qpu::qml_kernel::{PhotonicFeatureMap, PhotonicQsvm};
use photonic_qpu::variational_classifier::PhotonicVqc;
use photonic_qpu::quantum_generative::PhotonicQcbm;
use photonic_qpu::quantum_error_mitigation::{ExtrapolationMethod, QuantumErrorMitigationEngine};
use photonic_qpu::entanglement_witness::{WitnessTargetState, EntanglementWitnessEngine};
use photonic_qpu::wavefront_shaping::ScatteringMedium;
use photonic_qpu::topological_anyons::{TopologicalPhase, TopologicalAnyonEngine};
use photonic_qpu::optomechanics::OptomechanicalEngine;
use photonic_qpu::streaming_telemetry::StreamingTelemetryEngine;

#[test]
fn test_complex_arithmetic() {
    let a = Complex::new(3.0, 4.0);
    let b = Complex::new(1.0, -2.0);
    assert_eq!(a + b, Complex::new(4.0, 2.0));
    assert_eq!(a * b, Complex::new(11.0, -2.0));
    assert!((a.norm() - 5.0).abs() < 1e-9);
}

#[test]
fn test_fock_basis_enumeration() {
    let basis = FockState::generate_basis(2, 2);
    assert_eq!(basis.len(), 3);
    assert_eq!(basis[0].modes, vec![0, 2]);
    assert_eq!(basis[1].modes, vec![1, 1]);
    assert_eq!(basis[2].modes, vec![2, 0]);
}

#[test]
fn test_hong_ou_mandel_zero_transmission() {
    let mut circuit = PhotonicCircuit::new(2);
    circuit.add(PhotonicGate::BeamSplitter5050 { mode_a: 0, mode_b: 1 });

    let u = circuit.compile_unitary();
    let in_state = FockState::new(vec![1, 1]);
    let result = QuantumSimulator::simulate(&u, &in_state);

    let p_11 = *result.probabilities.get(&FockState::new(vec![1, 1])).unwrap();
    assert!(p_11 < 1e-12, "HOM effect failed: |1, 1> probability is {}", p_11);

    let p_20 = *result.probabilities.get(&FockState::new(vec![2, 0])).unwrap();
    let p_02 = *result.probabilities.get(&FockState::new(vec![0, 2])).unwrap();
    assert!((p_20 - 0.5).abs() < 1e-6);
    assert!((p_02 - 0.5).abs() < 1e-6);
}

#[test]
fn test_qft_unitary() {
    let mut circuit = PhotonicCircuit::new(4);
    circuit.add(PhotonicGate::QFT { start_mode: 0, modes_count: 4 });

    let u = circuit.compile_unitary();
    let in_state = FockState::new(vec![1, 0, 0, 0]);
    let result = QuantumSimulator::simulate(&u, &in_state);

    for state in FockState::generate_basis(4, 1) {
        let p = *result.probabilities.get(&state).unwrap();
        assert!((p - 0.25).abs() < 1e-6);
    }
}

#[test]
fn test_hardware_compiler_dac() {
    let compiler = HardwareCompiler::default();
    let spec_pi = compiler.compile_phase("HEATER_0", PI);
    assert_eq!(spec_pi.power_mw, 20.0);
    assert!((spec_pi.voltage_v - (0.020 * 100.0f64).sqrt()).abs() < 1e-6);
    assert!(spec_pi.dac_code > 0);
}

#[test]
fn test_gds_emission() {
    let mut circuit = PhotonicCircuit::new(2);
    circuit.add(PhotonicGate::BeamSplitter5050 { mode_a: 0, mode_b: 1 });
    let bytes = compile_circuit_to_gds(&circuit, "test_mask.gds").unwrap();
    assert!(bytes > 500);
    let _ = std::fs::remove_file("test_mask.gds");
}

// --- Phase 2 Tests ---

#[test]
fn test_phase2_foundry_drc_clean() {
    let mut circuit = PhotonicCircuit::new(2);
    circuit.add(PhotonicGate::BeamSplitter5050 { mode_a: 0, mode_b: 1 });
    let drc = PhotonicDrcEngine::default();
    let report = drc.verify_circuit_layout(&circuit);
    assert!(report.is_clean, "DRC check should pass clean on standard layout");
    assert_eq!(report.violations.len(), 0);
}

#[test]
fn test_phase2_continuous_variable_squeezing() {
    let mut state = GaussianState::vacuum(1);
    // Apply 5 dB squeezing (r = 0.575)
    state.apply_squeezing(0, 0.575, 0.0);
    let (sqz_db, anti_sqz_db) = state.get_squeezing_db(0);
    assert!((sqz_db - 5.0).abs() < 0.2, "Expected ~5 dB squeezing, got {}", sqz_db);
    assert!((anti_sqz_db - 5.0).abs() < 0.2, "Expected ~5 dB anti-squeezing, got {}", anti_sqz_db);

    // Wigner function must be positive at origin for Gaussian states
    let w0 = state.wigner(0, 0.0, 0.0);
    assert!(w0 > 0.0);
}

#[test]
fn test_phase2_tdc_antibunching_dip() {
    let tdc = HardwareTdcEmulator::default();
    let hist = tdc.simulate_hbt_single_photon_stream(20000, 5000, 0.98);
    let g2_0 = hist.g2_zero();
    assert!(g2_0 < 0.2, "Expected non-classical single-photon dip g2(0) < 0.2, got {}", g2_0);
}

// --- Phase 3 Tests ---

#[test]
fn test_phase3_hafnian_analytical() {
    // 4x4 matrix with known values:
    // Haf(A) = A01*A23 + A02*A13 + A03*A12
    let mut mat = vec![vec![Complex::ZERO; 4]; 4];
    mat[0][1] = Complex::new(2.0, 0.0); mat[1][0] = mat[0][1];
    mat[2][3] = Complex::new(3.0, 0.0); mat[3][2] = mat[2][3]; // product = 6.0

    mat[0][2] = Complex::new(4.0, 0.0); mat[2][0] = mat[0][2];
    mat[1][3] = Complex::new(5.0, 0.0); mat[3][1] = mat[1][3]; // product = 20.0

    mat[0][3] = Complex::new(1.0, 0.0); mat[3][0] = mat[0][3];
    mat[1][2] = Complex::new(7.0, 0.0); mat[2][1] = mat[1][2]; // product = 7.0

    let haf = HafnianEngine::hafnian(&mat);
    assert!((haf.re - 33.0).abs() < 1e-12);
    assert!((haf.im - 0.0).abs() < 1e-12);

    // Odd-sized matrix hafnian is 0
    let mat3 = vec![vec![Complex::new(1.0, 0.0); 3]; 3];
    assert_eq!(HafnianEngine::hafnian(&mat3), Complex::ZERO);

    // GBS sampler pattern prob
    let gbs = GaussianBosonSampler::new(4);
    let prob = gbs.sample_pattern_probability(&[0, 1, 2, 3]);
    assert!(prob >= 0.0);
}

#[test]
fn test_phase3_mbqc_cluster_graph_and_fusion() {
    // 1D Linear cluster: 4 nodes -> 3 edges
    let lin = ClusterStateGraph::linear_cluster(4);
    assert_eq!(lin.nodes.len(), 4);
    assert_eq!(lin.edges.len(), 3);
    let nbrs1 = lin.neighbors(1);
    assert!(nbrs1.contains(&0) && nbrs1.contains(&2));

    // 2D Square lattice: 2x2 = 4 nodes -> 4 edges
    let mut sq = ClusterStateGraph::square_lattice(2, 2);
    assert_eq!(sq.nodes.len(), 4);
    assert_eq!(sq.edges.len(), 4);

    // Measurement
    sq.measure_node(0, "X", 1);
    assert!(sq.nodes[0].is_measured);
    assert_eq!(sq.nodes[0].measurement_basis.as_deref(), Some("X"));
    assert_eq!(sq.nodes[0].outcome, Some(1));

    // Optical Type-II Fusion
    let res_success = OpticalFusionEngine::execute_type2_fusion(12345);
    let res_failure = OpticalFusionEngine::execute_type2_fusion(99991);
    assert!(res_success.heralded_clicks == (1, 1) || res_success.heralded_clicks == (2, 0));
    assert!(res_failure.heralded_clicks == (1, 1) || res_failure.heralded_clicks == (2, 0));
}

#[test]
fn test_phase3_open_system_noise_and_fidelity() {
    let inv_sqrt2 = 1.0 / 2.0f64.sqrt();
    let pure_psi = vec![Complex::new(inv_sqrt2, 0.0), Complex::new(inv_sqrt2, 0.0)];

    let mut rho = DensityMatrix::from_pure_state(&pure_psi);

    // Initial state: Pure state, Tr = 1, Purity = 1, Fidelity = 1
    assert!((rho.trace() - 1.0).abs() < 1e-12);
    assert!((rho.purity() - 1.0).abs() < 1e-12);
    assert!((rho.fidelity_pure(&pure_psi) - 1.0).abs() < 1e-12);

    // Dephasing
    rho.apply_dephasing(0.3);
    assert!((rho.trace() - 1.0).abs() < 1e-12);
    assert!(rho.purity() < 1.0, "Purity must decrease under dephasing");
    let fid_dephased = rho.fidelity_pure(&pure_psi);
    assert!(fid_dephased < 1.0, "Fidelity must decrease under dephasing");

    // Waveguide Attenuation Loss
    rho.apply_optical_attenuation(0.8);
    let fid_attenuated = rho.fidelity_pure(&pure_psi);
    assert!(fid_attenuated <= fid_dephased, "Fidelity must further decrease with attenuation loss");
}

// --- Phase 4 Tests ---

#[test]
fn test_phase4_qec_erasure_decoding() {
    let encoded = PhotonicErasureCode::encode(1);
    assert_eq!(encoded.len(), 3);
    assert_eq!(encoded[0], DualRailQubit::One);

    // Simulate 2 lost photons (erasures on indices 0 and 2)
    let corrupted = vec![DualRailQubit::Erasure, DualRailQubit::One, DualRailQubit::Erasure];
    let syndrome = PhotonicErasureCode::decode(&corrupted, 1);
    assert!(syndrome.corrected_successfully, "Distance-3 erasure code should correct 2 erasures");
    assert_eq!(syndrome.decoded_logical_bit, Some(1));
    assert_eq!(syndrome.erasure_indices, vec![0, 2]);

    // All 3 lost
    let all_lost = vec![DualRailQubit::Erasure, DualRailQubit::Erasure, DualRailQubit::Erasure];
    let syndrome_fail = PhotonicErasureCode::decode(&all_lost, 1);
    assert!(!syndrome_fail.corrected_successfully);
    assert_eq!(syndrome_fail.decoded_logical_bit, None);
}

#[test]
fn test_phase4_vqe_parameter_shift_and_convergence() {
    let h2 = MolecularHamiltonian::h2_equilibrium();
    let exact = h2.exact_ground_state_energy();

    // Verify parameter-shift gradient against numerical finite difference at theta = 0.5 rad
    let theta_test = 0.5;
    let grad_ps = PhotonicVqeEngine::parameter_shift_gradient(&h2, theta_test);
    let eps = 1e-5;
    let grad_num = (PhotonicVqeEngine::evaluate_energy(&h2, theta_test + eps)
        - PhotonicVqeEngine::evaluate_energy(&h2, theta_test - eps)) / (2.0 * eps);
    assert!((grad_ps - grad_num).abs() < 1e-4, "Parameter-shift gradient matches finite difference");

    // Optimize
    let res = PhotonicVqeEngine::optimize(&h2, 0.2, 20, 0.35);
    assert!(res.error_hartree < 0.005, "VQE ground state error should be < 5 mHa, got {}", res.error_hartree);
    assert!((res.minimum_energy - exact).abs() < 0.005);
}

#[test]
fn test_phase4_feedforward_timing_budget() {
    let delay = OpticalDelayLine::smf28(30.0);
    let elec = ElectronicControlBudget::default();
    let timing = ActiveFeedForwardEngine::evaluate_timing_budget(&delay, &elec);

    assert!(timing.optical_delay_ns > 140.0, "30m fiber should give > 140 ns delay");
    assert!(timing.electronic_latency_ns < 60.0, "Electronics should be < 60 ns");
    assert!(timing.timing_slack_ns > 80.0, "Slack margin should exceed 80 ns");
    assert!(timing.is_physically_realizable);
    assert!(timing.fiber_transmission > 0.99);

    // Switching
    let (v_on, _) = ActiveFeedForwardEngine::simulate_conditional_switching(true, &timing);
    let (v_off, _) = ActiveFeedForwardEngine::simulate_conditional_switching(false, &timing);
    assert_eq!(v_on, 1.8);
    assert_eq!(v_off, 0.0);
}

// --- Phase 5 Tests ---

#[test]
fn test_phase5_clements_decomposition() {
    let inv_sqrt2 = 1.0 / (2.0f64).sqrt();
    let bs2 = photonic_qpu::matrix::UnitaryMatrix::new(
        2,
        vec![
            Complex::new(inv_sqrt2, 0.0), Complex::new(-inv_sqrt2, 0.0),
            Complex::new(inv_sqrt2, 0.0), Complex::new(inv_sqrt2, 0.0),
        ],
    );

    let mesh = ClementsMesh::decompose(&bs2);
    assert!(mesh.elements.len() <= 1);
    let err = mesh.reconstruction_error(&bs2);
    assert!(err < 1e-7, "Reconstruction error must be < 1e-7, got {}", err);

    let circuit = mesh.to_photonic_circuit();
    assert_eq!(circuit.modes, 2);
}

#[test]
fn test_phase5_qkd_eavesdropping_detection() {
    // Clean link (20 km)
    let clean = QkdSimulator::simulate_bb84(300, 20.0, false, 0x1234);
    assert!(clean.sifted_key_length > 0);
    assert!(clean.measured_qber < 0.05, "Clean QBER should be low");
    assert!(!clean.protocol_aborted, "Clean transmission should not abort");
    assert!(clean.final_secret_key_bits > 0);

    // Eavesdropped link (20 km, Eve active)
    let eve = QkdSimulator::simulate_bb84(300, 20.0, true, 0x5678);
    assert!(eve.measured_qber > 0.15, "Intercept-resend QBER should exceed 15%, got {}", eve.measured_qber);
    assert!(eve.protocol_aborted, "Protocol must abort when Eve is active");
    assert_eq!(eve.final_secret_key_bits, 0);
}

#[test]
fn test_phase5_cavity_qed_source_metrics() {
    let params = CavityQedParameters::default();
    let rep = CavityQedEngine::analyze(&params);

    assert!(rep.purcell_factor > 100.0, "Purcell factor should be > 100");
    assert!(rep.cavity_lifetime_ps < 20.0, "Cavity lifetime should be < 20 ps");
    assert!(rep.photon_indistinguishability > 0.95, "Indistinguishability should exceed 95%");
    assert!(rep.theoretical_hom_visibility > 0.90, "HOM visibility should exceed 90%");
    assert!(rep.single_photon_purity_g2 < 0.05, "g2(0) should be < 0.05");
    assert!(rep.fiber_brightness_per_pulse > 0.70, "Brightness should exceed 70%");
}

// --- Phase 6 Tests ---

#[test]
fn test_phase6_rhg_lattice_stabilizers() {
    let mut lattice = RhgLattice::new(3, 3, 3);
    assert_eq!(lattice.detect_syndrome_defects().len(), 0, "Initial lattice should have zero defects");

    // Inject Pauli Z error on an internal face
    let err_coord = RhgCoord::new(1, 1, 1);
    lattice.inject_pauli_error(err_coord, FaceOrientation::XNormal);

    let defects = lattice.detect_syndrome_defects();
    assert_eq!(defects.len(), 2, "Single face flip must create exactly 2 syndrome defects in adjacent cells");

    // Correct error
    let corrections = lattice.decode_and_correct().expect("Decoding should succeed");
    assert_eq!(corrections, 1);
    assert_eq!(lattice.detect_syndrome_defects().len(), 0, "All stabilizers must be restored to +1");

    // Braiding winding test
    let path_b = vec![
        RhgCoord::new(1, 1, 0),
        RhgCoord::new(1, 1, 1),
        RhgCoord::new(1, 1, 2),
        RhgCoord::new(1, 1, 3),
        RhgCoord::new(1, 1, 4),
    ];
    let path_a = vec![
        RhgCoord::new(2, 1, 0),
        RhgCoord::new(1, 2, 1),
        RhgCoord::new(0, 1, 2),
        RhgCoord::new(1, 0, 3),
        RhgCoord::new(2, 1, 4),
    ];
    let winding = RhgLattice::compute_braiding_winding_number(&path_a, &path_b);
    assert!((winding - 1.0).abs() < 1e-3, "Topological winding should equal 1.0, got {}", winding);
}

#[test]
fn test_phase6_qnn_optical_inference() {
    let modes = 3;
    let mut qnn = PhotonicNeuralNetwork::new(modes);

    let u_mat = UnitaryMatrix::identity(modes);
    let layer1 = PhotonicLinearLayer::new(modes, u_mat.clone(), vec![0.0; modes]);
    let act1 = PhotonicActivation::SaturableAbsorber { i_sat: 1.0 };
    qnn.add_layer(layer1, act1);

    let layer2 = PhotonicLinearLayer::new(modes, u_mat, vec![0.0; modes]);
    let act2 = PhotonicActivation::ElectroOpticSigmoid { threshold: 0.1, beta: 5.0 };
    qnn.add_layer(layer2, act2);

    let input = vec![
        Complex::new(1.0, 0.0),
        Complex::new(0.0, 0.0),
        Complex::new(0.0, 0.0),
    ];

    let (chosen_class, distribution) = qnn.classify(&input);
    assert_eq!(chosen_class, 0, "Mode 0 has highest input energy");
    let sum_prob: f64 = distribution.iter().sum();
    assert!((sum_prob - 1.0).abs() < 1e-7, "Probabilities must sum to 1.0");

    let metrics = qnn.compute_hardware_metrics();
    assert!(metrics.propagation_latency_ps < 100.0, "Latency should be < 100 ps");
    assert!(metrics.energy_per_mac_fj < 10.0, "Energy per MAC should be < 10 fJ");
    assert!(metrics.throughput_tops > 0.0, "Throughput must be positive");
}

#[test]
fn test_phase6_thermal_decoupling_inversion() {
    let model = ThermalCrossTalkModel::from_geometry(4, 100.0, 120.0, 1.0, 0.065)
        .expect("Model should initialize");

    let target_phases = vec![PI, PI / 2.0, 0.2, 0.5];
    let (naive_err, decoupled_err) = model.evaluate_cross_talk_suppression(&target_phases);

    assert!(naive_err > 0.2, "Naive drive should exhibit substantial cross-talk error, got {}", naive_err);
    assert!(decoupled_err < 1e-10, "Decoupled inversion should yield < 1e-10 error, got {}", decoupled_err);

    // Test PID controller
    let mut pid = ThermalPidController::new(8.0, 40.0, 0.0, 1.57);
    let drift: Vec<f64> = (0..80).map(|step| if step < 10 { 0.0 } else { 2.0 }).collect();
    let trace = pid.simulate_stabilization(&drift, 1.0, 0.065, 0.05);
    let final_err = trace.last().unwrap().2;
    assert!(final_err < 0.01, "PID should suppress drift, error is {}", final_err);
}

// --- Phase 7 Tests ---

#[test]
fn test_phase7_gkp_wigner_negativity_and_correction() {
    let gkp = GkpState::new(GkpBasisState::Zero, 0.25);

    // Peak check: psi(0) should be a prominent peak, psi(sqrt(pi)) should be near zero for |0>_L
    let psi_0 = gkp.evaluate_wavefunction(0.0);
    let psi_mid = gkp.evaluate_wavefunction(std::f64::consts::PI.sqrt());
    assert!(psi_0 > 1.0, "GKP |0> should have high probability amplitude at q=0");
    assert!(psi_mid < 0.1, "GKP |0> should have near-zero amplitude at q=sqrt(pi)");

    // Wigner negativity
    let (neg_vol, min_w) = gkp.compute_wigner_negativity_volume(24, 3.5);
    assert!(min_w < -0.05, "GKP Wigner function must exhibit negative density, got {}", min_w);
    assert!(neg_vol > 0.01, "GKP state must exhibit non-zero Wigner negativity volume");

    // Syndrome displacement error correction
    let noisy_q = 0.22;
    let noisy_p = -0.31;
    let res = GkpState::correct_displacement_syndrome(noisy_q, noisy_p);
    assert!(res.correction_success);
    assert!(res.corrected_q.abs() < 1e-12, "Displacement should be zeroed");
    assert!(res.corrected_p.abs() < 1e-12, "Displacement should be zeroed");
}

#[test]
fn test_phase7_quantum_state_tomography_mle() {
    let inv_sqrt2 = 1.0 / (2.0f64).sqrt();
    let target_state = [Complex::new(inv_sqrt2, 0.0), Complex::new(0.0, inv_sqrt2)]; // |R>

    let counts = TomographyCounts {
        n_z0: 5010,
        n_z1: 4990,
        n_x_plus: 4985,
        n_x_minus: 5015,
        n_y_right: 9980,
        n_y_left: 20,
    };

    let rho_mle = TomographyEngine::reconstruct_mle(&counts, 25);
    let (l1, l2) = rho_mle.eigenvalues();

    assert!(l1 >= 0.0 && l2 >= 0.0, "MLE density matrix must have non-negative eigenvalues: ({}, {})", l1, l2);
    assert!((rho_mle.trace().re - 1.0).abs() < 1e-7, "Trace must equal 1.0");

    let fidelity = rho_mle.fidelity_pure(target_state);
    assert!(fidelity > 0.99, "Fidelity with target state must exceed 99%, got {}", fidelity);

    let purity = rho_mle.purity();
    assert!(purity > 0.98, "Purity must exceed 0.98, got {}", purity);
}

#[test]
fn test_phase7_qrng_nist_statistical_certification() {
    let num_bits = 1024;
    let bits = QrngEngine::generate_quantum_bits_homodyne(num_bits, 0x1234_5678_9ABC_DEF0);
    assert_eq!(bits.len(), num_bits);

    let report = QrngEngine::evaluate_nist_suite(&bits);

    assert!(report.monobit_p_value >= 0.01, "Monobit test must pass: {}", report.monobit_p_value);
    assert!(report.block_frequency_p_value >= 0.01, "Block frequency must pass: {}", report.block_frequency_p_value);
    assert!(report.runs_p_value >= 0.01, "Runs test must pass: {}", report.runs_p_value);
    assert!(report.dft_spectral_p_value >= 0.01, "DFT test must pass: {}", report.dft_spectral_p_value);
    assert!(report.min_entropy_per_bit > 0.95, "Min-entropy must exceed 0.95 bits/bit");
    assert!(report.nist_certified, "All NIST statistical tests must be certified");
}

// --- Phase 8 Tests ---

#[test]
fn test_phase8_blind_quantum_computing_verification() {
    let target_angles = vec![0.0, PI / 2.0, PI, PI / 4.0];
    let traps = 3;

    // Honest execution
    let honest = BqcEngine::execute_blind_computation(&target_angles, traps, false, 0x9999);
    assert_eq!(honest.computational_qubits, 4);
    assert_eq!(honest.trap_qubits, 3);
    assert_eq!(honest.traps_verified, 3, "All traps must be verified in honest execution");
    assert!(!honest.server_tampering_detected);
    assert!(honest.circuit_privacy_guaranteed);
    assert_eq!(honest.decrypted_measurement_results.len(), 4);

    // Malicious tampering
    let evil = BqcEngine::execute_blind_computation(&target_angles, traps, true, 0x6666);
    assert!(evil.server_tampering_detected, "Tampering must be detected by trap violations");
}

#[test]
fn test_phase8_solovay_kitaev_synthesis() {
    let compiler = SolovayKitaevCompiler::new(5);
    assert!(compiler.base_net.len() > 10, "Base net must contain multiple sequences");

    // Exact gate compilation (e.g. pi/4 is exact T gate)
    let seq_pi4 = compiler.compile_rz(PI / 4.0);
    assert!(seq_pi4.operator_distance < 0.05, "pi/4 rotation should be closely approximated");
    assert!(seq_pi4.t_count >= 1);
    assert!(!seq_pi4.gates.is_empty());

    // Arbitrary rotation angle
    let seq_arb = compiler.compile_rz(PI / 7.0);
    assert!(seq_arb.operator_distance < 0.15, "Arbitrary rotation should be approximated within base resolution");
}

#[test]
fn test_phase8_snspd_cryogenic_detector_physics() {
    let params = SnspdParameters::default();
    let rep = SnspdEngine::analyze(&params);

    assert!(rep.system_detection_efficiency > 0.95, "SDE should exceed 95%, got {}", rep.system_detection_efficiency);
    assert!(rep.raw_peak_voltage_mv > 0.5, "Raw peak voltage should exceed 0.5 mV");
    assert!(rep.amplified_peak_voltage_mv > 100.0, "Amplified pulse should exceed 100 mV");
    assert!(rep.recovery_time_ns < 15.0, "Kinetic recovery time should be < 15 ns");
    assert!(rep.max_count_rate_mhz > 20.0, "Max count rate should exceed 20 MHz");
    assert!(rep.timing_jitter_fwhm_ps < 20.0, "Jitter should be < 20 ps");

    // Click event
    let click = SnspdEngine::detect_photon(0, 500.0, &params, 0x7777);
    assert!(click.detected);
    assert!((click.jittered_time_ps - 500.0).abs() < 50.0, "Jitter should remain within picosecond bounds");
    assert!(click.pulse_peak_mv > 0.5);
}

// --- Phase 9 Tests ---

#[test]
fn test_phase9_multi_chip_interconnect_loss_and_teleportation() {
    let grating = CouplerType::standard_grating();
    let edge = CouplerType::ultra_low_loss_edge();

    assert!((grating.loss_db() - 1.549).abs() < 0.01, "Grating coupler loss should be ~1.55 dB");
    assert!((edge.loss_db() - 0.706).abs() < 0.01, "Edge coupler loss should be ~0.71 dB");

    let fiber = OpticalFiberLink {
        length_m: 2.0,
        attenuation_db_per_km: 0.20,
        per_db: 28.0,
        connector_loss_db: 0.10,
        phase_jitter_rad: 0.04,
    };

    let qoi = MultiChipInterconnect::new("Chip-A", "Chip-B", edge, edge, fiber);
    let budget = qoi.compute_loss_budget();

    let expected_loss = edge.loss_db() * 2.0 + (2.0 / 1000.0) * 0.20 + 0.20;
    assert!((budget.total_loss_db - expected_loss).abs() < 1e-6, "Loss budget must match sum of components");
    assert!(budget.end_to_end_transmission > 0.65, "Edge-coupled link transmission should exceed 65%");

    // Distributed Bell state generation
    let bell = qoi.generate_distributed_bell_state(80.0, 0.85, 0.95);
    assert!(bell.heralded_success_probability > 0.10, "Heralded coincidence prob should be substantial");
    assert!(bell.entanglement_rate_hz > 5_000_000.0, "Entanglement rate should be multi-MHz");
    assert!(bell.bell_state_fidelity > 0.95, "Bell state fidelity should exceed 95%, got {}", bell.bell_state_fidelity);
    assert!((bell.transit_latency_ns - 9.79).abs() < 0.2, "2m fiber latency should be ~9.79 ns");

    // Teleportation
    let alpha = Complex::new(0.6, 0.0);
    let beta = Complex::new(0.8, 0.0);
    let tel = qoi.teleport_qubit(alpha, beta, &bell);

    assert!(tel.teleportation_fidelity > 0.96, "Teleportation fidelity should exceed 96%, got {}", tel.teleportation_fidelity);
    assert!(tel.total_latency_ns > bell.transit_latency_ns, "Total latency includes SERDES digital delay");
    let rec_norm = (tel.reconstructed_state.0.norm_sqr() + tel.reconstructed_state.1.norm_sqr()).sqrt();
    assert!((rec_norm - 1.0).abs() < 1e-6, "Reconstructed state must be normalized");
}

#[test]
fn test_phase9_photonic_qaoa_max_cut_and_parameter_shift() {
    let graph = Graph::ring_4();
    let (opt_str, c_max) = graph.brute_force_max_cut();
    assert_eq!(c_max, 4.0, "C_4 ring graph max cut is 4.0");
    assert!(opt_str == 0b0101 || opt_str == 0b1010, "Bipartite optimal partition for C_4");

    // Optimal p=1 QAOA angles for C_4: gamma ≈ pi/4 (0.785), beta ≈ pi/8 (0.393)
    let p_layers = 1;
    let mut ansatz = PhotonicQaoaAnsatz::new(graph, p_layers);

    // Initial unevolved state |+>^4 (gamma=0, beta=0) has expected cut of exactly 2.0
    let unevolved_exp = ansatz.expectation_value_with_params(&[0.0], &[0.0]);
    assert!((unevolved_exp - 2.0).abs() < 1e-6, "Initial expectation value for C_4 on |+>^4 is exactly 2.0, got {}", unevolved_exp);

    // Start with initial angles
    ansatz.gamma = vec![0.55];
    ansatz.beta = vec![0.25];
    let before_opt = ansatz.expectation_value();
    assert!(before_opt > 2.0);

    // Gradients
    let (grad_g, grad_b) = ansatz.parameter_shift_gradients();
    assert_eq!(grad_g.len(), p_layers);
    assert_eq!(grad_b.len(), p_layers);

    // Optimization with appropriate learning rate
    let trace = ansatz.optimize(25, 0.05);
    println!("QAOA OPT: before = {}, after = {}, optimal_gamma = {:?}, optimal_beta = {:?}",
        before_opt, trace.final_expected_cut, trace.optimal_gamma, trace.optimal_beta);
    assert!(trace.final_expected_cut > before_opt, "Optimization should increase expected cut");
    assert!(trace.final_expected_cut >= 2.90, "Expected cut should approach 3.0, got {}", trace.final_expected_cut);
    assert!(trace.final_approximation_ratio >= 0.725, "Approximation ratio should exceed 72.5%, got {}", trace.final_approximation_ratio);

    // Sampling
    let shots = ansatz.sample_shots(1000);
    let opt_counts = shots.get("0101").copied().unwrap_or(0) + shots.get("1010").copied().unwrap_or(0);
    assert!(opt_counts > 250, "Optimal cut states should be significantly amplified by QAOA, got {}", opt_counts);
}

#[test]
fn test_phase9_foundry_pdk_pvt_yield_simulation() {
    let sim = PhotonicFoundrySimulator::default();

    // Nominal conditions
    let n_eff_nom = sim.waveguide_cfg.calculate_n_eff(0.0, 0.0, 25.0, 1550.0);
    assert!((n_eff_nom - 2.4450).abs() < 1e-6, "Nominal n_eff must be 2.4450");

    // Corners
    let corners = sim.evaluate_corners();
    assert_eq!(corners.len(), 5);
    for (corner, k, v_hom) in corners {
        assert!(k > 0.35 && k < 0.65, "Coupler ratio in corner {:?} must be reasonable: {}", corner, k);
        assert!(v_hom > 0.85, "HOM visibility in corner {:?} must be > 85%: {}", corner, v_hom);
    }

    // Monte Carlo Yield
    let rep = sim.run_monte_carlo_simulation(1000);
    assert_eq!(rep.total_dies_simulated, 1000);
    assert!(rep.functional_yield_pct > 80.0, "Wafer yield should exceed 80%, got {}%", rep.functional_yield_pct);
    assert!((rep.mean_coupler_ratio - 0.50).abs() < 0.03, "Mean coupler ratio should be centered near 0.50, got {}", rep.mean_coupler_ratio);
    assert!(rep.mean_hom_visibility > 0.95, "Mean HOM visibility should exceed 95%, got {}", rep.mean_hom_visibility);
}

// --- Phase 10 Tests ---

#[test]
fn test_phase10_topological_lattice_surgery_cnot() {
    let p1 = PlanarCodePatch::new("P1", 3, LogicalQubitState::One);
    let p2 = PlanarCodePatch::new("P2", 3, LogicalQubitState::Zero);

    assert_eq!(p1.physical_data_qubits, 13);
    assert_eq!(p1.stabilizer_count, 8);
    assert_eq!(p1.total_optical_modes(), 42);

    let mut coord = LatticeSurgeryCoordinator::new(p1, p2);

    // Smooth merge (M_ZZ parity)
    let m_zz = coord.execute_smooth_merge();
    assert_eq!(m_zz.measured_parity, -1, "Z1=-1 and Z2=+1 yields M_ZZ = -1");
    assert_eq!(m_zz.junction_stabilizers_measured, 3);

    // Full CNOT synthesis: |10>_L -> |11>_L
    let rep = coord.synthesize_logical_cnot();
    assert_eq!(rep.final_control, LogicalQubitState::One);
    assert_eq!(rep.final_target, LogicalQubitState::One);
    assert_eq!(rep.transversal_physical_gates_used, 0, "Lattice surgery uses 0 transversal physical gates");
    assert!(rep.logical_fidelity > 0.999);
}

#[test]
fn test_phase10_photonic_qpe_inverse_qft() {
    let qpe = QpeEngine::new(4);
    assert_eq!(qpe.counting_qubits, 4);
    assert_eq!(qpe.total_optical_modes(), 10);

    // Exact dyadic phase: theta = 3/8 = 0.375 -> state index 6 (0b0110)
    let exact_res = qpe.estimate_phase(0.375);
    assert_eq!(exact_res.peak_state_index, 6);
    assert_eq!(exact_res.peak_bitstring, "0110");
    assert!((exact_res.estimated_phase - 0.375).abs() < 1e-12);
    assert!((exact_res.peak_probability - 1.0).abs() < 1e-12, "Exact dyadic phase must have 100% detection probability");

    // Continuous arbitrary phase: theta = 0.350 -> closest is 6/16 = 0.375
    let cont_res = qpe.estimate_phase(0.350);
    assert_eq!(cont_res.peak_state_index, 6);
    assert!(cont_res.peak_probability > 0.55, "Dominant peak probability should exceed 55% (Nielsen-Chuang > 4/pi^2 bound), got {}", cont_res.peak_probability);
    assert!(cont_res.phase_error < 0.035);

    // Sampling
    let shots = qpe.sample_shots(&cont_res, 1000);
    let peak_counts = shots.get("0110").copied().unwrap_or(0);
    assert!(peak_counts > 500, "Dominant peak state 0110 should receive majority of counts: {}", peak_counts);
}

#[test]
fn test_phase10_tfln_traveling_wave_eom() {
    let cfg = TflnModulatorConfig::default();
    assert!((cfg.velocity_mismatch()).abs() < 0.01, "Near-zero velocity mismatch required for high bandwidth");
    assert!((cfg.v_pi_volts() - 1.80).abs() < 1e-6);

    let rep = cfg.generate_report();
    assert!(rep.f_3db_ghz > 70.0, "3-dB EO bandwidth must exceed 70 GHz, got {}", rep.f_3db_ghz);
    assert!(rep.s21_at_40ghz_db > -2.0, "S21 at 40 GHz should be > -2 dB, got {}", rep.s21_at_40ghz_db);

    // In-flight single-photon Pauli-Z pi-flip at V_pi
    let sw = rep.in_flight_switching_at_v_pi;
    assert!((sw.phase_shift_deg - 180.0).abs() < 1e-6, "Must achieve exactly 180 degree phase shift at V_pi");
    assert!((sw.phase_shift_rad - std::f64::consts::PI).abs() < 1e-6);
    assert!(sw.extinction_ratio_db > 30.0, "MZI dynamic extinction ratio should exceed 30 dB");
}

// --- Phase 11 Tests ---

#[test]
fn test_phase11_time_bin_demultiplexer_synchronization() {
    let num_channels = 4;
    let rep_rate_mhz = 80.0;
    let demux = TimeBinDemultiplexer::new(num_channels, rep_rate_mhz);

    assert_eq!(demux.delay_spools.len(), 4);
    assert!((demux.delay_spools[0].delay_ns() - 37.5).abs() < 1e-6, "Mode 0 delay should be 37.5 ns");
    assert!((demux.delay_spools[3].delay_ns() - 0.0).abs() < 1e-6, "Mode 3 delay should be 0.0 ns");

    let pulses = vec![
        TemporalPhotonPulse { pulse_id: 0, emission_time_ns: 0.0, jitter_ps: 4.5, indistinguishability: 0.99 },
        TemporalPhotonPulse { pulse_id: 1, emission_time_ns: 12.5, jitter_ps: 5.0, indistinguishability: 0.99 },
        TemporalPhotonPulse { pulse_id: 2, emission_time_ns: 25.0, jitter_ps: 4.8, indistinguishability: 0.99 },
        TemporalPhotonPulse { pulse_id: 3, emission_time_ns: 37.5, jitter_ps: 5.2, indistinguishability: 0.99 },
    ];

    let arrivals = demux.demultiplex_train(&pulses);
    assert_eq!(arrivals.len(), 4);

    // Verify all 4 pulses arrive synchronously at 37.5 ns
    for arr in &arrivals {
        assert!((arr.final_arrival_time_ns - 37.5).abs() < 1e-6, "All pulses must synchronize to 37.5 ns, got {}", arr.final_arrival_time_ns);
        assert!(arr.arrival_jitter_ps < 10.0, "Jitter should be < 10 ps");
        assert!(arr.path_transmission > 0.80, "Path transmission should exceed 80%");
    }

    // Verify HOM visibility between re-synchronized channels
    let v_hom = demux.evaluate_synchronized_hom_visibility(&arrivals[0], &arrivals[3], 0.99, 50.0);
    assert!(v_hom > 0.95, "Synchronized HOM visibility must exceed 95%, got {}", v_hom);
}

#[test]
fn test_phase11_gbs_molecular_vibronic_and_subgraphs() {
    let profile = MolecularVibrationalProfile::sulfur_dioxide();
    assert_eq!(profile.num_modes, 3);

    let squeezings = profile.mode_squeezing_parameters();
    assert_eq!(squeezings.len(), 3);
    for &r in &squeezings {
        assert!(r > 0.0, "Squeezing parameter must be positive for contracted excited mode");
    }

    let rep = GbsVibronicEngine::simulate_vibronic_spectrum(&profile);
    assert_eq!(rep.e_00_energy_cm, 30500.0);
    assert!(rep.top_vibronic_peaks.len() >= 5);
    assert_eq!(rep.top_vibronic_peaks[0].transition_energy_cm, 30500.0, "0-0 transition should be peak 1");

    // Dense Subgraphs
    let mut adj = vec![vec![0.0; 6]; 6];
    for i in 0..4 {
        for j in (i + 1)..4 {
            adj[i][j] = 1.0;
            adj[j][i] = 1.0;
        }
    }
    adj[3][4] = 1.0; adj[4][3] = 1.0;
    adj[4][5] = 1.0; adj[5][4] = 1.0;

    let sub = GbsVibronicEngine::find_dense_subgraph(6, &adj, 4);
    assert_eq!(sub.subgraph_size, 4);
    assert_eq!(sub.candidate_vertices, vec![0, 1, 2, 3], "Must identify the planted 4-clique");
    assert_eq!(sub.internal_edges, 6);
    assert!((sub.density - 1.0).abs() < 1e-6, "Planted clique density must be 1.0 (100%)");
    assert!(sub.gbs_selection_probability_amplification > 1.0);
}

#[test]
fn test_phase11_wdm_micro_ring_frequency_comb() {
    let cfg = MicroRingConfig::default();
    let fsr_ghz = cfg.free_spectral_range_ghz();
    assert!((fsr_ghz - 200.0).abs() < 5.0, "FSR should be ~200 GHz, got {}", fsr_ghz);

    let fwhm_ghz = cfg.linewidth_fwhm_ghz();
    assert!(fwhm_ghz < 2.5, "Resonance linewidth should be < 2.5 GHz, got {}", fwhm_ghz);

    let finesse = cfg.finesse();
    assert!(finesse > 80.0, "Cavity finesse should exceed 80, got {}", finesse);

    let drop_t = cfg.evaluate_drop_transmission(0.0);
    assert!(drop_t >= 0.85, "Drop port peak transmission should be >= 85%");

    let isolation = cfg.adjacent_channel_isolation_db(200.0);
    assert!(isolation > 35.0, "Adjacent channel isolation should exceed 35 dB, got {}", isolation);

    let filter_bank = WdmFilterBank::new(8, cfg);
    let channels = filter_bank.generate_channels();
    assert_eq!(channels.len(), 8);
    for ch in &channels {
        assert!(ch.wavelength_nm > 1540.0 && ch.wavelength_nm < 1560.0, "Channel within C-band: {}", ch.wavelength_nm);
        assert!(ch.crosstalk_suppression_db > 35.0);
    }
}

// --- Phase 12 Tests ---

#[test]
fn test_phase12_magic_state_distillation_and_teleportation() {
    let factory = MagicStateDistillationFactory::new(1e-4);
    let raw_error = 0.01; // 1% raw error rate
    let raw_state = MagicState::new_noisy(raw_error);

    let res = factory.distill_15_to_1(&raw_state);
    assert_eq!(res.raw_states_consumed, 15);
    assert!(res.syndrome_checks_passed);

    // Theoretical cubic suppression: 35 * (0.01)^3 = 3.5e-5
    let expected_eps_out = 35.0 * (0.01f64).powi(3);
    assert!((res.output_error_rate - expected_eps_out).abs() < 1e-8);
    assert!(res.error_suppression_factor > 250.0, "Error suppression factor should exceed 250x, got {}", res.error_suppression_factor);
    assert!(res.acceptance_probability > 0.84, "Acceptance prob should exceed 84%, got {}", res.acceptance_probability);
    assert!(res.output_magic_state.fidelity > 0.9999);

    // Fault-tolerant gate teleportation
    let tele = factory.teleport_t_gate(&res.output_magic_state);
    assert!(tele.final_logical_fidelity > 0.999, "Gate fidelity should exceed 99.9%, got {}", tele.final_logical_fidelity);
    assert!(tele.feedforward_s_gate_applied, "M_X = -1 should trigger feed-forward S-gate");
}

#[test]
fn test_phase12_quantum_random_walk_and_ssh_topology() {
    let steps = 15;
    let mut walk = QuantumRandomWalk1D::new(steps + 2);
    walk.run_steps(steps);

    let var_q = walk.compute_variance();
    let var_c = steps as f64;
    assert!(var_q > 50.0, "Quantum walk variance should exhibit ballistic scaling (expected > 50, got {})", var_q);
    assert!(var_q > 3.0 * var_c, "Quantum spreading should vastly outpace classical diffusion");

    // Symmetry check
    let probs = walk.position_probabilities();
    for (x, p) in &probs {
        let neg_x = -x;
        if let Some((_, neg_p)) = probs.iter().find(|(x_val, _)| *x_val == neg_x) {
            assert!((p - neg_p).abs() < 1e-7, "Probability distribution must be symmetric: P({})={} != P({})={}", x, p, neg_x, neg_p);
        }
    }

    // SSH Topological Dimer Lattice
    let ssh_topo = SshTopologicalLattice::new(8, 0.35, 1.15);
    assert_eq!(ssh_topo.topological_winding_number(), 1, "t1 < t2 must be topological phase (w=1)");

    let edge_profile = ssh_topo.evaluate_edge_state_profile();
    assert_eq!(edge_profile.len(), 16);
    assert!(edge_profile[0] > 0.70, "Waveguide 0 should carry > 70% of zero-mode energy, got {}", edge_profile[0]);
    assert!(edge_profile[1] < 1e-6, "Sublattice B should have zero intensity for zero-mode");

    // Trivial phase
    let ssh_triv = SshTopologicalLattice::new(8, 1.15, 0.35);
    assert_eq!(ssh_triv.topological_winding_number(), 0, "t1 > t2 must be trivial phase (w=0)");
    let triv_profile = ssh_triv.evaluate_edge_state_profile();
    for val in triv_profile {
        assert!((val - 1.0 / 16.0).abs() < 1e-6, "Trivial phase should exhibit bulk spread");
    }
}

#[test]
fn test_phase12_cryo_cmos_driver_thermal_budget() {
    let asic_cfg = CryoCmosAsicConfig::default();

    // Verify semiconductor temperature shifts
    let vth_shift_mv = (asic_cfg.transistor.threshold_voltage_v() - asic_cfg.transistor.vth_300k_v) * 1e3;
    assert!(vth_shift_mv > 120.0, "Cryogenic threshold shift should exceed +120 mV, got {}", vth_shift_mv);

    let mobility_boost = asic_cfg.transistor.cryogenic_mobility() / asic_cfg.transistor.mobility_300k;
    assert!(mobility_boost > 2.0, "Cryogenic mobility boost should exceed 2.0x, got {}", mobility_boost);

    // Thermal budget check
    let report = asic_cfg.evaluate_thermal_budget(80.0, 25.0, 0.50);
    assert!(report.energy_per_pulse_pj > 1.0 && report.energy_per_pulse_pj < 2.0, "Pulse energy should be ~1.25 pJ");
    assert!(report.total_dissipated_power_mw < 250.0, "Total dissipation should be < 250 mW, got {}", report.total_dissipated_power_mw);
    assert!(report.cooling_power_margin_mw > 700.0, "Remaining cooling margin should exceed 700 mW, got {}", report.cooling_power_margin_mw);
    assert!(report.thermal_budget_passed, "Thermal budget must pass under 1.0 W cryocooler capacity");
}

// --- Phase 13 Tests ---

#[test]
fn test_phase13_quantum_memory_storage_and_dynamical_decoupling() {
    let mat = QuantumMemoryMaterial::praseodymium_yso();
    let engine = QuantumMemoryEngine::new(mat, 1500.0);

    // Free induction decay vs CPMG
    let rep_free = engine.execute_memory_cycle(50.0, false);
    let rep_cpmg = engine.execute_memory_cycle(50.0, true);

    // Free induction decay at 50 µs (> 2 * T2*) should have significantly dropped
    assert!(rep_free.retrieval_efficiency < 0.20, "Free induction efficiency should rapidly drop after T2* (25 µs)");
    // CPMG should preserve high efficiency and fidelity
    assert!(rep_cpmg.retrieval_efficiency > 0.70, "CPMG decoupling should preserve high efficiency (> 70%)");
    assert!(rep_cpmg.storage_fidelity > 0.99, "Storage fidelity under CPMG should exceed 99%");

    // Multimode capacity check
    let modes = engine.multimode_capacity(100.0);
    assert!(modes >= 50, "Multimode capacity should exceed 50 temporal modes at 100 µs storage, got {}", modes);
}

#[test]
fn test_phase13_quantum_repeater_and_bbpssw_purification() {
    let cfg = RepeaterNodeConfig::default();
    let engine = QuantumRepeaterEngine::new(cfg);
    let rep = engine.evaluate_network();

    assert_eq!(rep.num_swapping_levels, 3);
    assert!((rep.elementary_link_distance_km - 37.5).abs() < 1e-3);
    assert!(rep.direct_fiber_transmission < 1e-5, "300 km direct fiber transmission should be < 1e-5");

    // Repeater advantage
    assert!(rep.end_to_end_repeater_rate_hz > 35.0, "Repeater rate should exceed 35 Hz, got {}", rep.end_to_end_repeater_rate_hz);
    assert!(rep.repeater_rate_advantage_ratio > 50.0, "Repeater speedup should exceed 50x over direct fiber");

    // BBPSSW purification test
    assert!(rep.raw_end_to_end_fidelity < 0.90, "Raw swapped fidelity should degrade across 3 swaps");
    assert!(rep.purified_end_to_end_fidelity > rep.raw_end_to_end_fidelity, "Purification must boost fidelity");
    assert!(rep.purified_end_to_end_fidelity > 0.91, "Purification should restore fidelity > 91%, got {}", rep.purified_end_to_end_fidelity);
    assert!(rep.purification_success_probability > 0.85);
}

#[test]
fn test_phase13_qudit_operators_and_cglmp_bell_violation() {
    let d = 4;
    let engine = QuditEngine::new(d);

    // Unitarity of 4x4 multiport Fourier splitter
    assert!(engine.verify_fourier_unitarity(), "Multiport Fourier matrix must be strictly unitary");

    // Shift and Clock operators
    let state_0 = QuditState::basis_state(d, 0);
    let shifted = engine.apply_shift_x(&state_0);
    assert_eq!(shifted.amplitudes[1].norm_sqr(), 1.0, "X_4|0> must yield |1>");

    // Clock on |1>: Z_4|1> = omega * |1> = i|1>
    let clocked = engine.apply_clock_z(&shifted);
    assert!((clocked.amplitudes[1].re - 0.0).abs() < 1e-9);
    assert!((clocked.amplitudes[1].im - 1.0).abs() < 1e-9);

    // Noise resilience
    assert!((engine.critical_noise_threshold() - 0.75).abs() < 1e-9, "Critical threshold for d=4 must be 75%");

    // CGLMP Bell parameter
    let rep = engine.analyze_qudit_entanglement();
    assert!(rep.cglmp_bell_parameter > rep.classical_local_realism_bound, "Must violate local realism bound (2.0)");
    assert!(rep.cglmp_bell_parameter > 2.8284, "d=4 CGLMP (2.8962) must exceed 2D CHSH limit (2.8284)");
    assert!(rep.non_locality_verified);
}

// --- Phase 14 Tests ---

#[test]
fn test_phase14_photonic_qsvm_kernel_classification() {
    let fmap = PhotonicFeatureMap::default();

    // Normalization check
    let (a, b) = fmap.encode(0.35, -0.72);
    assert!(((a.norm_sqr() + b.norm_sqr()) - 1.0).abs() < 1e-9);

    // Self-overlap
    let k_self = fmap.evaluate_kernel(0.25, 0.50, 0.25, 0.50);
    assert!((k_self - 1.0).abs() < 1e-9, "Self kernel overlap must be strictly 1.0");

    // Concentric ring classification
    let rep = PhotonicQsvm::benchmark_concentric_circles();
    assert!(rep.non_linear_separation_verified);
    assert!(rep.quantum_kernel_accuracy >= 0.875, "Quantum kernel accuracy should be >= 87.5%, got {}", rep.quantum_kernel_accuracy);
    assert!(rep.quantum_kernel_accuracy > rep.linear_baseline_accuracy);
}

#[test]
fn test_phase14_variational_quantum_classifier_parameter_shift() {
    let mut vqc = PhotonicVqc::new(2);
    assert_eq!(vqc.get_parameters().len(), 6);

    let sample = vec![
        photonic_qpu::qml_kernel::LabeledSample { x1: 0.5, x2: 0.5, label: 1 },
        photonic_qpu::qml_kernel::LabeledSample { x1: -0.5, x2: 0.5, label: -1 },
    ];

    // Compute parameter-shift gradients
    let grads = vqc.compute_gradients(&sample);
    assert_eq!(grads.len(), 6);

    // Finite difference check on param 0
    let eps = 1e-5;
    let mut params = vqc.get_parameters();
    let orig = params[0];

    params[0] = orig + eps;
    vqc.set_parameters(&params);
    let l_plus = vqc.compute_loss(&sample);

    params[0] = orig - eps;
    vqc.set_parameters(&params);
    let l_minus = vqc.compute_loss(&sample);

    params[0] = orig;
    vqc.set_parameters(&params);

    let fd_grad = (l_plus - l_minus) / (2.0 * eps);
    assert!((grads[0] - fd_grad).abs() < 1e-4, "Parameter-shift gradient must match finite difference: {} vs {}", grads[0], fd_grad);

    // XOR benchmark
    let rep = PhotonicVqc::benchmark_xor();
    assert!(rep.converged);
    assert!(rep.loss_reduction_ratio > 3.0, "Loss reduction factor should exceed 3.0x, got {}", rep.loss_reduction_ratio);
    assert!(rep.test_accuracy >= 0.75, "Test accuracy should be >= 75%, got {}", rep.test_accuracy);
}

#[test]
fn test_phase14_quantum_circuit_born_machine_mmd_generative() {
    let qcbm = PhotonicQcbm::default();

    // Probability normalization
    let probs = qcbm.forward_probabilities();
    let sum: f64 = probs.iter().sum();
    assert!((sum - 1.0).abs() < 1e-9, "Born probabilities must sum to 1.0");

    // Generative benchmark on bimodal distribution
    let rep = PhotonicQcbm::benchmark_bimodal_distribution();
    assert!(rep.learning_converged);
    assert!(rep.mmd_loss_reduction_factor > 3.0, "MMD loss reduction factor should exceed 3x, got {}", rep.mmd_loss_reduction_factor);
    assert!(rep.total_variation_distance < 0.25, "TVD should be < 0.25, got {}", rep.total_variation_distance);
}

#[test]
fn test_phase15_quantum_error_mitigation_zne_richardson() {
    let ideal_target = 1.0;
    let engine = QuantumErrorMitigationEngine::new(ideal_target);
    let lambdas = vec![1.0, 1.5, 2.0, 2.5, 3.0];
    let noise_kappa = 0.25;

    // 1. Richardson Polynomial Extrapolation
    let rep_rich = engine.run_zero_noise_extrapolation(&lambdas, noise_kappa, ExtrapolationMethod::RichardsonPolynomial);
    assert!(rep_rich.unmitigated_error > 0.15, "Raw error at lambda=1 should be significant");
    assert!(rep_rich.mitigated_error < 0.02, "Mitigated error should be < 0.02, got {}", rep_rich.mitigated_error);
    assert!(rep_rich.error_reduction_factor > 10.0, "Error reduction factor should exceed 10x, got {}", rep_rich.error_reduction_factor);

    // 2. Exponential Extrapolation
    let rep_exp = engine.run_zero_noise_extrapolation(&lambdas, noise_kappa, ExtrapolationMethod::ExponentialFit);
    assert!(rep_exp.mitigated_error < 0.02, "Exponential mitigated error should be < 0.02, got {}", rep_exp.mitigated_error);
    assert!(rep_exp.error_reduction_factor > 10.0);

    // 3. Virtual Distillation 2-copy purification
    let noisy_val = rep_rich.unmitigated_value;
    let vd_purified = QuantumErrorMitigationEngine::virtual_distillation_2_copy(0.90, noisy_val, ideal_target);
    assert!((vd_purified - ideal_target).abs() < (noisy_val - ideal_target).abs(), "Virtual distillation should purify state closer to ideal");
}

#[test]
fn test_phase15_entanglement_witness_and_channel_capacity() {
    // 1. Bipartite Bell state witness
    let bell_engine = EntanglementWitnessEngine::new(WitnessTargetState::BipartiteBellPhiPlus);
    let report_ent = bell_engine.measure_witness(0.95, 0.90);
    assert!(report_ent.entanglement_detected);
    assert!(report_ent.witness_expectation_value < 0.0);
    assert!(report_ent.entanglement_margin > 0.40);
    assert!(report_ent.coherent_information_bits > 0.0);

    let report_sep = bell_engine.measure_witness(0.40, 0.90);
    assert!(!report_sep.entanglement_detected);
    assert!(report_sep.witness_expectation_value > 0.0);
    assert_eq!(report_sep.entanglement_margin, 0.0);

    // 2. Tripartite GHZ witness
    let ghz_engine = EntanglementWitnessEngine::new(WitnessTargetState::TripartiteGhz);
    let ghz_rep = ghz_engine.measure_witness(0.92, 0.85);
    assert!(ghz_rep.entanglement_detected);
    assert!(ghz_rep.witness_expectation_value < 0.0);

    // 3. Channel capacity cutoff (no quantum capacity below 50% transmission)
    let lossy_rep = bell_engine.measure_witness(0.95, 0.45);
    assert_eq!(lossy_rep.coherent_information_bits, 0.0, "Channel with < 50% transmission must have 0 coherent information");
    assert!(lossy_rep.holevo_capacity_bits > 0.0, "Classical Holevo capacity persists under optical loss");
}

#[test]
fn test_phase15_wavefront_shaping_phase_conjugation() {
    let num_modes = 16;
    let medium = ScatteringMedium::new_random(num_modes, 42);
    let target_mode = 0;

    let rep = medium.execute_focusing(target_mode);
    assert!(rep.focus_converged);
    assert!(rep.shaped_target_intensity > 3.0 * rep.unshaped_target_intensity);
    assert!(rep.intensity_enhancement_ratio >= 8.0, "Enhancement should be >= 8.0x, got {}", rep.intensity_enhancement_ratio);
    assert!(rep.restored_hom_visibility > 0.80, "HOM visibility should be > 80%, got {}", rep.restored_hom_visibility);
    assert!(rep.total_transmitted_power > 0.0);
}

#[test]
fn test_phase16_topological_kitaev_mzms_and_fibonacci_braiding() {
    // 1. Kitaev Chain in Topological Phase
    let topo_engine = TopologicalAnyonEngine::default_topological(16);
    assert!(topo_engine.is_topological());
    let rep_topo = topo_engine.evaluate_kitaev_chain();
    assert_eq!(rep_topo.phase, TopologicalPhase::TopologicalNonTrivial);
    assert!(rep_topo.topological_protection_confirmed);
    assert!(rep_topo.zero_mode_energy < 1e-4);
    assert!(rep_topo.left_edge_localization > 0.95);
    assert!(rep_topo.right_edge_localization > 0.95);

    // 2. Kitaev Chain in Trivial Bulk Phase (|mu| > 2t)
    let trivial_engine = TopologicalAnyonEngine::new(16, 1.0, 1.0, 3.0);
    assert!(!trivial_engine.is_topological());
    let rep_triv = trivial_engine.evaluate_kitaev_chain();
    assert_eq!(rep_triv.phase, TopologicalPhase::TrivialBulk);
    assert!(!rep_triv.topological_protection_confirmed);

    // 3. Fibonacci Anyon Braiding
    let fib_rep = TopologicalAnyonEngine::evaluate_fibonacci_braiding();
    assert!((fib_rep.quantum_dimension - 1.6180339887).abs() < 1e-5);
    assert!(fib_rep.unitarity_error < 1e-10, "Braid operator B must be strictly unitary");
    assert!(fib_rep.topological_gate_fidelity > 0.9999);
}

#[test]
fn test_phase16_quantum_optomechanical_transduction() {
    let engine = OptomechanicalEngine::default_engine();
    assert!(engine.config.temperature_mk <= 25.0);

    let n_th = engine.thermal_phonon_occupancy();
    assert!(n_th < 0.25, "Thermal phonon occupancy at 20 mK must be < 0.25");

    let rep = engine.evaluate_transduction(1.0e4, 1.28e3);
    assert!(rep.optical_cooperativity > 50.0);
    assert!(rep.microwave_cooperativity > 50.0);
    assert!(rep.total_end_to_end_efficiency >= 0.70, "Transduction efficiency should be >= 70%, got {}", rep.total_end_to_end_efficiency);
    assert!(rep.added_noise_quanta < 0.50, "Added noise must be below 0.5 quanta, got {}", rep.added_noise_quanta);
    assert!(rep.quantum_state_transfer_fidelity > 0.85);
    assert!(rep.is_quantum_regime);
}

#[test]
fn test_phase16_asynchronous_streaming_telemetry() {
    let mut engine = StreamingTelemetryEngine::new(32);
    assert_eq!(engine.ring_buffer.capacity, 32);

    // Ingest 20 clicks
    for i in 0..20 {
        engine.record_click(100_000 + i * 10, (i % 4) as u8, i);
    }
    assert_eq!(engine.ring_buffer.len(), 20);

    // Ingest 5 coincidences
    for i in 0..5 {
        engine.record_coincidence(100_500 + i * 50, 0x0003, 12, 2);
    }
    assert_eq!(engine.ring_buffer.len(), 25);

    // Stream out a batch of 10 events
    let batch = engine.stream_ndjson_batch(10);
    assert_eq!(batch.len(), 10);
    for line in &batch {
        assert!(line.starts_with(r#"{"type":"#));
    }
    assert_eq!(engine.ring_buffer.len(), 15);

    // Ingest 25 more events to trigger controlled buffer overflow
    for i in 0..25 {
        engine.record_phase(200_000 + i * 10, i as u16, 0x1000, 0.5, 5.0);
    }
    assert_eq!(engine.ring_buffer.len(), 32); // Maxed out at capacity
    assert!(engine.ring_buffer.dropped_count() > 0, "Buffer overflow should record dropped events");

    let report = engine.generate_report();
    assert_eq!(report.total_events_ingested, 50);
    assert_eq!(report.total_events_streamed, 10);
    assert_eq!(report.coincidence_count, 5);
}






