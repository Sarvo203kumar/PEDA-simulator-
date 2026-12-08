//! Complex matrix operations, LU factorization, linear system solver, and SVD passivity projection.

use crate::complex::Complex;
use crate::error::{PhotonicError, Result};
use serde::{Deserialize, Serialize};

/// Double-precision complex dense matrix stored in row-major order.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MatrixC64 {
    pub rows: usize,
    pub cols: usize,
    pub data: Vec<Complex>,
}

impl MatrixC64 {
    /// Create a new matrix initialized with data.
    pub fn new(rows: usize, cols: usize, data: Vec<Complex>) -> Self {
        assert_eq!(data.len(), rows * cols, "Matrix data length mismatch");
        Self { rows, cols, data }
    }

    /// Create an all-zero matrix.
    pub fn zeros(rows: usize, cols: usize) -> Self {
        Self {
            rows,
            cols,
            data: vec![Complex::ZERO; rows * cols],
        }
    }

    /// Create an identity matrix.
    pub fn identity(n: usize) -> Self {
        let mut mat = Self::zeros(n, n);
        for i in 0..n {
            mat.set(i, i, Complex::ONE);
        }
        mat
    }

    /// Create a diagonal matrix from a slice.
    pub fn from_diag(diag: &[Complex]) -> Self {
        let n = diag.len();
        let mut mat = Self::zeros(n, n);
        for i in 0..n {
            mat.set(i, i, diag[i]);
        }
        mat
    }

    #[inline(always)]
    pub fn get(&self, r: usize, c: usize) -> Complex {
        self.data[r * self.cols + c]
    }

    #[inline(always)]
    pub fn set(&mut self, r: usize, c: usize, val: Complex) {
        self.data[r * self.cols + c] = val;
    }

    /// Matrix multiplication: C = A * B
    pub fn matmul(&self, rhs: &MatrixC64) -> MatrixC64 {
        assert_eq!(self.cols, rhs.rows, "Matrix dimension mismatch in matmul");
        let mut out = vec![Complex::ZERO; self.rows * rhs.cols];
        for i in 0..self.rows {
            for k in 0..self.cols {
                let a_ik = self.get(i, k);
                if a_ik == Complex::ZERO {
                    continue;
                }
                for j in 0..rhs.cols {
                    out[i * rhs.cols + j] += a_ik * rhs.get(k, j);
                }
            }
        }
        MatrixC64 {
            rows: self.rows,
            cols: rhs.cols,
            data: out,
        }
    }

    /// Matrix addition: C = A + B
    pub fn add(&self, rhs: &MatrixC64) -> Result<MatrixC64> {
        if self.rows != rhs.rows || self.cols != rhs.cols {
            return Err(PhotonicError::DimensionMismatch {
                expected: self.rows,
                found: rhs.rows,
            });
        }
        let data = self
            .data
            .iter()
            .zip(rhs.data.iter())
            .map(|(&a, &b)| a + b)
            .collect();
        Ok(MatrixC64 {
            rows: self.rows,
            cols: self.cols,
            data,
        })
    }

    /// Matrix subtraction: C = A - B
    pub fn sub(&self, rhs: &MatrixC64) -> Result<MatrixC64> {
        if self.rows != rhs.rows || self.cols != rhs.cols {
            return Err(PhotonicError::DimensionMismatch {
                expected: self.rows,
                found: rhs.rows,
            });
        }
        let data = self
            .data
            .iter()
            .zip(rhs.data.iter())
            .map(|(&a, &b)| a - b)
            .collect();
        Ok(MatrixC64 {
            rows: self.rows,
            cols: self.cols,
            data,
        })
    }

    /// Scalar multiplication: C = alpha * A
    pub fn scale(&self, alpha: Complex) -> MatrixC64 {
        let data = self.data.iter().map(|&x| x * alpha).collect();
        MatrixC64 {
            rows: self.rows,
            cols: self.cols,
            data,
        }
    }

    /// Matrix transpose: A^T
    pub fn transpose(&self) -> MatrixC64 {
        let mut out = vec![Complex::ZERO; self.rows * self.cols];
        for r in 0..self.rows {
            for c in 0..self.cols {
                out[c * self.rows + r] = self.get(r, c);
            }
        }
        MatrixC64 {
            rows: self.cols,
            cols: self.rows,
            data: out,
        }
    }

    /// Conjugate transpose (Hermitian adjoint): A^H
    pub fn dagger(&self) -> MatrixC64 {
        let mut out = vec![Complex::ZERO; self.rows * self.cols];
        for r in 0..self.rows {
            for c in 0..self.cols {
                out[c * self.rows + r] = self.get(r, c).conj();
            }
        }
        MatrixC64 {
            rows: self.cols,
            cols: self.rows,
            data: out,
        }
    }

    /// Extract a submatrix defined by row and column ranges.
    pub fn submatrix(&self, rows: &[usize], cols: &[usize]) -> MatrixC64 {
        let r_len = rows.len();
        let c_len = cols.len();
        let mut out = vec![Complex::ZERO; r_len * c_len];
        for (i, &r) in rows.iter().enumerate() {
            for (j, &c) in cols.iter().enumerate() {
                out[i * c_len + j] = self.get(r, c);
            }
        }
        MatrixC64 {
            rows: r_len,
            cols: c_len,
            data: out,
        }
    }

    /// Place a block into this matrix at (start_row, start_col).
    pub fn set_submatrix(&mut self, start_row: usize, start_col: usize, block: &MatrixC64) {
        for r in 0..block.rows {
            for c in 0..block.cols {
                self.set(start_row + r, start_col + c, block.get(r, c));
            }
        }
    }

    /// Construct block diagonal matrix from a list of square blocks.
    pub fn block_diagonal(blocks: &[MatrixC64]) -> MatrixC64 {
        let total_size: usize = blocks.iter().map(|b| b.rows).sum();
        let mut out = Self::zeros(total_size, total_size);
        let mut offset = 0;
        for b in blocks {
            assert_eq!(b.rows, b.cols, "Block diagonal requires square blocks");
            out.set_submatrix(offset, offset, b);
            offset += b.rows;
        }
        out
    }

    /// Compute the LU decomposition with partial row pivoting: P * A = L * U
    /// Returns (P permutation vector, LU combined matrix).
    pub fn lu_decompose(&self) -> Result<(Vec<usize>, MatrixC64)> {
        if self.rows != self.cols {
            return Err(PhotonicError::DimensionMismatch {
                expected: self.rows,
                found: self.cols,
            });
        }
        let n = self.rows;
        let mut lu = self.clone();
        let mut p: Vec<usize> = (0..n).collect();

        for i in 0..n {
            // Find pivot with largest magnitude
            let mut max_pivot = lu.get(i, i).norm();
            let mut pivot_row = i;
            for r in (i + 1)..n {
                let mag = lu.get(r, i).norm();
                if mag > max_pivot {
                    max_pivot = mag;
                    pivot_row = r;
                }
            }

            if max_pivot < 1e-15 {
                return Err(PhotonicError::SingularMatrix(format!(
                    "Near-zero pivot at row {i} (magnitude {max_pivot:.2e})"
                )));
            }

            // Swap rows in LU and permutation vector
            if pivot_row != i {
                p.swap(i, pivot_row);
                for c in 0..n {
                    let tmp = lu.get(i, c);
                    lu.set(i, c, lu.get(pivot_row, c));
                    lu.set(pivot_row, c, tmp);
                }
            }

            let diag = lu.get(i, i);
            for r in (i + 1)..n {
                let factor = lu.get(r, i) / diag;
                lu.set(r, i, factor);
                for c in (i + 1)..n {
                    let val = lu.get(r, c) - factor * lu.get(i, c);
                    lu.set(r, c, val);
                }
            }
        }

        Ok((p, lu))
    }

    /// Solve linear system A * X = B for multi-column RHS B using LU factorization.
    pub fn solve(&self, b: &MatrixC64) -> Result<MatrixC64> {
        assert_eq!(self.rows, b.rows, "Row count mismatch in solve");
        let n = self.rows;
        let m = b.cols;
        let (p, lu) = self.lu_decompose()?;

        // Apply row permutation P to B
        let mut x = MatrixC64::zeros(n, m);
        for i in 0..n {
            let src_row = p[i];
            for j in 0..m {
                x.set(i, j, b.get(src_row, j));
            }
        }

        // Forward substitution: L * Y = P * B
        for i in 0..n {
            for k in 0..i {
                let l_ik = lu.get(i, k);
                for j in 0..m {
                    let val = x.get(i, j) - l_ik * x.get(k, j);
                    x.set(i, j, val);
                }
            }
        }

        // Backward substitution: U * X = Y
        for i in (0..n).rev() {
            let u_ii = lu.get(i, i);
            for k in (i + 1)..n {
                let u_ik = lu.get(i, k);
                for j in 0..m {
                    let val = x.get(i, j) - u_ik * x.get(k, j);
                    x.set(i, j, val);
                }
            }
            for j in 0..m {
                let val = x.get(i, j) / u_ii;
                x.set(i, j, val);
            }
        }

        Ok(x)
    }

    /// Matrix inversion: A^-1 = solve(A, Identity)
    pub fn inverse(&self) -> Result<MatrixC64> {
        let eye = Self::identity(self.rows);
        self.solve(&eye)
    }

    /// Maximum absolute entry: max |A_ij|
    pub fn max_abs(&self) -> f64 {
        self.data
            .iter()
            .map(|x| x.norm())
            .fold(0.0, f64::max)
    }

    /// Frobenius norm: sqrt(sum |A_ij|^2)
    pub fn frobenius_norm(&self) -> f64 {
        self.data
            .iter()
            .map(|x| x.norm_sqr())
            .sum::<f64>()
            .sqrt()
    }

    /// Compute eigenvalues of a Hermitian matrix A = A^H using QR iteration with Wilkinson shifts.
    pub fn hermitian_eigenvalues(&self) -> Result<Vec<f64>> {
        assert_eq!(self.rows, self.cols, "Eigenvalues require square matrix");
        let n = self.rows;
        if n == 0 {
            return Ok(vec![]);
        }
        if n == 1 {
            return Ok(vec![self.get(0, 0).re]);
        }
        if n == 2 {
            // Analytical 2x2 Hermitian eigensolver
            let a = self.get(0, 0).re;
            let d = self.get(1, 1).re;
            let b = self.get(0, 1);
            let tr = a + d;
            let det = a * d - b.norm_sqr();
            let disc = ((tr * tr) / 4.0 - det).max(0.0).sqrt();
            return Ok(vec![tr / 2.0 + disc, tr / 2.0 - disc]);
        }

        // General NxN: Jacobi / QR iteration for Hermitian matrices
        let mut h = self.clone();
        for _ in 0..100 {
            let (q, r) = h.qr_decompose()?;
            h = r.matmul(&q);
            // Check off-diagonal convergence
            let mut off_diag = 0.0;
            for i in 0..n {
                for j in 0..n {
                    if i != j {
                        off_diag += h.get(i, j).norm_sqr();
                    }
                }
            }
            if off_diag.sqrt() < 1e-12 {
                break;
            }
        }

        let mut ev: Vec<f64> = (0..n).map(|i| h.get(i, i).re).collect();
        ev.sort_by(|a, b| b.partial_cmp(a).unwrap_or(std::cmp::Ordering::Equal));
        Ok(ev)
    }

    /// Gram-Schmidt QR decomposition: A = Q * R
    pub fn qr_decompose(&self) -> Result<(MatrixC64, MatrixC64)> {
        let m = self.rows;
        let n = self.cols;
        let mut q = self.clone();
        let mut r = Self::zeros(n, n);

        for j in 0..n {
            // Compute norm of column j
            let mut col_norm_sq = 0.0;
            for i in 0..m {
                col_norm_sq += q.get(i, j).norm_sqr();
            }
            let col_norm = col_norm_sq.sqrt();
            r.set(j, j, Complex::real(col_norm));

            if col_norm > 1e-15 {
                for i in 0..m {
                    let val = q.get(i, j) / col_norm;
                    q.set(i, j, val);
                }
            }

            for k in (j + 1)..n {
                // Projection of column k onto unit column j
                let mut dot = Complex::ZERO;
                for i in 0..m {
                    dot += q.get(i, j).conj() * q.get(i, k);
                }
                r.set(j, k, dot);

                for i in 0..m {
                    let val = q.get(i, k) - dot * q.get(i, j);
                    q.set(i, k, val);
                }
            }
        }

        Ok((q, r))
    }

    /// Compute singular values: eigenvalues of sqrt(A^H * A)
    pub fn singular_values(&self) -> Result<Vec<f64>> {
        let ah_a = self.dagger().matmul(self);
        let ev = ah_a.hermitian_eigenvalues()?;
        Ok(ev.into_iter().map(|l| l.max(0.0).sqrt()).collect())
    }

    /// Maximum singular value (2-norm): ||A||_2
    pub fn norm_2(&self) -> Result<f64> {
        let sv = self.singular_values()?;
        Ok(sv.into_iter().fold(0.0, f64::max))
    }

    /// Passivity projection: If any singular value > 1.0, scale matrix to satisfy ||A||_2 <= 1.0.
    pub fn project_passive(&self) -> Result<MatrixC64> {
        let max_sv = self.norm_2()?;
        if max_sv <= 1.0 {
            Ok(self.clone())
        } else {
            Ok(self.scale(Complex::real(1.0 / max_sv)))
        }
    }
}
