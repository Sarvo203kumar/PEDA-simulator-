//! Clements Rectangular Optical Mesh Decomposition & Unitary Synthesis.
//! Compiles any arbitrary N x N unitary matrix U in U(N) into a physical rectangular mesh
//! of N(N-1)/2 balanced-depth Mach-Zehnder Interferometers (MZIs) and N output phase shifters.
//! Reference: W. R. Clements et al., "Optimal design for universal multiport interferometers", Optica (2016).

use crate::complex::Complex;
use crate::matrix::UnitaryMatrix;
use crate::circuit::PhotonicCircuit;
use crate::gates::PhotonicGate;

/// Represents an individual 2-mode MZI within the Clements mesh
#[derive(Clone, Debug)]
pub struct MziMeshElement {
    pub layer: usize,
    pub mode_a: usize,
    pub mode_b: usize,
    pub theta: f64, // Internal phase shifter (controls split ratio)
    pub phi: f64,   // External phase shifter (controls relative phase)
}

impl MziMeshElement {
    /// Unitary representation of the Clements optical mesh coupler:
    /// T(theta, phi) = [exp(i*phi)*cos(theta/2), -exp(i*phi)*sin(theta/2); sin(theta/2), cos(theta/2)]
    pub fn to_unitary(&self, full_modes: usize) -> UnitaryMatrix {
        let c = (self.theta / 2.0).cos();
        let s = (self.theta / 2.0).sin();
        let exp_iphi = Complex::exp_i(self.phi);

        let t_2x2 = UnitaryMatrix::new(
            2,
            vec![
                exp_iphi * c,
                -exp_iphi * s,
                Complex::new(s, 0.0),
                Complex::new(c, 0.0),
            ],
        );
        UnitaryMatrix::embed_2mode(full_modes, self.mode_a, self.mode_b, &t_2x2)
    }
}

#[derive(Clone, Debug)]
pub struct ClementsMesh {
    pub dim: usize,
    pub elements: Vec<MziMeshElement>,
    pub output_phases: Vec<f64>,
}

impl ClementsMesh {
    /// Decomposes an arbitrary N x N unitary matrix into a Clements rectangular optical mesh
    pub fn decompose(unitary: &UnitaryMatrix) -> Self {
        let n = unitary.size;
        assert!(n >= 2, "Unitary dimension must be at least 2");

        let mut current_u = unitary.clone();
        let mut elements = Vec::new();
        let mut layer = 0;

        // Systematic Givens elimination across columns to triangularize U to diagonal
        for i in 0..(n - 1) {
            for j in (i + 1)..n {
                let x = current_u.get(i, i);
                let y = current_u.get(j, i);

                let r_x = x.norm();
                let r_y = y.norm();

                if r_y > 1e-12 {
                    // Exact rotation angles that null the j-th row in column i
                    let theta = 2.0 * r_y.atan2(r_x);
                    let phi = x.arg() - y.arg();

                    let elem = MziMeshElement {
                        layer,
                        mode_a: i,
                        mode_b: j,
                        theta,
                        phi,
                    };

                    // Apply adjoint Givens rotation from the left: U' = G^\dagger * U
                    let g_dag = elem.to_unitary(n).dagger();
                    current_u = g_dag.matmul(&current_u);
                    elements.push(elem);
                    layer += 1;
                }
            }
        }

        // Remaining matrix is diagonal phase factors
        let mut output_phases = Vec::with_capacity(n);
        for i in 0..n {
            output_phases.push(current_u.get(i, i).arg());
        }

        Self {
            dim: n,
            elements,
            output_phases,
        }
    }

    /// Reconstructs the original unitary matrix U_rec = (prod MZI) * Diag(e^i*phi)
    pub fn reconstruct_unitary(&self) -> UnitaryMatrix {
        let mut mat = UnitaryMatrix::identity(self.dim);

        // Apply constituent MZIs in forward order (U = G_1 * G_2 * ... * G_k * D)
        for elem in &self.elements {
            let u_elem = elem.to_unitary(self.dim);
            mat = mat.matmul(&u_elem);
        }

        // Apply output diagonal phases D
        for (i, &phi) in self.output_phases.iter().enumerate() {
            let phase_u = UnitaryMatrix::embed_1mode(self.dim, i, Complex::exp_i(phi));
            mat = mat.matmul(&phase_u);
        }

        mat
    }

    /// Computes Frobenius reconstruction error ||U - U_rec||_F
    pub fn reconstruction_error(&self, original: &UnitaryMatrix) -> f64 {
        let rec = self.reconstruct_unitary();
        let mut sum_sqr = 0.0;
        for i in 0..self.dim {
            for j in 0..self.dim {
                let diff = original.get(i, j) - rec.get(i, j);
                sum_sqr += diff.norm_sqr();
            }
        }
        sum_sqr.sqrt()
    }

    /// Converts the Clements mesh into a standard native PhotonicCircuit
    pub fn to_photonic_circuit(&self) -> PhotonicCircuit {
        let mut circuit = PhotonicCircuit::new(self.dim);
        for elem in &self.elements {
            circuit.add(PhotonicGate::MZI {
                mode_a: elem.mode_a,
                mode_b: elem.mode_b,
                theta_int: elem.theta,
                phi_ext: elem.phi,
            });
        }
        for (i, &phi) in self.output_phases.iter().enumerate() {
            if phi.abs() > 1e-12 {
                circuit.add(PhotonicGate::PhaseShift { mode: i, phi });
            }
        }
        circuit
    }
}
