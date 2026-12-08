//! Wigner Quasi-Probability Phase-Space Distribution & Non-Gaussian State Synthesis.
//!
//! Evaluates the 2D Wigner function W(x, p) on continuous phase-space grids:
//! - Single-mode Gaussian states (vacuum, displaced, squeezed, thermal).
//! - Non-Gaussian Fock states |n> produced via photon subtraction / heralding on TMSV.
//! - Schrödinger cat states |alpha> \pm |-alpha>.
//! - Computes Wigner negativity volume \delta = \iint (|W(x, p)| - W(x, p)) dx dp
//!   as the golden metric of quantum non-Gaussianity required for universal fault-tolerant CV QPU.

use crate::gaussian::GaussianState;
use serde::{Deserialize, Serialize};
use std::f64::consts::PI;

/// 2D Wigner function evaluated on a phase-space grid (x, p).
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct WignerGrid2D {
    pub x: Vec<f64>,
    pub p: Vec<f64>,
    pub values: Vec<Vec<f64>>, // values[row_x][col_p]
    pub min_value: f64,
    pub max_value: f64,
    pub negativity_volume: f64,
}

impl WignerGrid2D {
    /// Constructs a WignerGrid2D from coordinate axes and values, automatically computing
    /// min, max, and Wigner negativity volume \delta.
    pub fn new(x: Vec<f64>, p: Vec<f64>, values: Vec<Vec<f64>>) -> Self {
        let nx = x.len();
        let np = p.len();
        assert_eq!(values.len(), nx);

        let mut min_val = f64::INFINITY;
        let mut max_val = f64::NEG_INFINITY;

        for row in &values {
            for &val in row {
                if val < min_val {
                    min_val = val;
                }
                if val > max_val {
                    max_val = val;
                }
            }
        }

        // Compute 2D integration dx * dp for negativity volume
        let dx = if nx > 1 { (x[nx - 1] - x[0]) / (nx - 1) as f64 } else { 1.0 };
        let dp = if np > 1 { (p[np - 1] - p[0]) / (np - 1) as f64 } else { 1.0 };
        let d_area = dx * dp;

        let mut neg_vol = 0.0;
        for r in 0..nx {
            for c in 0..np {
                let w = values[r][c];
                // \delta = \iint (|W| - W) dx dp
                if w < 0.0 {
                    neg_vol += 2.0 * (-w) * d_area;
                }
            }
        }

        Self {
            x,
            p,
            values,
            min_value: min_val,
            max_value: max_val,
            negativity_volume: neg_vol,
        }
    }

    /// Evaluates the 1D marginal spatial quadrature distribution P(x) = \int W(x, p) dp.
    pub fn marginal_x(&self) -> Vec<f64> {
        let np = self.p.len();
        let dp = if np > 1 { (self.p[np - 1] - self.p[0]) / (np - 1) as f64 } else { 1.0 };
        self.values
            .iter()
            .map(|row| row.iter().sum::<f64>() * dp)
            .collect()
    }

    /// Evaluates the 1D marginal momentum quadrature distribution P(p) = \int W(x, p) dx.
    pub fn marginal_p(&self) -> Vec<f64> {
        let nx = self.x.len();
        let np = self.p.len();
        let dx = if nx > 1 { (self.x[nx - 1] - self.x[0]) / (nx - 1) as f64 } else { 1.0 };
        let mut p_dist = vec![0.0; np];
        for c in 0..np {
            let mut sum = 0.0;
            for r in 0..nx {
                sum += self.values[r][c];
            }
            p_dist[c] = sum * dx;
        }
        p_dist
    }
}

/// Result of PNRD-heralded conditional non-Gaussian state synthesis on a lossy TMSV source.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct HeraldedWignerResult {
    pub grid: WignerGrid2D,
    pub heralding_probability: f64,
    pub signal_fock_distribution: Vec<f64>,
    pub origin_value: f64,
    pub negativity_volume: f64,
}

/// Evaluator for phase-space Wigner functions.
pub struct WignerEvaluator;

impl WignerEvaluator {
    /// Evaluates W(x, p) for mode `mode` of a GaussianState:
    /// W(x, p) = \frac{1}{2\pi \sqrt{\det V}} \exp\left( -\frac{1}{2} (\mathbf{r} - \mathbf{d})^T V^{-1} (\mathbf{r} - \mathbf{d}) \right)
    pub fn evaluate_gaussian_mode(
        state: &GaussianState,
        mode: usize,
        x_min: f64,
        x_max: f64,
        p_min: f64,
        p_max: f64,
        num_points: usize,
    ) -> WignerGrid2D {
        assert!(mode < state.num_modes, "Mode index out of range");
        let idx = 2 * mode;
        let d_x = state.d[idx];
        let d_p = state.d[idx + 1];

        let v11 = state.cov[idx][idx];
        let v12 = state.cov[idx][idx + 1];
        let v21 = state.cov[idx + 1][idx];
        let v22 = state.cov[idx + 1][idx + 1];

        let det_v = (v11 * v22 - v12 * v21).max(1e-12);
        let sqrt_det_v = det_v.sqrt();

        // Inverse of 2x2 matrix:
        // V^{-1} = (1 / det) * [[v22, -v12], [-v21, v11]]
        let inv11 = v22 / det_v;
        let inv12 = -v12 / det_v;
        let inv21 = -v21 / det_v;
        let inv22 = v11 / det_v;

        let norm_const = 1.0 / (2.0 * PI * sqrt_det_v);

        let mut x_vals = Vec::with_capacity(num_points);
        let mut p_vals = Vec::with_capacity(num_points);

        for step in 0..num_points {
            let frac = step as f64 / (num_points - 1).max(1) as f64;
            x_vals.push(x_min + (x_max - x_min) * frac);
            p_vals.push(p_min + (p_max - p_min) * frac);
        }

        let mut values = vec![vec![0.0; num_points]; num_points];

        for (r, &x) in x_vals.iter().enumerate() {
            let dx = x - d_x;
            for (c, &p) in p_vals.iter().enumerate() {
                let dp = p - d_p;
                let quad_form = dx * (inv11 * dx + inv12 * dp) + dp * (inv21 * dx + inv22 * dp);
                values[r][c] = norm_const * (-0.5 * quad_form).exp();
            }
        }

        WignerGrid2D::new(x_vals, p_vals, values)
    }

    /// Evaluates exact Wigner function for pure Fock state |n>:
    /// W_{|n>}(x, p) = \frac{(-1)^n}{\pi} L_n(2(x^2 + p^2)) e^{-(x^2 + p^2)}
    /// where L_n is the n-th Laguerre polynomial.
    /// For |1> (heralded single photon):
    /// W_{|1>}(x, p) = \frac{1}{\pi} (2(x^2 + p^2) - 1) e^{-(x^2 + p^2)}
    /// with negative central origin W(0, 0) = -1/\pi \approx -0.31831.
    pub fn evaluate_fock_state(
        n: usize,
        x_min: f64,
        x_max: f64,
        p_min: f64,
        p_max: f64,
        num_points: usize,
    ) -> WignerGrid2D {
        let mut x_vals = Vec::with_capacity(num_points);
        let mut p_vals = Vec::with_capacity(num_points);

        for step in 0..num_points {
            let frac = step as f64 / (num_points - 1).max(1) as f64;
            x_vals.push(x_min + (x_max - x_min) * frac);
            p_vals.push(p_min + (p_max - p_min) * frac);
        }

        let mut values = vec![vec![0.0; num_points]; num_points];
        let sign = if n % 2 == 1 { -1.0 } else { 1.0 };

        for (r, &x) in x_vals.iter().enumerate() {
            for (c, &p) in p_vals.iter().enumerate() {
                let r2 = x * x + p * p;
                let u = 2.0 * r2;
                let laguerre = Self::laguerre(n, u);
                let val = (sign / PI) * laguerre * (-r2).exp();
                values[r][c] = val;
            }
        }

        WignerGrid2D::new(x_vals, p_vals, values)
    }

    /// Evaluates Schrödinger cat state |\psi> = \mathcal{N} (|alpha> + sign * |-alpha>):
    /// sign = +1: Even cat state
    /// sign = -1: Odd cat state
    pub fn evaluate_cat_state(
        alpha: f64,
        sign: f64,
        x_min: f64,
        x_max: f64,
        p_min: f64,
        p_max: f64,
        num_points: usize,
    ) -> WignerGrid2D {
        let mut x_vals = Vec::with_capacity(num_points);
        let mut p_vals = Vec::with_capacity(num_points);

        for step in 0..num_points {
            let frac = step as f64 / (num_points - 1).max(1) as f64;
            x_vals.push(x_min + (x_max - x_min) * frac);
            p_vals.push(p_min + (p_max - p_min) * frac);
        }

        let mut values = vec![vec![0.0; num_points]; num_points];
        let a2 = alpha * alpha;
        // Normalization: <\psi|\psi> = 2(1 + sign * e^{-2|\alpha|^2})
        let norm_factor = 2.0 * (1.0 + sign * (-2.0 * a2).exp()).max(1e-12);

        let sqrt2 = std::f64::consts::SQRT_2;
        let x0 = sqrt2 * alpha; // Real displacement along x quadrature

        for (r, &x) in x_vals.iter().enumerate() {
            for (c, &p) in p_vals.iter().enumerate() {
                // Wigner function of cat state has two Gaussian peaks and an oscillatory interference term
                let g_plus = (-((x - x0).powi(2) + p.powi(2))).exp();
                let g_minus = (-((x + x0).powi(2) + p.powi(2))).exp();
                let interference = 2.0 * sign * (-(x.powi(2) + p.powi(2))).exp() * (2.0 * sqrt2 * alpha * p).cos();

                let w = (1.0 / (PI * norm_factor)) * (g_plus + g_minus + interference);
                values[r][c] = w;
            }
        }

        WignerGrid2D::new(x_vals, p_vals, values)
    }

    /// Evaluates Laguerre polynomial L_n(u) via standard 3-term recurrence:
    /// (k+1) L_{k+1}(u) = (2k + 1 - u) L_k(u) - k L_{k-1}(u)
    fn laguerre(n: usize, u: f64) -> f64 {
        if n == 0 {
            return 1.0;
        }
        if n == 1 {
            return 1.0 - u;
        }
        let mut l_prev = 1.0;
        let mut l_curr = 1.0 - u;

        for k in 1..n {
            let k_f = k as f64;
            let l_next = ((2.0 * k_f + 1.0 - u) * l_curr - k_f * l_prev) / (k_f + 1.0);
            l_prev = l_curr;
            l_curr = l_next;
        }

        l_curr
    }

    #[inline]
    fn binomial_prob(n: usize, k: usize, eta: f64) -> f64 {
        if k > n {
            return 0.0;
        }
        let mut comb = 1.0f64;
        for i in 0..k {
            comb *= (n - i) as f64 / (i + 1) as f64;
        }
        comb * eta.powi(k as i32) * (1.0 - eta).powi((n - k) as i32)
    }

    /// Evaluates the exact non-Gaussian Wigner distribution of a heralded signal state obtained by
    /// detecting `herald_photons` in the idler arm of a lossy Two-Mode Squeezed Vacuum (TMSV):
    /// - Squeezing parameter `r`
    /// - Signal channel transmission `eta_s` in (0, 1]
    /// - Idler channel + detector efficiency `eta_i` in (0, 1]
    /// Validated against the exact 50% efficiency quantum Wigner negativity threshold at r -> 0.
    pub fn heralded_tmsv_wigner(
        r_squeeze: f64,
        eta_signal: f64,
        eta_idler: f64,
        herald_photons: usize,
        n_cutoff: usize,
        x_min: f64,
        x_max: f64,
        p_min: f64,
        p_max: f64,
        num_points: usize,
    ) -> HeraldedWignerResult {
        let cutoff = n_cutoff.max(herald_photons + 8);
        let eta_s = eta_signal.clamp(0.0, 1.0);
        let eta_i = eta_idler.clamp(0.0, 1.0);
        let cosh_r = r_squeeze.cosh();
        let tanh_r = r_squeeze.tanh();
        let inv_cosh2 = 1.0 / (cosh_r * cosh_r);

        // Two-mode photon-pair prior probabilities p_pair(n) = tanh^(2n)(r) / cosh^2(r)
        let mut p_pair = vec![0.0; cutoff + 1];
        for n in 0..=cutoff {
            p_pair[n] = inv_cosh2 * tanh_r.powi(2 * n as i32);
        }

        // Heralding probability P(m_h) = sum_{n >= m_h} p_pair(n) * Binom(n, m_h, eta_i)
        let mut p_herald = 0.0;
        for n in herald_photons..=cutoff {
            p_herald += p_pair[n] * Self::binomial_prob(n, herald_photons, eta_i);
        }
        let norm = p_herald.max(1e-30);

        // Signal Fock diagonal density matrix rho_s[m_s]
        let mut signal_probs = vec![0.0; cutoff + 1];
        for m_s in 0..=cutoff {
            let n_start = m_s.max(herald_photons);
            let mut sum = 0.0;
            for n in n_start..=cutoff {
                sum += p_pair[n]
                    * Self::binomial_prob(n, herald_photons, eta_i)
                    * Self::binomial_prob(n, m_s, eta_s);
            }
            signal_probs[m_s] = sum / norm;
        }

        let mut x_vals = Vec::with_capacity(num_points);
        let mut p_vals = Vec::with_capacity(num_points);
        for step in 0..num_points {
            let frac = step as f64 / (num_points - 1).max(1) as f64;
            x_vals.push(x_min + (x_max - x_min) * frac);
            p_vals.push(p_min + (p_max - p_min) * frac);
        }

        let mut values = vec![vec![0.0; num_points]; num_points];
        for (r, &x) in x_vals.iter().enumerate() {
            for (c, &p) in p_vals.iter().enumerate() {
                let r2 = x * x + p * p;
                let u = 2.0 * r2;
                let exp_term = (-r2).exp() / PI;

                // Accumulate W(x,p) = sum_n rho_s[n] * (-1)^n / pi * L_n(2 r^2) * exp(-r^2)
                let mut w_val = 0.0;
                for n in 0..=cutoff {
                    let pn = signal_probs[n];
                    if pn < 1e-15 {
                        continue;
                    }
                    let sign = if n % 2 == 1 { -1.0 } else { 1.0 };
                    w_val += pn * sign * Self::laguerre(n, u) * exp_term;
                }
                values[r][c] = w_val;
            }
        }

        // Exact origin value W(0, 0) = (1 / pi) * sum_n (-1)^n rho_s[n]
        let origin_value: f64 = signal_probs
            .iter()
            .enumerate()
            .map(|(n, &pn)| if n % 2 == 1 { -pn } else { pn })
            .sum::<f64>()
            / PI;

        let grid = WignerGrid2D::new(x_vals, p_vals, values);
        let neg = grid.negativity_volume;

        HeraldedWignerResult {
            grid,
            heralding_probability: p_herald,
            signal_fock_distribution: signal_probs,
            origin_value,
            negativity_volume: neg,
        }
    }
}
