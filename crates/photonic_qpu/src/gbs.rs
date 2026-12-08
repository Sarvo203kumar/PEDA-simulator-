//! Gaussian Boson Sampling (GBS) & Matrix Hafnian Engine.
//! Computes exact Hafnians over perfect matchings for Gaussian quantum state sampling (Borealis/Jiuzhang quantum advantage core).

use crate::complex::Complex;

pub struct HafnianEngine;

impl HafnianEngine {
    /// Computes the exact Hafnian of an even-sized (2n x 2n) symmetric complex matrix.
    /// Haf(A) = \sum_{M \in PerfectMatchings} \prod_{(u, v) \in M} A_{u, v}
    pub fn hafnian(mat: &[Vec<Complex>]) -> Complex {
        let n = mat.len();
        if n == 0 {
            return Complex::ONE;
        }
        if n % 2 != 0 {
            return Complex::ZERO; // Hafnian of odd-sized matrix is identically zero
        }
        if n == 2 {
            return mat[0][1];
        }
        if n == 4 {
            return mat[0][1] * mat[2][3] + mat[0][2] * mat[1][3] + mat[0][3] * mat[1][2];
        }

        // Canonical recursive expansion over remaining vertices
        let mut active: Vec<usize> = (0..n).collect();
        Self::recurse_hafnian(mat, &mut active)
    }

    fn recurse_hafnian(mat: &[Vec<Complex>], active: &mut Vec<usize>) -> Complex {
        if active.is_empty() {
            return Complex::ONE;
        }
        if active.len() == 2 {
            return mat[active[0]][active[1]];
        }

        // Fix the first available vertex
        let v0 = active.remove(0);
        let mut sum = Complex::ZERO;

        for i in 0..active.len() {
            let v1 = active.remove(i);
            let edge_weight = mat[v0][v1];

            if edge_weight.norm() > 1e-12 {
                let sub_haf = Self::recurse_hafnian(mat, active);
                sum += edge_weight * sub_haf;
            }

            active.insert(i, v1);
        }

        active.insert(0, v0);
        sum
    }

    /// Evaluates the GBS threshold detector click probability for a detected subset of modes S:
    /// P(S) ~ |Haf(A_S)|^2
    pub fn gbs_submatrix_probability(kernel: &[Vec<Complex>], clicked_modes: &[usize]) -> f64 {
        let k = clicked_modes.len();
        if k == 0 {
            return 1.0;
        }
        if k % 2 != 0 {
            return 0.0;
        }

        let mut submat: Vec<Vec<Complex>> = vec![vec![Complex::ZERO; k]; k];
        for (i, &r) in clicked_modes.iter().enumerate() {
            for (j, &c) in clicked_modes.iter().enumerate() {
                submat[i][j] = kernel[r][c];
            }
        }

        let haf = Self::hafnian(&submat);
        haf.norm_sqr()
    }
}

/// Gaussian Boson Sampling benchmark generator
pub struct GaussianBosonSampler {
    pub modes: usize,
    pub kernel_matrix: Vec<Vec<Complex>>,
}

impl GaussianBosonSampler {
    /// Creates a Gaussian Boson Sampler with an adjacency / symmetric kernel matrix
    pub fn new(modes: usize) -> Self {
        let mut kernel_matrix = vec![vec![Complex::ZERO; modes]; modes];
        // Populate standard ring-network Gaussian adjacency kernel
        for i in 0..modes {
            let j = (i + 1) % modes;
            let weight = Complex::new(0.35, 0.15);
            kernel_matrix[i][j] = weight;
            kernel_matrix[j][i] = weight;
        }
        Self { modes, kernel_matrix }
    }

    pub fn sample_pattern_probability(&self, pattern: &[usize]) -> f64 {
        HafnianEngine::gbs_submatrix_probability(&self.kernel_matrix, pattern)
    }
}
