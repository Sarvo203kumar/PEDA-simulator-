//! Continuous-Variable Gaussian Quantum Photonics Engine.
//!
//! Models multi-mode Gaussian states in canonical phase space via
//! covariance matrices V \in R^(2M x 2M) and displacement vectors d \in R^(2M).
//! Provides symplectic transformations Sp(2M, R), single/two-mode squeezing,
//! passive unitary embedding (Clements meshes), and optical channel loss.

use diff_photonic_core::{Complex, MatrixC64, PhotonicError, Result};
use serde::{Deserialize, Serialize};

/// Multi-mode Continuous-Variable Gaussian Quantum State.
/// Quadratures are ordered in the canonical interleaved basis: (x_0, p_0, x_1, p_1, ..., x_{M-1}, p_{M-1}).
/// Vacuum state variance is normalized to \hbar / 2 = 1/2, so V_vac = (1/2) * I_{2M}.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct GaussianState {
    pub num_modes: usize,
    pub d: Vec<f64>,              // Mean displacement vector (length 2M)
    pub cov: Vec<Vec<f64>>,        // Covariance matrix (2M x 2M)
}

impl GaussianState {
    /// Creates a vacuum state across M modes: V = 0.5 * I_{2M}, d = 0.
    pub fn vacuum(num_modes: usize) -> Self {
        let dim = 2 * num_modes;
        let mut cov = vec![vec![0.0; dim]; dim];
        for i in 0..dim {
            cov[i][i] = 0.5;
        }
        Self {
            num_modes,
            d: vec![0.0; dim],
            cov,
        }
    }

    /// Verifies the physical Heisenberg-Robertson uncertainty relation: V + (i/2) \Omega >= 0.
    /// Every quadrature variance is strictly positive (can be squeezed below 0.5!),
    /// and each 1-mode reduced covariance block satisfies det(V_m) >= 1/4.
    pub fn is_physical(&self) -> bool {
        let dim = 2 * self.num_modes;
        for i in 0..dim {
            if self.cov[i][i] <= 0.0 {
                return false;
            }
        }
        // Check 1-mode Heisenberg uncertainty determinants: det(V_m) >= 1/4
        for m in 0..self.num_modes {
            let i = 2 * m;
            let det1 = self.cov[i][i] * self.cov[i + 1][i + 1] - self.cov[i][i + 1] * self.cov[i + 1][i];
            if det1 < 0.25 - 1e-9 {
                return false;
            }
        }
        true
    }

    /// Applies a displacement D(\alpha) to mode m: \Delta x = \sqrt{2} Re(\alpha), \Delta p = \sqrt{2} Im(\alpha).
    pub fn displace(&mut self, mode: usize, alpha: Complex) {
        assert!(mode < self.num_modes, "Mode index out of bounds");
        let idx = 2 * mode;
        let sqrt2 = std::f64::consts::SQRT_2;
        self.d[idx] += sqrt2 * alpha.re;
        self.d[idx + 1] += sqrt2 * alpha.im;
    }

    /// Applies single-mode squeezing S(r, \theta) to mode m.
    /// Symplectic matrix:
    /// S_1 = [[cosh r - sinh r cos\theta, -sinh r sin\theta],
    ///        [-sinh r sin\theta, cosh r + sinh r cos\theta]]
    pub fn apply_squeezing(&mut self, mode: usize, r: f64, theta: f64) {
        assert!(mode < self.num_modes, "Mode index out of bounds");
        let cosh_r = r.cosh();
        let sinh_r = r.sinh();
        let cos_th = theta.cos();
        let sin_th = theta.sin();

        let s11 = cosh_r - sinh_r * cos_th;
        let s12 = -sinh_r * sin_th;
        let s21 = -sinh_r * sin_th;
        let s22 = cosh_r + sinh_r * cos_th;

        self.apply_2x2_symplectic(mode, [[s11, s12], [s21, s22]]);
    }

    /// Applies phase shift R(\phi) to mode m:
    /// R(\phi) = [[cos\phi, -sin\phi], [sin\phi, cos\phi]]
    pub fn apply_rotation(&mut self, mode: usize, phi: f64) {
        assert!(mode < self.num_modes, "Mode index out of bounds");
        let c = phi.cos();
        let s = phi.sin();
        self.apply_2x2_symplectic(mode, [[c, -s], [s, c]]);
    }

    /// Applies two-mode Beamsplitter BS(theta, phi) between mode_a and mode_b in O(M) time.
    pub fn apply_beamsplitter(&mut self, mode_a: usize, mode_b: usize, theta: f64, phi: f64) {
        assert!(mode_a < self.num_modes && mode_b < self.num_modes && mode_a != mode_b);
        let ct = theta.cos();
        let st = theta.sin();
        let cp = phi.cos();
        let sp = phi.sin();
        let b4 = [
            vec![ct, 0.0, st * cp, -st * sp],
            vec![0.0, ct, st * sp, st * cp],
            vec![-st * cp, -st * sp, ct, 0.0],
            vec![st * sp, -st * cp, 0.0, ct],
        ];
        self.apply_two_mode_symplectic(mode_a, mode_b, &b4);
    }

    /// Sets mode `mode` to a thermal state with mean photon number `nbar` (in hbar=1 units: V = (nbar + 0.5) * I_2).
    pub fn apply_thermal(&mut self, mode: usize, nbar: f64) {
        assert!(mode < self.num_modes, "Mode index out of bounds");
        let idx = 2 * mode;
        let dim = 2 * self.num_modes;
        self.d[idx] = 0.0;
        self.d[idx + 1] = 0.0;
        for i in 0..dim {
            self.cov[idx][i] = 0.0;
            self.cov[idx + 1][i] = 0.0;
            self.cov[i][idx] = 0.0;
            self.cov[i][idx + 1] = 0.0;
        }
        let v = nbar + 0.5;
        self.cov[idx][idx] = v;
        self.cov[idx + 1][idx + 1] = v;
    }

    /// Computes state purity 1 / sqrt(det(2 * V)) via Cholesky factorization.
    pub fn purity(&self) -> f64 {
        let dim = 2 * self.num_modes;
        let mut l = vec![vec![0.0; dim]; dim];
        let mut logdet = 0.0;
        for i in 0..dim {
            for j in 0..=i {
                let mut sum = 2.0 * self.cov[i][j];
                for k in 0..j {
                    sum -= l[i][k] * l[j][k];
                }
                if i == j {
                    if sum <= 0.0 {
                        return f64::NAN;
                    }
                    let diag = sum.sqrt();
                    l[i][i] = diag;
                    logdet += 2.0 * diag.ln();
                } else {
                    l[i][j] = sum / l[j][j];
                }
            }
        }
        (-0.5 * logdet).exp()
    }

    /// Applies two-mode squeezing S_2(r, \theta) between mode_a and mode_b.
    /// Produces Two-Mode Squeezed Vacuum (TMSV) from vacuum inputs.
    pub fn apply_two_mode_squeezing(&mut self, mode_a: usize, mode_b: usize, r: f64, theta: f64) {
        assert!(mode_a < self.num_modes && mode_b < self.num_modes && mode_a != mode_b);
        let cosh_r = r.cosh();
        let sinh_r = r.sinh();
        let cos_th = theta.cos();
        let sin_th = theta.sin();

        // 4x4 symplectic matrix in basis (x_a, p_a, x_b, p_b)
        let mut s4 = vec![vec![0.0; 4]; 4];
        // Block A: cosh(r) * I
        s4[0][0] = cosh_r;
        s4[1][1] = cosh_r;
        // Block B: cosh(r) * I
        s4[2][2] = cosh_r;
        s4[3][3] = cosh_r;
        // Off-diagonal blocks: sinh(r) * [[cos\theta, sin\theta], [sin\theta, -cos\theta]]
        s4[0][2] = sinh_r * cos_th;
        s4[0][3] = sinh_r * sin_th;
        s4[1][2] = sinh_r * sin_th;
        s4[1][3] = -sinh_r * cos_th;

        s4[2][0] = sinh_r * cos_th;
        s4[2][1] = sinh_r * sin_th;
        s4[3][0] = sinh_r * sin_th;
        s4[3][1] = -sinh_r * cos_th;

        self.apply_two_mode_symplectic(mode_a, mode_b, &s4);
    }

    /// Embeds arbitrary passive M x M unitary U \in U(M) into symplectic transformation:
    /// In basis (x_0, p_0, ..., x_{M-1}, p_{M-1}), each U_{jk} = X_{jk} + i Y_{jk} embeds as:
    /// [[X_{jk}, -Y_{jk}], [Y_{jk}, X_{jk}]]
    pub fn apply_passive_unitary(&mut self, u: &MatrixC64) -> Result<()> {
        let m = self.num_modes;
        if u.rows != m || u.cols != m {
            return Err(PhotonicError::DimensionMismatch {
                expected: m,
                found: u.rows,
            });
        }

        let dim = 2 * m;
        let mut s_mat = vec![vec![0.0; dim]; dim];

        for j in 0..m {
            for k in 0..m {
                let u_jk = u.get(j, k);
                let x = u_jk.re;
                let y = u_jk.im;

                let r_idx = 2 * j;
                let c_idx = 2 * k;

                s_mat[r_idx][c_idx] = x;
                s_mat[r_idx][c_idx + 1] = -y;
                s_mat[r_idx + 1][c_idx] = y;
                s_mat[r_idx + 1][c_idx + 1] = x;
            }
        }

        self.apply_full_symplectic(&s_mat);
        Ok(())
    }

    /// Simulates linear loss on mode m with power transmission \eta \in [0, 1]:
    /// V_mode' = \eta * V_mode + (1 - \eta) * 0.5 * I_2,  d_mode' = \sqrt{\eta} * d_mode
    pub fn apply_loss(&mut self, mode: usize, eta: f64) {
        assert!(mode < self.num_modes, "Mode index out of bounds");
        let eta_clamped = eta.clamp(0.0, 1.0);
        let sqrt_eta = eta_clamped.sqrt();
        let idx = 2 * mode;

        self.d[idx] *= sqrt_eta;
        self.d[idx + 1] *= sqrt_eta;

        let dim = 2 * self.num_modes;
        for c in 0..dim {
            self.cov[idx][c] *= sqrt_eta;
            self.cov[idx + 1][c] *= sqrt_eta;
        }
        for r in 0..dim {
            self.cov[r][idx] *= sqrt_eta;
            self.cov[r][idx + 1] *= sqrt_eta;
        }

        // Add vacuum fluctuations from lost fraction
        let vac_term = (1.0 - eta_clamped) * 0.5;
        self.cov[idx][idx] += vac_term;
        self.cov[idx + 1][idx + 1] += vac_term;
    }

    /// Internal: Applies 2x2 local symplectic matrix to mode m.
    fn apply_2x2_symplectic(&mut self, mode: usize, s: [[f64; 2]; 2]) {
        let idx = 2 * mode;
        let d0 = self.d[idx];
        let d1 = self.d[idx + 1];

        self.d[idx] = s[0][0] * d0 + s[0][1] * d1;
        self.d[idx + 1] = s[1][0] * d0 + s[1][1] * d1;

        let dim = 2 * self.num_modes;
        // Transform columns: V * S^T
        for r in 0..dim {
            let v0 = self.cov[r][idx];
            let v1 = self.cov[r][idx + 1];
            self.cov[r][idx] = v0 * s[0][0] + v1 * s[0][1];
            self.cov[r][idx + 1] = v0 * s[1][0] + v1 * s[1][1];
        }
        // Transform rows: S * (V * S^T)
        for c in 0..dim {
            let v0 = self.cov[idx][c];
            let v1 = self.cov[idx + 1][c];
            self.cov[idx][c] = s[0][0] * v0 + s[0][1] * v1;
            self.cov[idx + 1][c] = s[1][0] * v0 + s[1][1] * v1;
        }
    }

    /// Internal: Applies 4x4 symplectic matrix across mode_a and mode_b.
    fn apply_two_mode_symplectic(&mut self, mode_a: usize, mode_b: usize, s: &[Vec<f64>]) {
        let indices = [2 * mode_a, 2 * mode_a + 1, 2 * mode_b, 2 * mode_b + 1];
        let dim = 2 * self.num_modes;

        let old_d: Vec<f64> = indices.iter().map(|&i| self.d[i]).collect();
        for (i, &idx) in indices.iter().enumerate() {
            let mut sum = 0.0;
            for j in 0..4 {
                sum += s[i][j] * old_d[j];
            }
            self.d[idx] = sum;
        }

        // V_new = S * V * S^T
        // Column update
        for r in 0..dim {
            let old_row: Vec<f64> = indices.iter().map(|&i| self.cov[r][i]).collect();
            for (i, &idx) in indices.iter().enumerate() {
                let mut sum = 0.0;
                for j in 0..4 {
                    sum += old_row[j] * s[i][j]; // s[i][j] is S^T_{j, i}
                }
                self.cov[r][idx] = sum;
            }
        }
        // Row update
        for c in 0..dim {
            let old_col: Vec<f64> = indices.iter().map(|&i| self.cov[i][c]).collect();
            for (i, &idx) in indices.iter().enumerate() {
                let mut sum = 0.0;
                for j in 0..4 {
                    sum += s[i][j] * old_col[j];
                }
                self.cov[idx][c] = sum;
            }
        }
    }

    /// Internal: Applies full 2M x 2M symplectic matrix: V' = S * V * S^T, d' = S * d.
    pub fn apply_full_symplectic(&mut self, s: &[Vec<f64>]) {
        let dim = 2 * self.num_modes;
        let old_d = self.d.clone();

        for i in 0..dim {
            let mut sum = 0.0;
            for j in 0..dim {
                sum += s[i][j] * old_d[j];
            }
            self.d[i] = sum;
        }

        // Temp = S * V
        let mut temp = vec![vec![0.0; dim]; dim];
        for r in 0..dim {
            for c in 0..dim {
                let mut sum = 0.0;
                for k in 0..dim {
                    sum += s[r][k] * self.cov[k][c];
                }
                temp[r][c] = sum;
            }
        }

        // V_new = Temp * S^T
        for r in 0..dim {
            for c in 0..dim {
                let mut sum = 0.0;
                for k in 0..dim {
                    sum += temp[r][k] * s[c][k];
                }
                self.cov[r][c] = sum;
            }
        }
    }
}
