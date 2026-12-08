//! N-port scattering matrix with port labels, passivity checks, and reciprocity enforcement.

use crate::complex::Complex;
use crate::error::{PhotonicError, Result};
use crate::matrix::MatrixC64;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// An N-port frequency-dependent optical scattering matrix (S-matrix).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SMatrix {
    pub port_names: Vec<String>,
    pub wavelength_m: f64,
    pub matrix: MatrixC64,
    port_index: HashMap<String, usize>,
}

impl SMatrix {
    /// Create a new S-matrix with ordered port names and complex matrix.
    pub fn new(port_names: Vec<String>, wavelength_m: f64, matrix: MatrixC64) -> Result<Self> {
        let n = port_names.len();
        if matrix.rows != n || matrix.cols != n {
            return Err(PhotonicError::DimensionMismatch {
                expected: n,
                found: matrix.rows,
            });
        }

        let mut port_index = HashMap::new();
        for (idx, name) in port_names.iter().enumerate() {
            if port_index.insert(name.clone(), idx).is_some() {
                return Err(PhotonicError::DuplicatePort(name.clone()));
            }
        }

        Ok(Self {
            port_names,
            wavelength_m,
            matrix,
            port_index,
        })
    }

    /// Number of optical ports: N
    pub fn num_ports(&self) -> usize {
        self.port_names.len()
    }

    /// Look up port index by name.
    pub fn port_idx(&self, name: &str) -> Result<usize> {
        self.port_index
            .get(name)
            .copied()
            .ok_or_else(|| PhotonicError::PortNotFound(name.to_string()))
    }

    /// Access S-parameter S(out_port, in_port) by port name.
    pub fn s(&self, out_port: &str, in_port: &str) -> Result<Complex> {
        let r = self.port_idx(out_port)?;
        let c = self.port_idx(in_port)?;
        Ok(self.matrix.get(r, c))
    }

    /// Set S-parameter S(out_port, in_port) by port name.
    pub fn set_s(&mut self, out_port: &str, in_port: &str, val: Complex) -> Result<()> {
        let r = self.port_idx(out_port)?;
        let c = self.port_idx(in_port)?;
        self.matrix.set(r, c, val);
        Ok(())
    }

    /// Check passivity: ||S||_2 <= 1.0 + tol.
    pub fn is_passive(&self, tol: f64) -> Result<bool> {
        let norm = self.matrix.norm_2()?;
        Ok(norm <= 1.0 + tol)
    }

    /// Check reciprocity: |S_ij - S_ji| <= tol for all i, j.
    pub fn is_reciprocal(&self, tol: f64) -> bool {
        let n = self.num_ports();
        for i in 0..n {
            for j in (i + 1)..n {
                let diff = (self.matrix.get(i, j) - self.matrix.get(j, i)).norm();
                if diff > tol {
                    return false;
                }
            }
        }
        true
    }

    /// Check unitarity (lossless condition): ||S^H * S - I||_max <= tol.
    pub fn is_unitary(&self, tol: f64) -> bool {
        let n = self.num_ports();
        let prod = self.matrix.dagger().matmul(&self.matrix);
        let eye = MatrixC64::identity(n);
        let diff = prod.sub(&eye).unwrap();
        diff.max_abs() <= tol
    }

    /// Project non-passive S-matrix onto passive physical manifold.
    pub fn project_passive(&self) -> Result<Self> {
        let passive_mat = self.matrix.project_passive()?;
        Self::new(self.port_names.clone(), self.wavelength_m, passive_mat)
    }
}
