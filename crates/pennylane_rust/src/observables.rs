//! Quantum Observables, Measurements, Expectation Values, and Variances.

use crate::gates::*;
use crate::statevector::AlignedStateVector;
use diff_photonic_core::Complex;

#[derive(Clone, Debug, PartialEq)]
pub enum Observable {
    PauliX { wire: usize },
    PauliY { wire: usize },
    PauliZ { wire: usize },
    Identity { wire: usize },
    TensorProduct(Vec<Observable>),
    Hamiltonian {
        coeffs: Vec<f64>,
        terms: Vec<Observable>,
    },
}

impl Observable {
    /// Applies the observable operator to a copy of the state vector: |out> = O |psi>.
    pub fn apply_to_state(&self, sv: &AlignedStateVector) -> AlignedStateVector {
        match self {
            Observable::PauliX { wire } => {
                let mut out = sv.clone();
                apply_pauli_x(&mut out, *wire);
                out
            }
            Observable::PauliY { wire } => {
                let mut out = sv.clone();
                apply_pauli_y(&mut out, *wire);
                out
            }
            Observable::PauliZ { wire } => {
                let mut out = sv.clone();
                apply_pauli_z(&mut out, *wire);
                out
            }
            Observable::Identity { .. } => sv.clone(),
            Observable::TensorProduct(factors) => {
                let mut out = sv.clone();
                for factor in factors {
                    out = factor.apply_to_state(&out);
                }
                out
            }
            Observable::Hamiltonian { coeffs, terms } => {
                let mut out = AlignedStateVector::new(sv.num_qubits());
                out.as_mut_slice().fill(Complex::ZERO);
                for (coeff, term) in coeffs.iter().zip(terms.iter()) {
                    let term_state = term.apply_to_state(sv);
                    let term_slice = term_state.as_slice();
                    let out_slice = out.as_mut_slice();
                    let c = *coeff;
                    for i in 0..sv.len() {
                        out_slice[i] += term_slice[i] * c;
                    }
                }
                out
            }
        }
    }

    /// Evaluates the expectation value <psi | O | psi>.
    pub fn expval(&self, sv: &AlignedStateVector) -> f64 {
        match self {
            Observable::PauliZ { wire } => {
                let bit_mask = 1usize << wire;
                let data = sv.as_slice();
                let mut exp = 0.0;
                for (k, c) in data.iter().enumerate() {
                    let prob = c.norm_sqr();
                    if (k & bit_mask) == 0 {
                        exp += prob;
                    } else {
                        exp -= prob;
                    }
                }
                exp
            }
            _ => {
                let applied = self.apply_to_state(sv);
                sv.inner_product(&applied).re
            }
        }
    }

    /// Evaluates the variance: Var(O) = <O^2> - <O>^2.
    pub fn variance(&self, sv: &AlignedStateVector) -> f64 {
        match self {
            // Pauli operators satisfy P^2 = I, so <P^2> = 1
            Observable::PauliX { .. } | Observable::PauliY { .. } | Observable::PauliZ { .. } => {
                let exp = self.expval(sv);
                1.0 - exp * exp
            }
            Observable::Identity { .. } => 0.0,
            _ => {
                let applied = self.apply_to_state(sv);
                let applied_sq = self.apply_to_state(&applied);
                let exp_sq = sv.inner_product(&applied_sq).re;
                let exp = sv.inner_product(&applied).re;
                exp_sq - exp * exp
            }
        }
    }
}
