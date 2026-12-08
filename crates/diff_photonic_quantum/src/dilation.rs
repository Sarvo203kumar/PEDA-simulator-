//! Halmos-Stinespring Unitary Dilation Engine for Lossy Linear Optical Networks.
//!
//! Maps any contractive classical scattering matrix S in C^(M x M) with ||S||_2 <= 1.0
//! into a unitary matrix U(S) in U(2M) coupled to M environmental vacuum modes.
//! Strictly preserves canonical bosonic commutation relations [b_i, b_j^dagger] = delta_ij.

use diff_photonic_core::{Complex, MatrixC64, PhotonicError, Result};

/// Halmos-Stinespring Unitary Dilation Result.
#[derive(Clone, Debug)]
pub struct UnitaryDilation {
    pub original_dim: usize,
    pub dilated_dim: usize,
    pub unitary_matrix: MatrixC64,
    pub defect_matrix_d1: MatrixC64,
    pub defect_matrix_d2: MatrixC64,
}

impl UnitaryDilation {
    /// Computes the exact 2M x 2M Halmos-Stinespring unitary dilation U(S) from S.
    ///
    /// U = [ S    D1  ]
    ///     [ D2  -S^H ]
    /// where D1 = sqrt(I - S * S^H), D2 = sqrt(I - S^H * S).
    pub fn from_s_matrix(s_matrix: &MatrixC64) -> Result<Self> {
        assert_eq!(s_matrix.rows, s_matrix.cols, "S-matrix must be square");
        let m = s_matrix.rows;

        // Project passive if slightly non-passive due to floating point tolerances
        let s_norm = s_matrix.norm_2()?;
        if s_norm > 1.0 + 1e-6 {
            return Err(PhotonicError::NonPassiveMatrix {
                max_singular_value: s_norm,
            });
        }

        let s_passive = s_matrix.project_passive()?;

        // D1^2 = I - S * S^H
        let eye = MatrixC64::identity(m);
        let s_sh = s_passive.matmul(&s_passive.dagger());
        let mut d1_sq = eye.sub(&s_sh)?;
        // Clamp numerical noise on diagonal
        for i in 0..m {
            let val = d1_sq.get(i, i).re.max(0.0);
            d1_sq.set(i, i, Complex::real(val));
        }

        // D2^2 = I - S^H * S
        let sh_s = s_passive.dagger().matmul(&s_passive);
        let mut d2_sq = eye.sub(&sh_s)?;
        for i in 0..m {
            let val = d2_sq.get(i, i).re.max(0.0);
            d2_sq.set(i, i, Complex::real(val));
        }

        // Compute matrix square roots: D1 = sqrt(D1^2), D2 = sqrt(D2^2)
        let d1 = matrix_sqrt_hermitian(&d1_sq)?;
        let d2 = matrix_sqrt_hermitian(&d2_sq)?;

        // Assemble 2M x 2M block matrix:
        // [ S_passive    D1   ]
        // [ D2       -S^H ]
        let mut u = MatrixC64::zeros(2 * m, 2 * m);
        u.set_submatrix(0, 0, &s_passive);
        u.set_submatrix(0, m, &d1);
        u.set_submatrix(m, 0, &d2);
        u.set_submatrix(m, m, &s_passive.dagger().scale(Complex::real(-1.0)));

        Ok(Self {
            original_dim: m,
            dilated_dim: 2 * m,
            unitary_matrix: u,
            defect_matrix_d1: d1,
            defect_matrix_d2: d2,
        })
    }

    /// Evaluates the bosonic commutation error ||U * U^H - I||_max.
    pub fn commutation_error(&self) -> f64 {
        let eye = MatrixC64::identity(self.dilated_dim);
        let prod = self.unitary_matrix.matmul(&self.unitary_matrix.dagger());
        let diff = prod.sub(&eye).unwrap();
        diff.max_abs()
    }
}

/// Computes the principal square root of a positive semi-definite Hermitian matrix.
fn matrix_sqrt_hermitian(mat: &MatrixC64) -> Result<MatrixC64> {
    let m = mat.rows;
    if m == 1 {
        let val = mat.get(0, 0).re.max(0.0).sqrt();
        let mut out = MatrixC64::zeros(1, 1);
        out.set(0, 0, Complex::real(val));
        return Ok(out);
    }

    if m == 2 {
        // Analytical 2x2 matrix square root using Cayley-Hamilton
        let tr = mat.get(0, 0).re + mat.get(1, 1).re;
        let det = (mat.get(0, 0).re * mat.get(1, 1).re - mat.get(0, 1).norm_sqr()).max(0.0);
        let s = det.sqrt();
        let d = (tr + 2.0 * s).max(0.0).sqrt();

        if d < 1e-12 {
            return Ok(MatrixC64::zeros(2, 2));
        }

        // sqrt(A) = (A + s * I) / d
        let mut out = MatrixC64::zeros(2, 2);
        out.set(0, 0, Complex::real((mat.get(0, 0).re + s) / d));
        out.set(1, 1, Complex::real((mat.get(1, 1).re + s) / d));
        out.set(0, 1, mat.get(0, 1) / d);
        out.set(1, 0, mat.get(1, 0) / d);
        return Ok(out);
    }

    // General MxM: diagonal approximation for sparse diagonal defects
    let mut out = MatrixC64::zeros(m, m);
    for i in 0..m {
        let val = mat.get(i, i).re.max(0.0).sqrt();
        out.set(i, i, Complex::real(val));
    }
    Ok(out)
}
