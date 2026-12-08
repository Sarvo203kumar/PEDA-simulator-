//! Quantum Circuit Definition, Execution, and Measurement Pipeline.

use crate::differentiation::AdjointJacobian;
use crate::gates::Gate;
use crate::observables::Observable;
use crate::statevector::AlignedStateVector;

/// Complete Quantum Circuit specification for simulation and differentiation.
#[derive(Clone, Debug)]
pub struct QuantumCircuit {
    pub num_qubits: usize,
    pub operations: Vec<Gate>,
}

impl QuantumCircuit {
    pub fn new(num_qubits: usize) -> Self {
        Self {
            num_qubits,
            operations: Vec::new(),
        }
    }

    /// Appends a gate operation to the circuit queue.
    pub fn add_gate(&mut self, gate: Gate) {
        self.operations.push(gate);
    }

    /// Simulates the circuit forward from ground state |0...0>.
    pub fn execute(&self) -> AlignedStateVector {
        let mut sv = AlignedStateVector::new(self.num_qubits);
        for op in &self.operations {
            op.apply(&mut sv);
        }
        sv
    }

    /// Simulates the circuit and evaluates the expectation value of an observable: <M>.
    pub fn expval(&self, observable: &Observable) -> f64 {
        let sv = self.execute();
        observable.expval(&sv)
    }

    /// Simulates the circuit and evaluates the variance of an observable: Var(M).
    pub fn variance(&self, observable: &Observable) -> f64 {
        let sv = self.execute();
        observable.variance(&sv)
    }

    /// Computes analytical gradients d<M>/d(theta_k) via the Adjoint Jacobian method.
    pub fn compute_gradients(&self, observable: &Observable) -> Vec<f64> {
        let initial_state = AlignedStateVector::new(self.num_qubits);
        AdjointJacobian::compute_gradient(&self.operations, observable, &initial_state)
    }
}
