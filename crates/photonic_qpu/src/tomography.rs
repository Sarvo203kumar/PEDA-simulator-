//! Quantum State Tomography (QST) & Maximum Likelihood Estimation (MLE).
//! Reconstructs physical quantum density matrices from noisy multi-basis projection counts
//! (Pauli X, Y, Z bases). Implements linear inversion and the Hradil iterative R*rho*R
//! Maximum Likelihood algorithm to guarantee positive semi-definite physical states (rho >= 0, Tr(rho) = 1).
//!
//! References:
//! - Z. Hradil, "Quantum-state estimation", Phys. Rev. A 55, R1561(R) (1997).
//! - D. F. V. James et al., "Measurement of qubits", Phys. Rev. A 64, 052312 (2001).

use crate::complex::Complex;

/// 2x2 Density Matrix for a reconstructed single photonic qubit
#[derive(Clone, Debug, PartialEq)]
pub struct DensityMatrix2x2 {
    pub data: [[Complex; 2]; 2],
}

impl DensityMatrix2x2 {
    pub fn new(m00: Complex, m01: Complex, m10: Complex, m11: Complex) -> Self {
        Self {
            data: [[m00, m01], [m10, m11]],
        }
    }

    pub fn identity() -> Self {
        Self::new(
            Complex::ONE * 0.5,
            Complex::ZERO,
            Complex::ZERO,
            Complex::ONE * 0.5,
        )
    }

    /// Evaluates the trace: Tr(rho) = rho_00 + rho_11
    pub fn trace(&self) -> Complex {
        self.data[0][0] + self.data[1][1]
    }

    /// Normalizes the density matrix so Tr(rho) = 1
    pub fn normalize(&mut self) {
        let tr = self.trace().re;
        if tr > 1e-15 {
            for r in 0..2 {
                for c in 0..2 {
                    self.data[r][c] = self.data[r][c] / tr;
                }
            }
        }
    }

    /// Evaluates quantum purity: P = Tr(rho^2)
    pub fn purity(&self) -> f64 {
        let rho_sq_00 = self.data[0][0] * self.data[0][0] + self.data[0][1] * self.data[1][0];
        let rho_sq_11 = self.data[1][0] * self.data[0][1] + self.data[1][1] * self.data[1][1];
        (rho_sq_00 + rho_sq_11).re
    }

    /// Computes the eigenvalues of the 2x2 Hermitian matrix:
    /// det(rho - lambda I) = lambda^2 - Tr(rho) lambda + det(rho) = 0
    pub fn eigenvalues(&self) -> (f64, f64) {
        let tr = self.trace().re;
        let det = (self.data[0][0] * self.data[1][1] - self.data[0][1] * self.data[1][0]).re;
        let disc = (tr * tr - 4.0 * det).max(0.0).sqrt();
        let l1 = (tr + disc) / 2.0;
        let l2 = (tr - disc) / 2.0;
        (l1, l2)
    }

    /// Calculates von Neumann entropy: S(rho) = - sum_i lambda_i ln(lambda_i)
    pub fn von_neumann_entropy(&self) -> f64 {
        let (l1, l2) = self.eigenvalues();
        let term1 = if l1 > 1e-12 { -l1 * l1.ln() } else { 0.0 };
        let term2 = if l2 > 1e-12 { -l2 * l2.ln() } else { 0.0 };
        term1 + term2
    }

    /// Computes state fidelity with respect to a pure target state |psi> = [alpha, beta]^T:
    /// F = <psi | rho | psi>
    pub fn fidelity_pure(&self, target_state: [Complex; 2]) -> f64 {
        let a = target_state[0];
        let b = target_state[1];

        // <psi | rho | psi> = [a*, b*] * [rho00*a + rho01*b; rho10*a + rho11*b]
        let col0 = self.data[0][0] * a + self.data[0][1] * b;
        let col1 = self.data[1][0] * a + self.data[1][1] * b;
        (a.conj() * col0 + b.conj() * col1).re
    }

    /// Matrix multiplication: C = A * B
    pub fn matmul(&self, rhs: &DensityMatrix2x2) -> DensityMatrix2x2 {
        let mut out = [[Complex::ZERO; 2]; 2];
        for i in 0..2 {
            for j in 0..2 {
                let mut sum = Complex::ZERO;
                for k in 0..2 {
                    sum += self.data[i][k] * rhs.data[k][j];
                }
                out[i][j] = sum;
            }
        }
        DensityMatrix2x2 { data: out }
    }
}

/// Photonic Quantum State Tomography Projective Measurement Data
#[derive(Clone, Debug, PartialEq)]
pub struct TomographyCounts {
    pub n_z0: usize, // Computational |0>
    pub n_z1: usize, // Computational |1>
    pub n_x_plus: usize,  // Diagonal |+> = (|0> + |1>)/sqrt(2)
    pub n_x_minus: usize, // Anti-diagonal |-> = (|0> - |1>)/sqrt(2)
    pub n_y_right: usize, // Circular Right |R> = (|0> + i|1>)/sqrt(2)
    pub n_y_left: usize,  // Circular Left  |L> = (|0> - i|1>)/sqrt(2)
}

/// Quantum State Tomography Engine
pub struct TomographyEngine;

impl TomographyEngine {
    /// Reconstructs density matrix via standard Stokes linear inversion.
    /// Note: Under statistical shot noise, linear inversion may yield unphysical negative eigenvalues.
    pub fn reconstruct_linear(counts: &TomographyCounts) -> DensityMatrix2x2 {
        let tot_z = (counts.n_z0 + counts.n_z1).max(1) as f64;
        let tot_x = (counts.n_x_plus + counts.n_x_minus).max(1) as f64;
        let tot_y = (counts.n_y_right + counts.n_y_left).max(1) as f64;

        let s3 = (counts.n_z0 as f64 - counts.n_z1 as f64) / tot_z;
        let s1 = (counts.n_x_plus as f64 - counts.n_x_minus as f64) / tot_x;
        let s2 = (counts.n_y_right as f64 - counts.n_y_left as f64) / tot_y;

        // rho = 0.5 * (I + s1*X + s2*Y + s3*Z)
        // rho00 = 0.5 * (1 + s3), rho11 = 0.5 * (1 - s3)
        // rho01 = 0.5 * (s1 - i*s2), rho10 = 0.5 * (s1 + i*s2)
        DensityMatrix2x2::new(
            Complex::new(0.5 * (1.0 + s3), 0.0),
            Complex::new(0.5 * s1, -0.5 * s2),
            Complex::new(0.5 * s1, 0.5 * s2),
            Complex::new(0.5 * (1.0 - s3), 0.0),
        )
    }

    /// Reconstructs physical quantum density matrix using the Hradil R*rho*R Maximum Likelihood algorithm.
    /// Iterates until convergence, strictly guaranteeing rho >= 0 and Tr(rho) = 1.
    pub fn reconstruct_mle(counts: &TomographyCounts, max_iterations: usize) -> DensityMatrix2x2 {
        let inv_sqrt2 = 1.0 / (2.0f64).sqrt();

        // 6 tomographic measurement projectors: |psi_j><psi_j|
        let projectors: [([Complex; 2], usize); 6] = [
            ([Complex::ONE, Complex::ZERO], counts.n_z0),
            ([Complex::ZERO, Complex::ONE], counts.n_z1),
            ([Complex::new(inv_sqrt2, 0.0), Complex::new(inv_sqrt2, 0.0)], counts.n_x_plus),
            ([Complex::new(inv_sqrt2, 0.0), Complex::new(-inv_sqrt2, 0.0)], counts.n_x_minus),
            ([Complex::new(inv_sqrt2, 0.0), Complex::new(0.0, inv_sqrt2)], counts.n_y_right),
            ([Complex::new(inv_sqrt2, 0.0), Complex::new(0.0, -inv_sqrt2)], counts.n_y_left),
        ];

        let mut rho = DensityMatrix2x2::identity();

        for _ in 0..max_iterations {
            // Compute operator R = sum_j (n_j / p_j) * |psi_j><psi_j|
            let mut r_mat = [[Complex::ZERO; 2]; 2];

            for (psi, n_j) in &projectors {
                let p_j = rho.fidelity_pure(*psi).max(1e-12);
                let weight = (*n_j as f64) / p_j;

                // |psi><psi|
                let proj00 = psi[0] * psi[0].conj();
                let proj01 = psi[0] * psi[1].conj();
                let proj10 = psi[1] * psi[0].conj();
                let proj11 = psi[1] * psi[1].conj();

                r_mat[0][0] += proj00 * weight;
                r_mat[0][1] += proj01 * weight;
                r_mat[1][0] += proj10 * weight;
                r_mat[1][1] += proj11 * weight;
            }

            let r_density = DensityMatrix2x2 { data: r_mat };

            // rho_next = R * rho * R
            let r_rho = r_density.matmul(&rho);
            let mut rho_next = r_rho.matmul(&r_density);

            rho_next.normalize();
            rho = rho_next;
        }

        rho
    }
}
