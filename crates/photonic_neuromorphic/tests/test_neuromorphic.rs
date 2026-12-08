//! # Phase 13 Integration Tests: Neuromorphic Photonic Computing & In-Situ ONN Accelerator
//! Verifies:
//! 1. Non-volatile optical phase change material (O-PCM) synapses (GST, GSST, Sb2Se3) and zero static power.
//! 2. All-optical nonlinear activations (Saturable absorber, microring bistability, optical ReLU/Sigmoid/GeLU).
//! 3. Clements & Reck MZI mesh unitary conservation (U * U^dagger = I) and optical SVD MVM.
//! 4. Hardware-aware optical neural network training under thermal phase noise.

use photonic_neuromorphic::{
    PcmMaterial, PcmSynapse,
    ActivationFunctionKind, OpticalActivation,
    ClementsMesh, OpticalTensorCore,
    OpticalLayer, OpticalNeuralNetwork,
};

#[test]
fn test_phase13_pcm_synapse_non_volatile_switching() {
    let mut synapse = PcmSynapse::new(PcmMaterial::Gsst, 6.0);
    assert_eq!(synapse.static_power_consumption_w(), 0.0, "O-PCM must dissipate 0 W static power");

    // Amorphous state (chi = 0.0)
    synapse.apply_programming_pulse(0.0);
    let t_amorphous = synapse.transmittance();
    let il_amorphous_db = synapse.insertion_loss_db();
    let phase_amorphous = synapse.phase_shift_rad();

    assert!(t_amorphous > 0.90, "Amorphous GSST must have high optical transmission (> 90%)");
    assert!(il_amorphous_db < 0.50, "Amorphous insertion loss must be < 0.5 dB");
    assert_eq!(phase_amorphous, 0.0);

    // Crystalline state (chi = 1.0)
    synapse.apply_programming_pulse(1.0);
    let t_cryst = synapse.transmittance();
    let phase_cryst = synapse.phase_shift_rad();

    assert!(t_cryst < t_amorphous, "Crystalline state must have higher absorption");
    assert!(phase_cryst > 0.50, "Crystalline phase shift must be significant (> 0.5 rad)");

    // Intermediate state (chi = 0.50)
    synapse.apply_programming_pulse(0.50);
    let t_half = synapse.transmittance();
    assert!(t_half > t_cryst && t_half < t_amorphous, "Linear interpolation of non-volatile levels");
}

#[test]
fn test_phase13_all_optical_activations() {
    let act_sigmoid = OpticalActivation::new(ActivationFunctionKind::OpticalSigmoid);
    let _act_relu = OpticalActivation::new(ActivationFunctionKind::OpticalRelu);
    let act_absorber = OpticalActivation::new(ActivationFunctionKind::SaturableAbsorber);

    // Verify sub-picosecond latency and sub-100 fJ energy
    assert!(act_sigmoid.response_latency_ps < 1.0, "All-optical latency must be < 1 ps");
    assert!(act_sigmoid.energy_per_activation_fj < 50.0, "Energy must be < 50 fJ/activation");

    // Sigmoid response
    let out_low = act_sigmoid.forward(0.0);
    let out_mid = act_sigmoid.forward(2.0);
    let out_high = act_sigmoid.forward(6.0);
    assert!(out_low < out_mid && out_mid < out_high);

    // Derivative check
    let d_sigmoid = act_sigmoid.derivative(2.0);
    assert!(d_sigmoid > 0.0, "Derivative must be positive");

    // Saturable absorber transmission increases with power (bleaching)
    let abs_low = act_absorber.forward(0.5) / 0.5;
    let abs_high = act_absorber.forward(5.0) / 5.0;
    assert!(abs_high > abs_low, "Bleaching increases normalized transmittance");
}

#[test]
fn test_phase13_clements_mvm_and_unitary_conservation() {
    let dim = 4;
    let mesh = ClementsMesh::new(dim);
    let u = mesh.compute_unitary();

    // Verify unitarity: U * U^dagger = I
    for i in 0..dim {
        for j in 0..dim {
            let mut dot_re = 0.0f64;
            let mut dot_im = 0.0f64;
            for k in 0..dim {
                // u[i][k] * conj(u[j][k])
                let a = u[i][k];
                let b = u[j][k];
                dot_re += a.0 * b.0 + a.1 * b.1;
                dot_im += a.1 * b.0 - a.0 * b.1;
            }
            if i == j {
                assert!((dot_re - 1.0).abs() < 1e-4, "Diagonal entries of U * U^dagger must be 1.0");
                assert!(dot_im.abs() < 1e-4);
            } else {
                assert!(dot_re.abs() < 1e-4, "Off-diagonal entries must be 0.0");
                assert!(dot_im.abs() < 1e-4);
            }
        }
    }

    // Optical Tensor Core SVD evaluation
    let mut tensor_core = OpticalTensorCore::new(dim);
    let target_weights = vec![
        vec![0.5, 0.2, 0.1, 0.0],
        vec![0.1, 0.8, 0.3, 0.1],
        vec![0.0, 0.2, 0.6, 0.4],
        vec![0.2, 0.0, 0.1, 0.7],
    ];
    tensor_core.set_weight_matrix(&target_weights);

    let input_vec = vec![1.0, 0.5, 0.2, 0.8];
    let output_vec = tensor_core.forward_mvm(&input_vec);

    assert_eq!(output_vec.len(), dim);
    for &val in &output_vec {
        assert!(val >= 0.0, "Optical amplitude must be non-negative");
    }
}

#[test]
fn test_phase13_hardware_aware_onn_training_and_noise_tolerance() {
    let dim = 4;
    let layer1 = OpticalLayer::new(
        dim,
        OpticalActivation::new(ActivationFunctionKind::OpticalSigmoid),
        0.0, // 0 rad noise during initial training
    );
    let layer2 = OpticalLayer::new(
        dim,
        OpticalActivation::new(ActivationFunctionKind::OpticalRelu),
        0.0,
    );

    let mut onn = OpticalNeuralNetwork::new(vec![layer1, layer2]);

    let train_x = vec![1.0, 0.5, 0.2, 0.8];
    let target_y = vec![0.8, 0.4, 0.1, 0.6];

    let initial_loss = onn.train_step(&train_x, &target_y, 0.05);

    // Train for 20 epochs
    let mut final_loss = initial_loss;
    for _ in 0..20 {
        final_loss = onn.train_step(&train_x, &target_y, 0.05);
    }

    assert!(final_loss < initial_loss, "In-situ optical backpropagation must reduce MSE loss");

    // Test noise tolerance under thermal phase jitter (1.5 degrees ~ 0.026 rad)
    onn.layers[0].phase_noise_rad = 0.026;
    onn.layers[1].phase_noise_rad = 0.026;

    let noisy_output = onn.forward(&train_x);
    assert_eq!(noisy_output.len(), dim);
    for i in 0..dim {
        assert!((noisy_output[i] - target_y[i]).abs() < 1.0, "Network must remain robust under phase jitter");
    }
}
