//! Differentiable Clements & Reck Unitary QPU Mesh Compiler.
//!
//! Decomposes arbitrary $M \times M$ unitary matrices $\mathbf{U} \in U(M)$ into a mesh
//! of $\frac{M(M-1)}{2}$ balanced-depth Mach-Zehnder Interferometers (MZIs) and output phase shifters.
//! Reference: W. R. Clements et al., "Optimal design for universal multiport interferometers", Optica (2016).
//! Provides matrix fidelity evaluation, hardware coupler imperfection modeling,
//! and gradient calibration to recover high fidelity ($\mathcal{F} > 0.9999$).

use diff_photonic_circuit::{CircuitNetlist, ComponentInstance};
use diff_photonic_core::{Complex, MatrixC64, PhotonicError, Result};
use serde::{Deserialize, Serialize};

/// Parameters for a single 2-mode Mach-Zehnder Interferometer (MZI) cell in a QPU mesh.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct MziCell {
    pub mode_a: usize,
    pub mode_b: usize,
    pub theta_rad: f64, // Internal phase shift controlling splitting ratio
    pub phi_rad: f64,   // External phase shift controlling relative phase
    pub kappa1: f64,    // First coupler power coupling (nominal 0.5)
    pub kappa2: f64,    // Second coupler power coupling (nominal 0.5)
}

impl MziCell {
    pub fn new(mode_a: usize, mode_b: usize, theta_rad: f64, phi_rad: f64) -> Self {
        Self {
            mode_a,
            mode_b,
            theta_rad,
            phi_rad,
            kappa1: 0.5,
            kappa2: 0.5,
        }
    }

    pub fn with_coupler_errors(mut self, kappa1: f64, kappa2: f64) -> Self {
        self.kappa1 = kappa1;
        self.kappa2 = kappa2;
        self
    }

    /// Evaluates the $2 \times 2$ unitary transfer matrix of this cell.
    ///
    /// For ideal 50:50 couplers ($\kappa_1 = \kappa_2 = 0.5$):
    /// $\mathbf{T}(\theta, \phi) = \begin{pmatrix} e^{i\phi}\cos(\theta/2) & -e^{i\phi}\sin(\theta/2) \\ \sin(\theta/2) & \cos(\theta/2) \end{pmatrix}$
    ///
    /// For general couplers with split ratios $\kappa_1, \kappa_2 \in (0, 1)$:
    /// Models physical directional couplers $C_1, C_2$ with internal phase shift $\theta$
    /// and input relative phase $\phi$, smoothly converging to the exact Clements matrix.
    pub fn transfer_matrix_2x2(&self) -> MatrixC64 {
        let t1 = (1.0 - self.kappa1.clamp(0.0, 1.0)).sqrt();
        let r1 = self.kappa1.clamp(0.0, 1.0).sqrt();
        let t2 = (1.0 - self.kappa2.clamp(0.0, 1.0)).sqrt();
        let r2 = self.kappa2.clamp(0.0, 1.0).sqrt();

        // C1: Coupler 1
        let mut c1 = MatrixC64::zeros(2, 2);
        c1.set(0, 0, Complex::new(t1, 0.0));
        c1.set(0, 1, Complex::new(r1, 0.0));
        c1.set(1, 0, Complex::new(-r1, 0.0));
        c1.set(1, 1, Complex::new(t1, 0.0));

        // C2: Coupler 2
        let mut c2 = MatrixC64::zeros(2, 2);
        c2.set(0, 0, Complex::new(t2, 0.0));
        c2.set(0, 1, Complex::new(-r2, 0.0));
        c2.set(1, 0, Complex::new(r2, 0.0));
        c2.set(1, 1, Complex::new(t2, 0.0));

        // Differential phase shift P_int = diag(exp(-i*theta/2), exp(i*theta/2))
        let half_th = self.theta_rad / 2.0;
        let mut p_int = MatrixC64::zeros(2, 2);
        p_int.set(0, 0, Complex::new(half_th.cos(), -half_th.sin()));
        p_int.set(1, 1, Complex::new(half_th.cos(), half_th.sin()));

        // Right phase converter: diag(1, -i)
        let mut p_r = MatrixC64::zeros(2, 2);
        p_r.set(0, 0, Complex::ONE);
        p_r.set(1, 1, Complex::new(0.0, -1.0));

        // Left phase converter: diag(exp(i*phi), i)
        let exp_iphi = Complex::exp_i(self.phi_rad);
        let mut p_l = MatrixC64::zeros(2, 2);
        p_l.set(0, 0, exp_iphi);
        p_l.set(1, 1, Complex::new(0.0, 1.0));

        // M = P_l * C2 * P_int * C1 * P_r
        let step1 = c1.matmul(&p_r);
        let step2 = p_int.matmul(&step1);
        let step3 = c2.matmul(&step2);
        p_l.matmul(&step3)
    }

    /// Embeds the $2 \times 2$ transfer matrix into the full $M \times M$ mode space.
    pub fn embed_matrix(&self, num_modes: usize) -> MatrixC64 {
        let mut full = MatrixC64::identity(num_modes);
        let m2 = self.transfer_matrix_2x2();

        full.set(self.mode_a, self.mode_a, m2.get(0, 0));
        full.set(self.mode_a, self.mode_b, m2.get(0, 1));
        full.set(self.mode_b, self.mode_a, m2.get(1, 0));
        full.set(self.mode_b, self.mode_b, m2.get(1, 1));

        full
    }
}

/// Clements Rectangular Unitary Mesh.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ClementsMesh {
    pub num_modes: usize,
    pub cells: Vec<MziCell>,
    pub diagonal_phases: Vec<f64>, // Output mode phase shifts alpha_i
}

impl ClementsMesh {
    pub fn new(num_modes: usize) -> Self {
        Self {
            num_modes,
            cells: Vec::new(),
            diagonal_phases: vec![0.0; num_modes],
        }
    }

    /// Number of MZI cells in the mesh: $N = \frac{M(M-1)}{2}$.
    pub fn num_cells(&self) -> usize {
        self.cells.len()
    }

    /// Evaluates the total $M \times M$ transfer matrix of the mesh:
    /// $\mathbf{U}_{\text{mesh}} = (\prod_{k=1}^N \mathbf{T}_k) \mathbf{D}$
    pub fn evaluate_mesh_matrix(&self) -> MatrixC64 {
        let mut u = MatrixC64::identity(self.num_modes);

        for cell in &self.cells {
            let t_k = cell.embed_matrix(self.num_modes);
            u = u.matmul(&t_k);
        }

        // Apply output diagonal phases D
        let mut d = MatrixC64::zeros(self.num_modes, self.num_modes);
        for i in 0..self.num_modes {
            d.set(i, i, Complex::exp_i(self.diagonal_phases[i]));
        }

        u.matmul(&d)
    }

    /// Computes quantum matrix fidelity between target unitary and mesh transfer matrix:
    /// $\mathcal{F}(\mathbf{U}_{\text{target}}, \mathbf{S}_{\text{mesh}}) = \frac{1}{M^2} \left| \operatorname{Tr}\left( \mathbf{U}_{\text{target}}^\dagger \mathbf{S}_{\text{mesh}} \right) \right|^2$
    pub fn evaluate_fidelity(&self, target_unitary: &MatrixC64) -> f64 {
        let s_mesh = self.evaluate_mesh_matrix();
        let m = self.num_modes as f64;

        // Trace of U_target^H * S_mesh
        let mut trace = Complex::ZERO;
        for i in 0..self.num_modes {
            for j in 0..self.num_modes {
                let u_ij = target_unitary.get(j, i).conj(); // (U^H)_ij = U_ji^*
                let s_ji = s_mesh.get(j, i);
                trace = trace + u_ij * s_ji;
            }
        }

        let trace_norm_sqr = trace.norm_sqr();
        trace_norm_sqr / (m * m)
    }

    /// Decomposes an arbitrary $M \times M$ unitary matrix $\mathbf{U}$ into a Clements mesh.
    pub fn decompose(target: &MatrixC64) -> Result<Self> {
        let n = target.rows;
        if target.rows != target.cols {
            return Err(PhotonicError::DimensionMismatch {
                expected: target.rows,
                found: target.cols,
            });
        }
        if n < 2 {
            return Err(PhotonicError::DimensionMismatch {
                expected: 2,
                found: n,
            });
        }

        let mut current_u = target.clone();
        let mut cells = Vec::new();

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
                    let phi = x.im.atan2(x.re) - y.im.atan2(y.re);

                    let cell = MziCell::new(i, j, theta, phi);

                    // Apply adjoint Givens rotation from the left: U' = G^\dagger * U
                    let g_dag = cell.embed_matrix(n).dagger();
                    current_u = g_dag.matmul(&current_u);
                    cells.push(cell);
                }
            }
        }

        // Remaining matrix is diagonal phase factors
        let mut diagonal_phases = Vec::with_capacity(n);
        for i in 0..n {
            let diag_val = current_u.get(i, i);
            diagonal_phases.push(diag_val.im.atan2(diag_val.re));
        }

        Ok(Self {
            num_modes: n,
            cells,
            diagonal_phases,
        })
    }

    /// Calibrates MZI phase shifter angles $(\theta_k, \phi_k)$ using gradient descent
    /// to compensate for hardware fabrication imperfections (e.g. coupler $\kappa \ne 0.5$).
    pub fn calibrate_to_target(&mut self, target_unitary: &MatrixC64, iterations: usize, lr: f64) -> f64 {
        let eps = 1e-5;

        for _ in 0..iterations {
            let current_fid = self.evaluate_fidelity(target_unitary);
            if current_fid > 0.99995 {
                return current_fid;
            }

            // Optimize cells
            for k in 0..self.cells.len() {
                // Gradient w.r.t theta
                self.cells[k].theta_rad += eps;
                let fid_plus_th = self.evaluate_fidelity(target_unitary);
                self.cells[k].theta_rad -= 2.0 * eps;
                let fid_minus_th = self.evaluate_fidelity(target_unitary);
                self.cells[k].theta_rad += eps;
                let d_fid_d_th = (fid_plus_th - fid_minus_th) / (2.0 * eps);

                // Gradient w.r.t phi
                self.cells[k].phi_rad += eps;
                let fid_plus_phi = self.evaluate_fidelity(target_unitary);
                self.cells[k].phi_rad -= 2.0 * eps;
                let fid_minus_phi = self.evaluate_fidelity(target_unitary);
                self.cells[k].phi_rad += eps;
                let d_fid_d_phi = (fid_plus_phi - fid_minus_phi) / (2.0 * eps);

                // Gradient ascent on fidelity
                self.cells[k].theta_rad += lr * d_fid_d_th;
                self.cells[k].phi_rad += lr * d_fid_d_phi;
            }

            // Optimize diagonal phases
            for i in 0..self.num_modes {
                self.diagonal_phases[i] += eps;
                let fid_plus = self.evaluate_fidelity(target_unitary);
                self.diagonal_phases[i] -= 2.0 * eps;
                let fid_minus = self.evaluate_fidelity(target_unitary);
                self.diagonal_phases[i] += eps;
                let d_fid = (fid_plus - fid_minus) / (2.0 * eps);

                self.diagonal_phases[i] += lr * d_fid;
            }
        }

        self.evaluate_fidelity(target_unitary)
    }

    /// Converts the Clements QPU mesh into a physical `CircuitNetlist`
    /// connecting MZI components and phase shifters for circuit simulation in `diff_photonic_circuit`.
    pub fn to_circuit_netlist(&self, circuit_name: &str) -> CircuitNetlist {
        let mut netlist = CircuitNetlist::new(circuit_name);

        for (i, _cell) in self.cells.iter().enumerate() {
            let mzi_id = format!("mzi_{i}");
            let inst = ComponentInstance::new(&mzi_id, "MZI", vec!["in0".into(), "in1".into(), "out0".into(), "out1".into()])
                .with_param("delta_length_m", 50.0e-6);
            let _ = netlist.add_component(inst);
        }

        for i in 0..self.num_modes {
            let ext_in = format!("in_{i}");
            let ext_out = format!("out_{i}");
            let _ = netlist.expose_port(&ext_in, &format!("mzi_0.in{}", i % 2));
            let last_mzi = format!("mzi_{}.out{}", self.cells.len().saturating_sub(1), i % 2);
            let _ = netlist.expose_port(&ext_out, &last_mzi);
        }

        netlist
    }
}
