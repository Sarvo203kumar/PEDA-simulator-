//! # pennylane_rust
//! High-performance native Rust quantum state-vector simulation engine,
//! analytical adjoint differentiator, and silicon photonic hardware bridge for PennyLane.

pub mod c_api;
pub mod circuit;
pub mod differentiation;
pub mod gates;
pub mod observables;
pub mod photonic_bridge;
pub mod statevector;

pub use circuit::QuantumCircuit;
pub use differentiation::AdjointJacobian;
pub use gates::Gate;
pub use observables::Observable;
pub use photonic_bridge::PhotonicBridge;
pub use statevector::AlignedStateVector;

#[cfg(test)]
mod tests {
    use super::*;
    use diff_photonic_core::Complex;
    use std::f64::consts::PI;

    #[test]
    fn test_aligned_allocation_and_ground_state() {
        let sv = AlignedStateVector::new(3);
        assert_eq!(sv.len(), 8);
        assert_eq!(sv.num_qubits(), 3);
        assert!((sv.norm() - 1.0).abs() < 1e-12);
        assert_eq!(sv.as_slice()[0], Complex::ONE);
        for i in 1..8 {
            assert_eq!(sv.as_slice()[i], Complex::ZERO);
        }
    }

    #[test]
    fn test_bell_state_generation() {
        // |00> -> H(0) -> (|00> + |10>)/sqrt(2) -> CNOT(0, 1) -> (|00> + |11>)/sqrt(2)
        let mut circ = QuantumCircuit::new(2);
        circ.add_gate(Gate::Hadamard { wire: 0 });
        circ.add_gate(Gate::CNOT { control: 0, target: 1 });

        let sv = circ.execute();
        let probs = sv.probabilities();

        assert!((probs[0] - 0.5).abs() < 1e-10); // |00>
        assert!(probs[1].abs() < 1e-10);        // |01>
        assert!(probs[2].abs() < 1e-10);        // |10>
        assert!((probs[3] - 0.5).abs() < 1e-10); // |11>

        // <Z0 Z1> = 1.0 for (|00> + |11>)/sqrt(2)
        let obs_zz = Observable::TensorProduct(vec![
            Observable::PauliZ { wire: 0 },
            Observable::PauliZ { wire: 1 },
        ]);
        let exp_zz = circ.expval(&obs_zz);
        assert!((exp_zz - 1.0).abs() < 1e-10);
    }

    #[test]
    fn test_ghz_state_3_qubits() {
        // 3-qubit GHZ: (|000> + |111>) / sqrt(2)
        let mut circ = QuantumCircuit::new(3);
        circ.add_gate(Gate::Hadamard { wire: 0 });
        circ.add_gate(Gate::CNOT { control: 0, target: 1 });
        circ.add_gate(Gate::CNOT { control: 1, target: 2 });

        let sv = circ.execute();
        let probs = sv.probabilities();

        assert!((probs[0] - 0.5).abs() < 1e-10); // |000>
        assert!((probs[7] - 0.5).abs() < 1e-10); // |111>
        for i in 1..7 {
            assert!(probs[i].abs() < 1e-10);
        }
    }

    #[test]
    fn test_adjoint_jacobian_matches_parameter_shift() {
        // Circuit: RX(theta, wire=0) -> expval(PauliZ(0))
        // <Z> = <0| RX^dagger Z RX |0> = cos(theta)
        // Analytical derivative: d<Z>/d(theta) = -sin(theta)
        let theta = 0.785398; // pi / 4
        let mut circ = QuantumCircuit::new(1);
        circ.add_gate(Gate::RX { wire: 0, theta });

        let obs = Observable::PauliZ { wire: 0 };

        // 1. Adjoint Jacobian gradient
        let adjoint_grads = circ.compute_gradients(&obs);
        assert_eq!(adjoint_grads.len(), 1);
        let adjoint_grad = adjoint_grads[0];

        // 2. Expected analytical: -sin(theta)
        let exact_grad = -theta.sin();
        assert!(
            (adjoint_grad - exact_grad).abs() < 1e-10,
            "Adjoint gradient {} does not match exact {}",
            adjoint_grad,
            exact_grad
        );

        // 3. Parameter-shift rule verification: [f(theta + s) - f(theta - s)] / (2 * sin(s))
        let shift = PI * 0.5;
        let mut circ_plus = QuantumCircuit::new(1);
        circ_plus.add_gate(Gate::RX { wire: 0, theta: theta + shift });
        let exp_plus = circ_plus.expval(&obs);

        let mut circ_minus = QuantumCircuit::new(1);
        circ_minus.add_gate(Gate::RX { wire: 0, theta: theta - shift });
        let exp_minus = circ_minus.expval(&obs);

        let param_shift_grad = (exp_plus - exp_minus) / 2.0;
        assert!(
            (adjoint_grad - param_shift_grad).abs() < 1e-10,
            "Adjoint gradient {} does not match parameter shift {}",
            adjoint_grad,
            param_shift_grad
        );
    }

    #[test]
    fn test_photonic_mzi_mesh_compilation() {
        // Compile a 50:50 directional coupler 2x2 matrix
        let coupler = PhotonicBridge::directional_coupler_50_50();
        let mesh_res = PhotonicBridge::compile_unitary_to_mzi_mesh(&coupler);
        assert!(mesh_res.is_ok(), "MZI mesh compilation should succeed");

        // Verify thermo-optic voltage calculation for pi phase shift with 15 mW P_pi and 50 ohm heater
        let voltage = PhotonicBridge::phase_to_heater_voltage(PI, 15.0, 50.0);
        // P = 15 mW = 0.015 W. V = sqrt(P * R) = sqrt(0.015 * 50) = sqrt(0.75) ~= 0.866 V
        let expected_v = (0.015 * 50.0_f64).sqrt();
        assert!((voltage - expected_v).abs() < 1e-6);
    }
}
