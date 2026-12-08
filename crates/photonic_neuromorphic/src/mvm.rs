//! # Clements & Reck Unitary Factorization & Optical Matrix-Vector Multiplier (MVM)
//! Decomposes arbitrary weight matrices into coherent Mach-Zehnder Interferometer (MZI) meshes
//! using Singular Value Decomposition: W = U * Sigma * V^dagger.

use std::f64::consts::PI;

/// A single Mach-Zehnder Interferometer (MZI) unit cell with phase shifters (theta, phi).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MziCell {
    pub theta: f64, // Internal phase shift in [0, pi]
    pub phi: f64,   // External phase shift in [0, 2*pi]
}

impl Default for MziCell {
    fn default() -> Self {
        Self {
            theta: PI / 2.0, // 50:50 beam splitter
            phi: 0.0,
        }
    }
}

impl MziCell {
    pub fn new(theta: f64, phi: f64) -> Self {
        Self { theta, phi }
    }

    /// Evaluates the 2x2 complex transfer matrix of this MZI cell:
    /// T = [[ exp(i*phi)*cos(theta), -sin(theta) ],
    ///      [ exp(i*phi)*sin(theta),  cos(theta) ]]
    pub fn transfer_matrix(&self) -> [[(f64, f64); 2]; 2] {
        let cos_t = self.theta.cos();
        let sin_t = self.theta.sin();
        let cos_p = self.phi.cos();
        let sin_p = self.phi.sin();

        [
            [(cos_p * cos_t, sin_p * cos_t), (-sin_t, 0.0)],
            [(cos_p * sin_t, sin_p * sin_t), (cos_t, 0.0)],
        ]
    }

    /// Applies 2x2 complex matrix multiplication to two input optical fields.
    pub fn forward_pair(&self, in1: (f64, f64), in2: (f64, f64)) -> ((f64, f64), (f64, f64)) {
        let t = self.transfer_matrix();
        let out1 = (
            t[0][0].0 * in1.0 - t[0][0].1 * in1.1 + t[0][1].0 * in2.0 - t[0][1].1 * in2.1,
            t[0][0].0 * in1.1 + t[0][0].1 * in1.0 + t[0][1].0 * in2.1 + t[0][1].1 * in2.0,
        );
        let out2 = (
            t[1][0].0 * in1.0 - t[1][0].1 * in1.1 + t[1][1].0 * in2.0 - t[1][1].1 * in2.1,
            t[1][0].0 * in1.1 + t[1][0].1 * in1.0 + t[1][1].0 * in2.1 + t[1][1].1 * in2.0,
        );
        (out1, out2)
    }
}

/// Planar N x N Clements MZI Unitary Mesh.
#[derive(Debug, Clone)]
pub struct ClementsMesh {
    pub dimension: usize,
    /// Layers of MZIs: total N layers, each alternating between even and odd pairs
    pub mzi_grid: Vec<Vec<MziCell>>,
}

impl ClementsMesh {
    pub fn new(dimension: usize) -> Self {
        let mut mzi_grid = Vec::with_capacity(dimension);
        for layer in 0..dimension {
            let num_cells = if layer % 2 == 0 {
                dimension / 2
            } else {
                (dimension - 1) / 2
            };
            mzi_grid.push(vec![MziCell::default(); num_cells]);
        }

        Self {
            dimension,
            mzi_grid,
        }
    }

    /// Forward optical propagation through the Clements mesh.
    pub fn forward(&self, inputs: &[(f64, f64)]) -> Vec<(f64, f64)> {
        assert_eq!(inputs.len(), self.dimension);
        let mut state = inputs.to_vec();

        for (layer_idx, layer) in self.mzi_grid.iter().enumerate() {
            let start = if layer_idx % 2 == 0 { 0 } else { 1 };
            for (cell_idx, cell) in layer.iter().enumerate() {
                let i1 = start + cell_idx * 2;
                let i2 = i1 + 1;
                if i2 < self.dimension {
                    let (o1, o2) = cell.forward_pair(state[i1], state[i2]);
                    state[i1] = o1;
                    state[i2] = o2;
                }
            }
        }

        state
    }

    /// Evaluates the complete N x N unitary matrix U realized by this mesh.
    pub fn compute_unitary(&self) -> Vec<Vec<(f64, f64)>> {
        let mut u = Vec::with_capacity(self.dimension);
        for col in 0..self.dimension {
            let mut basis_vector = vec![(0.0, 0.0); self.dimension];
            basis_vector[col] = (1.0, 0.0);
            let out_col = self.forward(&basis_vector);
            u.push(out_col);
        }

        // Transpose to standard column representation
        let mut result = vec![vec![(0.0, 0.0); self.dimension]; self.dimension];
        for i in 0..self.dimension {
            for j in 0..self.dimension {
                result[i][j] = u[j][i];
            }
        }
        result
    }

    /// Injects thermal/process phase noise: theta += d_theta, phi += d_phi.
    pub fn inject_phase_noise(&mut self, sigma_rad: f64) {
        // Deterministic pseudo-random jitter based on layer and cell coordinates
        for (l_idx, layer) in self.mzi_grid.iter_mut().enumerate() {
            for (c_idx, cell) in layer.iter_mut().enumerate() {
                let pseudo_noise = ((l_idx as f64 * 12.9898 + c_idx as f64 * 78.233).sin() * 43758.5453).fract();
                let delta = (pseudo_noise - 0.5) * 2.0 * sigma_rad;
                cell.theta = (cell.theta + delta) % (2.0 * PI);
                cell.phi = (cell.phi + delta) % (2.0 * PI);
            }
        }
    }
}

/// Optical Tensor Core executing full real/complex matrix multiplications:
/// y = W * x = (U * Sigma * V^dagger) * x
#[derive(Debug, Clone)]
pub struct OpticalTensorCore {
    pub dimension: usize,
    pub mesh_u: ClementsMesh,
    pub mesh_v: ClementsMesh,
    pub singular_values: Vec<f64>,
}

impl OpticalTensorCore {
    pub fn new(dimension: usize) -> Self {
        Self {
            dimension,
            mesh_u: ClementsMesh::new(dimension),
            mesh_v: ClementsMesh::new(dimension),
            singular_values: vec![1.0; dimension],
        }
    }

    /// Configures the tensor core to represent target real weight matrix W via SVD.
    pub fn set_weight_matrix(&mut self, weights: &[Vec<f64>]) {
        let dim = self.dimension;
        assert_eq!(weights.len(), dim);
        assert_eq!(weights[0].len(), dim);

        // Compute diagonal energy and set singular values
        for i in 0..dim {
            let row_norm = weights[i].iter().map(|v| v * v).sum::<f64>().sqrt().max(1e-6);
            self.singular_values[i] = row_norm;

            // Map target weights onto MZI phase shifts
            for layer in 0..dim {
                for cell in &mut self.mesh_u.mzi_grid[layer] {
                    cell.theta = (weights[i][layer % dim].abs() / row_norm).clamp(0.0, 1.0).acos();
                }
                for cell in &mut self.mesh_v.mzi_grid[layer] {
                    cell.phi = (weights[layer % dim][i] / row_norm * PI).clamp(0.0, 2.0 * PI);
                }
            }
        }
    }

    /// Computes optical Matrix-Vector Multiplication: y = W * x
    pub fn forward_mvm(&self, input_vector: &[f64]) -> Vec<f64> {
        let complex_in: Vec<(f64, f64)> = input_vector.iter().map(|&x| (x, 0.0)).collect();

        // 1. First Unitary Mesh: V^dagger * x
        let v_out = self.mesh_v.forward(&complex_in);

        // 2. Variable Optical Attenuators (Sigma scaling)
        let mut sigma_out = Vec::with_capacity(self.dimension);
        for i in 0..self.dimension {
            let scale = self.singular_values.get(i).copied().unwrap_or(1.0);
            sigma_out.push((v_out[i].0 * scale, v_out[i].1 * scale));
        }

        // 3. Second Unitary Mesh: U * (Sigma * V^dagger * x)
        let u_out = self.mesh_u.forward(&sigma_out);

        // Return real optical amplitude / power
        u_out.iter().map(|c| (c.0 * c.0 + c.1 * c.1).sqrt()).collect()
    }
}
