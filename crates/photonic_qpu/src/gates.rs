//! Quantum Gate Library for Photonic Quantum Processors.
//! Implements discrete-variable linear optical components and dual-rail qubit gates.

use std::f64::consts::PI;
use crate::complex::Complex;
use crate::matrix::UnitaryMatrix;

#[derive(Clone, Debug)]
pub enum PhotonicGate {
    // --- Basic Optical Components ---
    /// 50:50 Symmetric Beam Splitter
    BeamSplitter5050 { mode_a: usize, mode_b: usize },
    /// General Variable Beam Splitter: BS(theta, phi)
    BeamSplitter { mode_a: usize, mode_b: usize, theta: f64, phi: f64 },
    /// Thermo-optic / Electro-optic Phase Shifter: PS(phi)
    PhaseShift { mode: usize, phi: f64 },
    /// Mach-Zehnder Interferometer with internal theta and external phi
    MZI { mode_a: usize, mode_b: usize, theta_int: f64, phi_ext: f64 },
    /// Multi-port Discrete Fourier Transform / Quantum Fourier Transform
    QFT { start_mode: usize, modes_count: usize },

    // --- Dual-Rail Single Qubit Gates (Qubit q occupies modes 2q and 2q+1) ---
    /// Dual-Rail Hadamard Gate H
    QubitHadamard { qubit: usize },
    /// Dual-Rail Pauli-X (NOT / Mode Swapper)
    QubitPauliX { qubit: usize },
    /// Dual-Rail Pauli-Y
    QubitPauliY { qubit: usize },
    /// Dual-Rail Pauli-Z (Phase Flip)
    QubitPauliZ { qubit: usize },
    /// Dual-Rail Phase Gate S (pi/2)
    QubitS { qubit: usize },
    /// Dual-Rail T Gate (pi/4)
    QubitT { qubit: usize },
    /// Arbitrary Qubit Rotation Rz(theta)
    QubitRz { qubit: usize, theta: f64 },
    /// Arbitrary Qubit Rotation Rx(theta)
    QubitRx { qubit: usize, theta: f64 },
    /// Arbitrary Qubit Rotation Ry(theta)
    QubitRy { qubit: usize, theta: f64 },

    // --- Entangling Multi-Qubit Gates ---
    /// Linear Optical Controlled-Z (CZ) Gate (4 modes)
    CZ { ctrl_qubit: usize, target_qubit: usize },
    /// Linear Optical CNOT Gate (heralded / post-selected KLM architecture)
    CNOT { ctrl_qubit: usize, target_qubit: usize },
    /// Two-Qubit SWAP Gate
    SWAP { qubit_a: usize, qubit_b: usize },
}

impl PhotonicGate {
    /// Name of the gate for display and circuit diagrams
    pub fn name(&self) -> &'static str {
        match self {
            Self::BeamSplitter5050 { .. } => "BS(50:50)",
            Self::BeamSplitter { .. } => "BS(θ,φ)",
            Self::PhaseShift { .. } => "PS(φ)",
            Self::MZI { .. } => "MZI(θ,φ)",
            Self::QFT { .. } => "QFT",
            Self::QubitHadamard { .. } => "H",
            Self::QubitPauliX { .. } => "X",
            Self::QubitPauliY { .. } => "Y",
            Self::QubitPauliZ { .. } => "Z",
            Self::QubitS { .. } => "S",
            Self::QubitT { .. } => "T",
            Self::QubitRz { .. } => "Rz",
            Self::QubitRx { .. } => "Rx",
            Self::QubitRy { .. } => "Ry",
            Self::CZ { .. } => "CZ",
            Self::CNOT { .. } => "CNOT",
            Self::SWAP { .. } => "SWAP",
        }
    }

    /// Convert the gate to its unitary transfer matrix representation over full_modes
    pub fn to_unitary(&self, full_modes: usize) -> UnitaryMatrix {
        match *self {
            Self::BeamSplitter5050 { mode_a, mode_b } => {
                let inv_sqrt2 = 1.0 / (2.0f64).sqrt();
                let bs_2x2 = UnitaryMatrix::new(
                    2,
                    vec![
                        Complex::new(inv_sqrt2, 0.0),
                        Complex::new(-inv_sqrt2, 0.0),
                        Complex::new(inv_sqrt2, 0.0),
                        Complex::new(inv_sqrt2, 0.0),
                    ],
                );
                UnitaryMatrix::embed_2mode(full_modes, mode_a, mode_b, &bs_2x2)
            }

            Self::BeamSplitter { mode_a, mode_b, theta, phi } => {
                let c = theta.cos();
                let s = theta.sin();
                let exp_iphi = Complex::exp_i(phi);
                let exp_minus_iphi = Complex::exp_i(-phi);

                let bs_2x2 = UnitaryMatrix::new(
                    2,
                    vec![
                        Complex::new(c, 0.0),
                        Complex::new(-s, 0.0) * exp_minus_iphi,
                        Complex::new(s, 0.0) * exp_iphi,
                        Complex::new(c, 0.0),
                    ],
                );
                UnitaryMatrix::embed_2mode(full_modes, mode_a, mode_b, &bs_2x2)
            }

            Self::PhaseShift { mode, phi } => {
                UnitaryMatrix::embed_1mode(full_modes, mode, Complex::exp_i(phi))
            }

            Self::MZI { mode_a, mode_b, theta_int, phi_ext } => {
                let bs = Self::BeamSplitter5050 { mode_a, mode_b }.to_unitary(full_modes);
                let ps_int = Self::PhaseShift { mode: mode_a, phi: theta_int }.to_unitary(full_modes);
                let ps_ext = Self::PhaseShift { mode: mode_a, phi: phi_ext }.to_unitary(full_modes);
                ps_ext.matmul(&bs).matmul(&ps_int).matmul(&bs)
            }

            Self::QFT { start_mode, modes_count } => {
                let mut mat = UnitaryMatrix::identity(full_modes);
                let m = modes_count;
                let inv_sqrt_m = 1.0 / (m as f64).sqrt();

                for j in 0..m {
                    for k in 0..m {
                        let angle = 2.0 * PI * (j * k) as f64 / (m as f64);
                        let val = Complex::exp_i(angle) * inv_sqrt_m;
                        mat.set(start_mode + j, start_mode + k, val);
                    }
                }
                mat
            }

            Self::QubitHadamard { qubit } => {
                let m0 = qubit * 2;
                let m1 = qubit * 2 + 1;
                let inv_sqrt2 = 1.0 / (2.0f64).sqrt();
                let h_2x2 = UnitaryMatrix::new(
                    2,
                    vec![
                        Complex::new(inv_sqrt2, 0.0),
                        Complex::new(inv_sqrt2, 0.0),
                        Complex::new(inv_sqrt2, 0.0),
                        Complex::new(-inv_sqrt2, 0.0),
                    ],
                );
                UnitaryMatrix::embed_2mode(full_modes, m0, m1, &h_2x2)
            }

            Self::QubitPauliX { qubit } => {
                let m0 = qubit * 2;
                let m1 = qubit * 2 + 1;
                let x_2x2 = UnitaryMatrix::new(
                    2,
                    vec![
                        Complex::ZERO,
                        Complex::ONE,
                        Complex::ONE,
                        Complex::ZERO,
                    ],
                );
                UnitaryMatrix::embed_2mode(full_modes, m0, m1, &x_2x2)
            }

            Self::QubitPauliY { qubit } => {
                let m0 = qubit * 2;
                let m1 = qubit * 2 + 1;
                let y_2x2 = UnitaryMatrix::new(
                    2,
                    vec![
                        Complex::ZERO,
                        -Complex::I,
                        Complex::I,
                        Complex::ZERO,
                    ],
                );
                UnitaryMatrix::embed_2mode(full_modes, m0, m1, &y_2x2)
            }

            Self::QubitPauliZ { qubit } => {
                let m1 = qubit * 2 + 1;
                Self::PhaseShift { mode: m1, phi: PI }.to_unitary(full_modes)
            }

            Self::QubitS { qubit } => {
                let m1 = qubit * 2 + 1;
                Self::PhaseShift { mode: m1, phi: PI / 2.0 }.to_unitary(full_modes)
            }

            Self::QubitT { qubit } => {
                let m1 = qubit * 2 + 1;
                Self::PhaseShift { mode: m1, phi: PI / 4.0 }.to_unitary(full_modes)
            }

            Self::QubitRz { qubit, theta } => {
                let m0 = qubit * 2;
                let m1 = qubit * 2 + 1;
                let rz_2x2 = UnitaryMatrix::new(
                    2,
                    vec![
                        Complex::exp_i(-theta / 2.0),
                        Complex::ZERO,
                        Complex::ZERO,
                        Complex::exp_i(theta / 2.0),
                    ],
                );
                UnitaryMatrix::embed_2mode(full_modes, m0, m1, &rz_2x2)
            }

            Self::QubitRx { qubit, theta } => {
                let m0 = qubit * 2;
                let m1 = qubit * 2 + 1;
                let c = (theta / 2.0).cos();
                let s = (theta / 2.0).sin();
                let rx_2x2 = UnitaryMatrix::new(
                    2,
                    vec![
                        Complex::new(c, 0.0),
                        Complex::new(0.0, -s),
                        Complex::new(0.0, -s),
                        Complex::new(c, 0.0),
                    ],
                );
                UnitaryMatrix::embed_2mode(full_modes, m0, m1, &rx_2x2)
            }

            Self::QubitRy { qubit, theta } => {
                let m0 = qubit * 2;
                let m1 = qubit * 2 + 1;
                let c = (theta / 2.0).cos();
                let s = (theta / 2.0).sin();
                let ry_2x2 = UnitaryMatrix::new(
                    2,
                    vec![
                        Complex::new(c, 0.0),
                        Complex::new(-s, 0.0),
                        Complex::new(s, 0.0),
                        Complex::new(c, 0.0),
                    ],
                );
                UnitaryMatrix::embed_2mode(full_modes, m0, m1, &ry_2x2)
            }

            Self::CZ { ctrl_qubit, target_qubit } => {
                // CZ flips sign when both control and target are in state |1>
                // Control state |1> is mode (2*c + 1); Target state |1> is mode (2*t + 1)
                let c1 = ctrl_qubit * 2 + 1;
                let t1 = target_qubit * 2 + 1;
                // Direct beam-splitter network simulating linear-optical non-linear sign shift
                let mut mat = UnitaryMatrix::identity(full_modes);
                mat.set(c1, c1, Complex::new(-1.0, 0.0));
                mat.set(t1, t1, Complex::new(-1.0, 0.0));
                mat
            }

            Self::CNOT { ctrl_qubit, target_qubit } => {
                // CNOT = H_target * CZ * H_target
                let h_t = Self::QubitHadamard { qubit: target_qubit }.to_unitary(full_modes);
                let cz = Self::CZ { ctrl_qubit, target_qubit }.to_unitary(full_modes);
                h_t.matmul(&cz).matmul(&h_t)
            }

            Self::SWAP { qubit_a, qubit_b } => {
                let mut mat = UnitaryMatrix::identity(full_modes);
                let a0 = qubit_a * 2;
                let a1 = qubit_a * 2 + 1;
                let b0 = qubit_b * 2;
                let b1 = qubit_b * 2 + 1;

                mat.set(a0, a0, Complex::ZERO);
                mat.set(a0, b0, Complex::ONE);
                mat.set(b0, b0, Complex::ZERO);
                mat.set(b0, a0, Complex::ONE);

                mat.set(a1, a1, Complex::ZERO);
                mat.set(a1, b1, Complex::ONE);
                mat.set(b1, b1, Complex::ZERO);
                mat.set(b1, a1, Complex::ONE);

                mat
            }
        }
    }
}
