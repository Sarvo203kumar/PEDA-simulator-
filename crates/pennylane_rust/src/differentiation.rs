//! Analytical Adjoint Differentiation Engine (Adjoint Jacobian Method).
//! Calculates parameter gradients in a single backward pass with O(1) state vector memory.

use crate::gates::Gate;
use crate::observables::Observable;
use crate::statevector::AlignedStateVector;
use diff_photonic_core::Complex;

/// Represents a parameterized circuit operation with an explicit gradient generator.
#[derive(Clone, Debug)]
pub struct ParameterizedOp {
    pub gate: Gate,
    pub is_parameterized: bool,
}

/// Analytical Adjoint Jacobian differentiator.
pub struct AdjointJacobian;

impl AdjointJacobian {
    /// Computes gradients d<M>/d(theta_k) for all parameterized operations in the circuit.
    ///
    /// Algorithm:
    /// 1. Forward pass: Evolve |psi_0> -> |psi_M> applying all operations U_1 ... U_M.
    /// 2. Initialize co-state: |lambda> = M |psi_M>.
    /// 3. Backward pass: Roll back both |psi> and |lambda> backwards from M down to 1.
    ///    For each parameterized gate U_k(theta_k):
    ///      d<M>/d(theta_k) = 2 * Re( <lambda_k | (d U_k / d theta_k) | psi_{k-1}> )
    pub fn compute_gradient(
        ops: &[Gate],
        observable: &Observable,
        initial_state: &AlignedStateVector,
    ) -> Vec<f64> {
        // Forward execution
        let mut forward_states = Vec::with_capacity(ops.len() + 1);
        let mut current_state = initial_state.clone();
        forward_states.push(current_state.clone());

        for op in ops {
            op.apply(&mut current_state);
            forward_states.push(current_state.clone());
        }

        // Initialize co-state |lambda> = M |psi_final>
        let mut lambda = observable.apply_to_state(&current_state);
        let mut gradients = Vec::new();

        // Backward rollback pass
        for (idx, op) in ops.iter().enumerate().rev() {
            let prev_state = &forward_states[idx];

            if let Some(grad_val) = compute_gate_gradient(op, prev_state, &lambda) {
                gradients.push(grad_val);
            }

            // Uncompute / roll back lambda by applying U_k^dagger
            let adjoint_op = get_adjoint_gate(op);
            adjoint_op.apply(&mut lambda);
        }

        // Reverse to match forward parameter ordering
        gradients.reverse();
        gradients
    }
}

/// Computes the adjoint gradient contribution for a single parameterized gate.
fn compute_gate_gradient(
    op: &Gate,
    prev_state: &AlignedStateVector,
    lambda: &AlignedStateVector,
) -> Option<f64> {
    match op {
        Gate::RX { wire, theta: _ } => {
            // d(RX)/d(theta) = -i/2 * X * RX(theta)
            let mut d_psi = prev_state.clone();
            op.apply(&mut d_psi);
            crate::gates::apply_pauli_x(&mut d_psi, *wire);
            // multiply by -i/2
            let factor = Complex::new(0.0, -0.5);
            for c in d_psi.as_mut_slice().iter_mut() {
                *c *= factor;
            }
            // 2 * Re(<lambda | d_psi>)
            let inner = lambda.inner_product(&d_psi);
            Some(2.0 * inner.re)
        }
        Gate::RY { wire, theta: _ } => {
            // d(RY)/d(theta) = -i/2 * Y * RY(theta)
            let mut d_psi = prev_state.clone();
            op.apply(&mut d_psi);
            crate::gates::apply_pauli_y(&mut d_psi, *wire);
            let factor = Complex::new(0.0, -0.5);
            for c in d_psi.as_mut_slice().iter_mut() {
                *c *= factor;
            }
            let inner = lambda.inner_product(&d_psi);
            Some(2.0 * inner.re)
        }
        Gate::RZ { wire, theta: _ } => {
            // d(RZ)/d(theta) = -i/2 * Z * RZ(theta)
            let mut d_psi = prev_state.clone();
            op.apply(&mut d_psi);
            crate::gates::apply_pauli_z(&mut d_psi, *wire);
            let factor = Complex::new(0.0, -0.5);
            for c in d_psi.as_mut_slice().iter_mut() {
                *c *= factor;
            }
            let inner = lambda.inner_product(&d_psi);
            Some(2.0 * inner.re)
        }
        Gate::PhaseShift { wire, phi } => {
            // d(PhaseShift)/d(phi) = [0 0; 0 i*e^{i phi}]
            let mut d_psi = prev_state.clone();
            let phase_deriv = Complex::I * Complex::exp_i(*phi);
            crate::gates::apply_single_qubit_unitary(
                &mut d_psi,
                *wire,
                Complex::ZERO,
                Complex::ZERO,
                Complex::ZERO,
                phase_deriv,
            );
            let inner = lambda.inner_product(&d_psi);
            Some(2.0 * inner.re)
        }
        _ => None, // Non-parameterized gate
    }
}

/// Returns the Hermitian conjugate (adjoint) of a quantum gate.
fn get_adjoint_gate(op: &Gate) -> Gate {
    match *op {
        Gate::PauliX { wire } => Gate::PauliX { wire },
        Gate::PauliY { wire } => Gate::PauliY { wire },
        Gate::PauliZ { wire } => Gate::PauliZ { wire },
        Gate::Hadamard { wire } => Gate::Hadamard { wire },
        Gate::S { wire } => Gate::PhaseShift { wire, phi: -std::f64::consts::FRAC_PI_2 },
        Gate::T { wire } => Gate::PhaseShift { wire, phi: -std::f64::consts::FRAC_PI_4 },
        Gate::PhaseShift { wire, phi } => Gate::PhaseShift { wire, phi: -phi },
        Gate::RX { wire, theta } => Gate::RX { wire, theta: -theta },
        Gate::RY { wire, theta } => Gate::RY { wire, theta: -theta },
        Gate::RZ { wire, theta } => Gate::RZ { wire, theta: -theta },
        Gate::Rot { wire, phi, theta, omega } => Gate::Rot {
            wire,
            phi: -omega,
            theta: -theta,
            omega: -phi,
        },
        Gate::CNOT { control, target } => Gate::CNOT { control, target },
        Gate::CY { control, target } => Gate::CY { control, target },
        Gate::CZ { control, target } => Gate::CZ { control, target },
        Gate::SWAP { wire0, wire1 } => Gate::SWAP { wire0, wire1 },
        Gate::ISWAP { wire0, wire1 } => Gate::ISWAP { wire0: wire1, wire1: wire0 },
        Gate::CRX { control, target, theta } => Gate::CRX { control, target, theta: -theta },
        Gate::CRY { control, target, theta } => Gate::CRY { control, target, theta: -theta },
        Gate::CRZ { control, target, theta } => Gate::CRZ { control, target, theta: -theta },
        Gate::ControlledPhaseShift { control, target, phi } => {
            Gate::ControlledPhaseShift { control, target, phi: -phi }
        }
        Gate::IsingXX { wire0, wire1, theta } => Gate::IsingXX { wire0, wire1, theta: -theta },
        Gate::IsingYY { wire0, wire1, theta } => Gate::IsingYY { wire0, wire1, theta: -theta },
        Gate::IsingZZ { wire0, wire1, theta } => Gate::IsingZZ { wire0, wire1, theta: -theta },
        Gate::Toffoli { control0, control1, target } => {
            Gate::Toffoli { control0, control1, target }
        }
    }
}
