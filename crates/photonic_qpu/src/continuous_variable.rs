//! Continuous-Variable (CV) Photonic Quantum Simulation & Squeezed Light Engine.
//! Models Gaussian quantum states in phase space (x, p quadratures), Covariance matrices,
//! Squeezing operators S(r), Displacement D(alpha), and Wigner quasi-probability distributions.

use std::f64::consts::PI;

/// A multi-mode Gaussian quantum state characterized by its displacement vector (d)
/// and covariance matrix (sigma) over optical quadratures [x_0, p_0, x_1, p_1, ...].
#[derive(Clone, Debug)]
pub struct GaussianState {
    pub modes: usize,
    pub displacement: Vec<f64>,  // Length 2m
    pub covariance: Vec<f64>,    // (2m x 2m) matrix stored in row-major order
}

impl GaussianState {
    /// Creates the multi-mode quantum vacuum state |0>_m:
    /// Displacement is zero, and covariance is shot-noise limited (sigma = 0.5 * I).
    pub fn vacuum(modes: usize) -> Self {
        let dim = 2 * modes;
        let displacement = vec![0.0; dim];
        let mut covariance = vec![0.0; dim * dim];
        for i in 0..dim {
            covariance[i * dim + i] = 0.5; // Vacuum shot-noise variance (hbar = 1)
        }
        Self {
            modes,
            displacement,
            covariance,
        }
    }

    #[inline(always)]
    pub fn get_cov(&self, r: usize, c: usize) -> f64 {
        let dim = 2 * self.modes;
        self.covariance[r * dim + c]
    }

    #[inline(always)]
    pub fn set_cov(&mut self, r: usize, c: usize, val: f64) {
        let dim = 2 * self.modes;
        self.covariance[r * dim + c] = val;
    }

    /// Applies single-mode quadrature squeezing S(r, theta) on mode m.
    /// Squeezes variance below the shot-noise limit (e.g. r = 0.575 gives ~5 dB squeezing).
    pub fn apply_squeezing(&mut self, mode: usize, r: f64, theta: f64) {
        let x_idx = 2 * mode;
        let p_idx = 2 * mode + 1;

        // Symplectic transformation S = R(theta/2) * diag(e^-r, e^r) * R(-theta/2)
        let cos_t = (theta / 2.0).cos();
        let sin_t = (theta / 2.0).sin();
        let exp_neg_r = (-r).exp();
        let exp_pos_r = r.exp();

        let s00 = cos_t * cos_t * exp_neg_r + sin_t * sin_t * exp_pos_r;
        let s01 = cos_t * sin_t * (exp_neg_r - exp_pos_r);
        let s10 = s01;
        let s11 = sin_t * sin_t * exp_neg_r + cos_t * cos_t * exp_pos_r;

        self.apply_2x2_symplectic(x_idx, p_idx, s00, s01, s10, s11);
    }

    /// Applies coherent displacement D(alpha) where alpha = |alpha| * e^(i * phi).
    pub fn apply_displacement(&mut self, mode: usize, alpha_re: f64, alpha_im: f64) {
        let x_idx = 2 * mode;
        let p_idx = 2 * mode + 1;
        // In hbar = 1 normalization: x = sqrt(2)*Re(alpha), p = sqrt(2)*Im(alpha)
        self.displacement[x_idx] += 2.0f64.sqrt() * alpha_re;
        self.displacement[p_idx] += 2.0f64.sqrt() * alpha_im;
    }

    /// Applies optical phase shift R(phi) on mode m: rotates phase space by angle phi.
    pub fn apply_phase_shift(&mut self, mode: usize, phi: f64) {
        let x_idx = 2 * mode;
        let p_idx = 2 * mode + 1;
        let cos_p = phi.cos();
        let sin_p = phi.sin();
        self.apply_2x2_symplectic(x_idx, p_idx, cos_p, -sin_p, sin_p, cos_p);
    }

    /// Applies 50:50 continuous-variable Beam Splitter coupling between mode_a and mode_b.
    pub fn apply_beam_splitter_5050(&mut self, mode_a: usize, mode_b: usize) {
        let inv_sqrt2 = 1.0 / 2.0f64.sqrt();
        let dim = 2 * self.modes;

        // Build 4x4 symplectic block for (xa, pa, xb, pb)
        let mut symp_full = vec![0.0; dim * dim];
        for i in 0..dim {
            symp_full[i * dim + i] = 1.0;
        }

        let indices = [2 * mode_a, 2 * mode_a + 1, 2 * mode_b, 2 * mode_b + 1];
        let bs_block = [
            [inv_sqrt2, 0.0, -inv_sqrt2, 0.0],
            [0.0, inv_sqrt2, 0.0, -inv_sqrt2],
            [inv_sqrt2, 0.0, inv_sqrt2, 0.0],
            [0.0, inv_sqrt2, 0.0, inv_sqrt2],
        ];

        for i in 0..4 {
            for j in 0..4 {
                symp_full[indices[i] * dim + indices[j]] = bs_block[i][j];
            }
        }

        self.transform_by_symplectic(&symp_full);
    }

    fn apply_2x2_symplectic(&mut self, i0: usize, i1: usize, s00: f64, s01: f64, s10: f64, s11: f64) {
        let dim = 2 * self.modes;
        let mut s_full = vec![0.0; dim * dim];
        for i in 0..dim {
            s_full[i * dim + i] = 1.0;
        }
        s_full[i0 * dim + i0] = s00;
        s_full[i0 * dim + i1] = s01;
        s_full[i1 * dim + i0] = s10;
        s_full[i1 * dim + i1] = s11;

        self.transform_by_symplectic(&s_full);
    }

    fn transform_by_symplectic(&mut self, s: &[f64]) {
        let dim = 2 * self.modes;
        // Transform displacement: d' = S * d
        let mut d_prime = vec![0.0; dim];
        for i in 0..dim {
            for j in 0..dim {
                d_prime[i] += s[i * dim + j] * self.displacement[j];
            }
        }
        self.displacement = d_prime;

        // Transform covariance: sigma' = S * sigma * S^T
        // Step 1: temp = S * sigma
        let mut temp = vec![0.0; dim * dim];
        for i in 0..dim {
            for k in 0..dim {
                let s_ik = s[i * dim + k];
                if s_ik == 0.0 { continue; }
                for j in 0..dim {
                    temp[i * dim + j] += s_ik * self.covariance[k * dim + j];
                }
            }
        }

        // Step 2: sigma' = temp * S^T
        let mut sig_prime = vec![0.0; dim * dim];
        for i in 0..dim {
            for k in 0..dim {
                let t_ik = temp[i * dim + k];
                if t_ik == 0.0 { continue; }
                for j in 0..dim {
                    sig_prime[i * dim + j] += t_ik * s[j * dim + k]; // s^T[k, j] = s[j, k]
                }
            }
        }
        self.covariance = sig_prime;
    }

    /// Calculates squeezing in decibels (dB) on mode m.
    /// Returns (squeezing_db, anti_squeezing_db).
    pub fn get_squeezing_db(&self, mode: usize) -> (f64, f64) {
        let x_idx = 2 * mode;
        let p_idx = 2 * mode + 1;
        let var_x = self.get_cov(x_idx, x_idx);
        let var_p = self.get_cov(p_idx, p_idx);

        let min_var = var_x.min(var_p);
        let max_var = var_x.max(var_p);

        // Shot noise is 0.5
        let sqz_db = -10.0 * (min_var / 0.5).log10();
        let anti_sqz_db = 10.0 * (max_var / 0.5).log10();
        (sqz_db, anti_sqz_db)
    }

    /// Evaluates the 2D Wigner quasi-probability distribution W(x, p) for mode m.
    pub fn wigner(&self, mode: usize, x: f64, p: f64) -> f64 {
        let x_idx = 2 * mode;
        let p_idx = 2 * mode + 1;

        let dx = x - self.displacement[x_idx];
        let dp = p - self.displacement[p_idx];

        let s00 = self.get_cov(x_idx, x_idx);
        let s01 = self.get_cov(x_idx, p_idx);
        let s10 = self.get_cov(p_idx, x_idx);
        let s11 = self.get_cov(p_idx, p_idx);

        let det = s00 * s11 - s01 * s10;
        if det <= 0.0 {
            return 0.0;
        }

        let inv00 = s11 / det;
        let inv01 = -s01 / det;
        let inv10 = -s10 / det;
        let inv11 = s00 / det;

        let exponent = -0.5 * (dx * (inv00 * dx + inv01 * dp) + dp * (inv10 * dx + inv11 * dp));
        (1.0 / (2.0 * PI * det.sqrt())) * exponent.exp()
    }

    /// Renders an interactive 2D ASCII phase-space Wigner distribution contour plot!
    pub fn render_wigner_ascii(&self, mode: usize, span: f64, grid_size: usize) -> String {
        let chars = [' ', '░', '▒', '▓', '█'];
        let mut out = String::new();

        out.push_str(&format!(
            "  Phase-Space Wigner Distribution W(x, p) for Mode {} (Range [-{:.1}, +{:.1}]):\n",
            mode, span, span
        ));
        out.push_str("       +p (momentum quadrature)\n");
        out.push_str("       ▲\n");

        let mut max_val = 1e-9f64;
        for gy in 0..grid_size {
            let p = span - 2.0 * span * (gy as f64) / ((grid_size - 1) as f64);
            for gx in 0..grid_size {
                let x = -span + 2.0 * span * (gx as f64) / ((grid_size - 1) as f64);
                let w = self.wigner(mode, x, p);
                if w > max_val { max_val = w; }
            }
        }

        for gy in 0..grid_size {
            let p = span - 2.0 * span * (gy as f64) / ((grid_size - 1) as f64);
            if gy == grid_size / 2 {
                out.push_str("  0.0 ─┼ ");
            } else {
                out.push_str(&format!(" {:4.1} │ ", p));
            }

            for gx in 0..grid_size {
                let x = -span + 2.0 * span * (gx as f64) / ((grid_size - 1) as f64);
                let w = self.wigner(mode, x, p);
                let normalized = (w / max_val).clamp(0.0, 1.0);
                let idx = ((normalized * (chars.len() - 1) as f64).round() as usize).min(chars.len() - 1);
                out.push(chars[idx]);
                out.push(chars[idx]); // Double character for aspect ratio
            }
            out.push('\n');
        }

        out.push_str("       └─────────────────────────────► +x (position quadrature)\n");
        out
    }
}
