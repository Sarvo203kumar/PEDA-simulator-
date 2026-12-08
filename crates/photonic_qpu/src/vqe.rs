//! Variational Quantum Eigensolver (VQE) for Photonic Quantum Processors.
//! Implements on-chip parameterized MZI circuit optimization using the exact Quantum Parameter-Shift Rule.
//! Optimizes a molecular Hamiltonian (e.g. H2 ground state) via optical gradient descent.

use std::f64::consts::PI;
use crate::complex::Complex;
use crate::fock::FockState;
use crate::gates::PhotonicGate;
use crate::circuit::PhotonicCircuit;
use crate::simulator::QuantumSimulator;

/// 1-Qubit Hamiltonian in Pauli basis: H = c_0*I + c_x*X + c_z*Z
#[derive(Clone, Debug)]
pub struct MolecularHamiltonian {
    pub c0: f64,
    pub cx: f64,
    pub cz: f64,
}

impl MolecularHamiltonian {
    /// Creates an H2 molecular Hamiltonian at equilibrium bond distance (0.741 Å, STO-3G)
    pub fn h2_equilibrium() -> Self {
        Self {
            c0: -0.20,
            cz: -0.80,
            cx: -0.40,
        }
    }

    /// Computes the exact theoretical ground state energy via matrix diagonalization
    pub fn exact_ground_state_energy(&self) -> f64 {
        self.c0 - (self.cx * self.cx + self.cz * self.cz).sqrt()
    }
}

#[derive(Clone, Debug)]
pub struct VqeIteration {
    pub step: usize,
    pub theta_rad: f64,
    pub energy: f64,
    pub gradient: f64,
}

#[derive(Clone, Debug)]
pub struct VqeResult {
    pub optimal_theta: f64,
    pub minimum_energy: f64,
    pub exact_energy: f64,
    pub error_hartree: f64,
    pub history: Vec<VqeIteration>,
}

pub struct PhotonicVqeEngine;

impl PhotonicVqeEngine {
    /// Evaluates <H> = <psi(theta) | H | psi(theta)> on the photonic circuit
    pub fn evaluate_energy(hamiltonian: &MolecularHamiltonian, theta: f64) -> f64 {
        // Parameterized dual-rail optical rotation Ry(theta) implemented via calibrated MZI mesh
        let mut circuit = PhotonicCircuit::new(2);
        circuit.add(PhotonicGate::QubitRy { qubit: 0, theta });

        let u = circuit.compile_unitary();
        let in_state = FockState::new(vec![1, 0]); // Single photon in mode 0 (|0>_L)
        let sim = QuantumSimulator::simulate(&u, &in_state);

        // State vector amplitudes: c0 * |1, 0> + c1 * |0, 1>
        let amp0 = sim.amplitudes.get(&FockState::new(vec![1, 0])).cloned().unwrap_or(Complex::ZERO);
        let amp1 = sim.amplitudes.get(&FockState::new(vec![0, 1])).cloned().unwrap_or(Complex::ZERO);

        // Expectation values:
        // <Z> = |amp0|^2 - |amp1|^2
        let exp_z = amp0.norm_sqr() - amp1.norm_sqr();
        // <X> = 2 * Re(amp0^* * amp1)
        let exp_x = 2.0 * (amp0.conj() * amp1).re;

        hamiltonian.c0 + hamiltonian.cz * exp_z + hamiltonian.cx * exp_x
    }

    /// Computes the exact quantum gradient using the Parameter-Shift Rule:
    /// d<H>/d(theta) = (<H>(theta + pi/2) - <H>(theta - pi/2)) / 2
    pub fn parameter_shift_gradient(hamiltonian: &MolecularHamiltonian, theta: f64) -> f64 {
        let shift = PI / 2.0;
        let e_plus = Self::evaluate_energy(hamiltonian, theta + shift);
        let e_minus = Self::evaluate_energy(hamiltonian, theta - shift);
        (e_plus - e_minus) / 2.0
    }

    /// Executes on-chip VQE gradient descent to find the molecular ground state
    pub fn optimize(
        hamiltonian: &MolecularHamiltonian,
        initial_theta: f64,
        max_steps: usize,
        learning_rate: f64,
    ) -> VqeResult {
        let mut theta = initial_theta;
        let mut history = Vec::new();

        for step in 0..max_steps {
            let energy = Self::evaluate_energy(hamiltonian, theta);
            let grad = Self::parameter_shift_gradient(hamiltonian, theta);

            history.push(VqeIteration {
                step,
                theta_rad: theta,
                energy,
                gradient: grad,
            });

            theta -= learning_rate * grad;
        }

        let final_energy = Self::evaluate_energy(hamiltonian, theta);
        let exact = hamiltonian.exact_ground_state_energy();

        VqeResult {
            optimal_theta: theta,
            minimum_energy: final_energy,
            exact_energy: exact,
            error_hartree: (final_energy - exact).abs(),
            history,
        }
    }
}
