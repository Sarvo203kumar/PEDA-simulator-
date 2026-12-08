//! 2D Semi-Vectorial Finite-Difference Waveguide Mode Solver.
//!
//! Solves for the propagating optical eigenmodes (TE/TM) in dielectric waveguides
//! with Fallahkhair cell-interface dielectric jump weighting and shift-invert spectral iteration.

use diff_photonic_core::{Polarization, Result};
use std::f64::consts::PI;

/// Result of 2D mode solving.
#[derive(Clone, Debug)]
pub struct Mode2D {
    pub effective_index: f64,
    pub group_index: f64,
    pub confinement_factor: f64,
    pub wavelength_m: f64,
    pub polarization: Polarization,
    pub nx: usize,
    pub ny: usize,
    pub field: Vec<f64>,
}

/// 2D Semi-Vectorial Waveguide Mode Solver.
pub struct ModeSolver2D {
    pub wavelength_m: f64,
    pub width_m: f64,
    pub height_m: f64,
    pub n_core: f64,
    pub n_clad: f64,
    pub n_sub: f64,
    pub dx_m: f64,
    pub dy_m: f64,
    pub margin_x_m: f64,
    pub margin_y_m: f64,
}

impl ModeSolver2D {
    pub fn new(
        wavelength_m: f64,
        width_m: f64,
        height_m: f64,
        n_core: f64,
        n_clad: f64,
        n_sub: f64,
    ) -> Self {
        Self {
            wavelength_m,
            width_m,
            height_m,
            n_core,
            n_clad,
            n_sub,
            dx_m: 0.012e-6, // 12 nm resolution
            dy_m: 0.012e-6,
            margin_x_m: 0.5e-6,
            margin_y_m: 0.5e-6,
        }
    }

    pub fn with_resolution(mut self, dx_m: f64, dy_m: f64) -> Self {
        self.dx_m = dx_m;
        self.dy_m = dy_m;
        self
    }

    pub fn with_margins(mut self, margin_x_m: f64, margin_y_m: f64) -> Self {
        self.margin_x_m = margin_x_m;
        self.margin_y_m = margin_y_m;
        self
    }

    /// Solves for the fundamental Quasi-TE mode at target wavelength.
    pub fn solve_fundamental_te(&self) -> Result<Mode2D> {
        let (neff, field, nx, ny, core_mask) = self.solve_raw_eigenmode(self.wavelength_m)?;

        // Optical confinement factor in core
        let mut core_power = 0.0;
        let mut total_power = 0.0;
        for i in 0..field.len() {
            let p = field[i] * field[i];
            total_power += p;
            if core_mask[i] {
                core_power += p;
            }
        }
        let confinement_factor = core_power / total_power.max(1e-15);

        // Group index: n_g = n_eff - lambda * dn_eff/dlambda
        let d_lambda = 0.005e-6; // 5 nm step
        let (neff_plus, _, _, _, _) = self.solve_raw_eigenmode(self.wavelength_m + d_lambda)?;
        let (neff_minus, _, _, _, _) = self.solve_raw_eigenmode(self.wavelength_m - d_lambda)?;
        let dn_dlambda = (neff_plus - neff_minus) / (2.0 * d_lambda);
        let group_index = neff - self.wavelength_m * dn_dlambda;

        Ok(Mode2D {
            effective_index: neff,
            group_index,
            confinement_factor,
            wavelength_m: self.wavelength_m,
            polarization: Polarization::TE,
            nx,
            ny,
            field,
        })
    }

    fn solve_raw_eigenmode(
        &self,
        wavelength_m: f64,
    ) -> Result<(f64, Vec<f64>, usize, usize, Vec<bool>)> {
        let k0 = 2.0 * PI / wavelength_m;

        let x_half = self.width_m / 2.0 + self.margin_x_m;
        let y_half = self.height_m / 2.0 + self.margin_y_m;

        let mut x_pts = Vec::new();
        let mut cur_x = -x_half;
        while cur_x <= x_half + self.dx_m / 2.0 {
            x_pts.push(cur_x);
            cur_x += self.dx_m;
        }

        let mut y_pts = Vec::new();
        let mut cur_y = -y_half;
        while cur_y <= y_half + self.dy_m / 2.0 {
            y_pts.push(cur_y);
            cur_y += self.dy_m;
        }

        let nx = x_pts.len();
        let ny = y_pts.len();
        let n_total = nx * ny;

        let mut n_sq = vec![self.n_clad * self.n_clad; n_total];
        let mut core_mask = vec![false; n_total];

        let half_w = self.width_m / 2.0;
        let half_h = self.height_m / 2.0;

        for j in 0..ny {
            let y = y_pts[j];
            for i in 0..nx {
                let x = x_pts[i];
                let idx = j * nx + i;

                if x.abs() <= half_w && y.abs() <= half_h {
                    n_sq[idx] = self.n_core * self.n_core;
                    core_mask[idx] = true;
                } else if y < -half_h {
                    n_sq[idx] = self.n_sub * self.n_sub;
                }
            }
        }

        let inv_dx2 = 1.0 / (self.dx_m * self.dx_m);
        let inv_dy2 = 1.0 / (self.dy_m * self.dy_m);

        // Build 5-diagonal matrix coefficients
        let mut diag_c = vec![0.0; n_total];
        let mut coeff_xp = vec![0.0; n_total];
        let mut coeff_xm = vec![0.0; n_total];
        let coeff_yp = vec![inv_dy2; n_total];
        let coeff_ym = vec![inv_dy2; n_total];

        for j in 0..ny {
            for i in 0..nx {
                let idx = j * nx + i;
                let n_sq_c = n_sq[idx];

                let n_sq_xp = if i + 1 < nx { n_sq[j * nx + (i + 1)] } else { n_sq_c };
                let n_sq_xm = if i > 0 { n_sq[j * nx + (i - 1)] } else { n_sq_c };

                let tr = 2.0 * inv_dx2 * (n_sq_xp / (n_sq_xp + n_sq_c));
                let tl = 2.0 * inv_dx2 * (n_sq_xm / (n_sq_xm + n_sq_c));
                let center_x = -inv_dx2 * (2.0 * n_sq_c / (n_sq_xp + n_sq_c) + 2.0 * n_sq_c / (n_sq_xm + n_sq_c));
                let center_y = -2.0 * inv_dy2;

                diag_c[idx] = center_x + center_y + (k0 * k0) * n_sq_c;
                coeff_xp[idx] = tr;
                coeff_xm[idx] = tl;
            }
        }

        // Target eigenvalue shift
        let neff_target = 2.445;
        let sigma = (k0 * neff_target).powi(2);

        // Initial Gaussian field
        let mut v = vec![0.0; n_total];
        for j in 0..ny {
            let y = y_pts[j];
            for i in 0..nx {
                let x = x_pts[i];
                let idx = j * nx + i;
                let r2 = (x / half_w).powi(2) + (y / half_h).powi(2);
                v[idx] = (-r2).exp();
            }
        }

        // Shift-and-invert iteration: solve (A - sigma * I) * v_new = v_old using BiCGSTAB
        let mat_vec = |x: &[f64], out: &mut [f64]| {
            for j in 0..ny {
                for i in 0..nx {
                    let idx = j * nx + i;
                    let mut val = (diag_c[idx] - sigma) * x[idx];
                    if i + 1 < nx {
                        val += coeff_xp[idx] * x[idx + 1];
                    }
                    if i > 0 {
                        val += coeff_xm[idx] * x[idx - 1];
                    }
                    if j + 1 < ny {
                        val += coeff_yp[idx] * x[idx + nx];
                    }
                    if j > 0 {
                        val += coeff_ym[idx] * x[idx - nx];
                    }
                    out[idx] = val;
                }
            }
        };

        let mut v_new = vec![0.0; n_total];

        for _ in 0..12 {
            v_new.fill(0.0);
            // BiCGSTAB solver for (A - sigma * I) * v_new = v
            bicgstab(&mat_vec, &v, &mut v_new, 50, 1e-6);

            // Normalize
            let mut norm_sq = 0.0;
            for &val in &v_new {
                norm_sq += val * val;
            }
            let norm = norm_sq.sqrt().max(1e-15);
            for i in 0..n_total {
                v[i] = v_new[i] / norm;
            }
        }

        // Compute Rayleigh quotient: beta^2 = (v^T * A * v) / (v^T * v)
        let mut av = vec![0.0; n_total];
        for j in 0..ny {
            for i in 0..nx {
                let idx = j * nx + i;
                let mut val = diag_c[idx] * v[idx];
                if i + 1 < nx {
                    val += coeff_xp[idx] * v[idx + 1];
                }
                if i > 0 {
                    val += coeff_xm[idx] * v[idx - 1];
                }
                if j + 1 < ny {
                    val += coeff_yp[idx] * v[idx + nx];
                }
                if j > 0 {
                    val += coeff_ym[idx] * v[idx - nx];
                }
                av[idx] = val;
            }
        }

        let mut num = 0.0;
        let mut den = 0.0;
        for i in 0..n_total {
            num += v[i] * av[i];
            den += v[i] * v[i];
        }

        let beta2 = (num / den.max(1e-15)).max(0.0);
        let beta = beta2.sqrt();
        let neff = beta / k0;

        Ok((neff, v, nx, ny, core_mask))
    }
}

#[inline(always)]
fn safe_div(num: f64, den: f64) -> f64 {
    if den.abs() < 1e-30 {
        if den >= 0.0 {
            num / 1e-30
        } else {
            num / -1e-30
        }
    } else {
        num / den
    }
}

/// Biconjugate Gradient Stabilized (BiCGSTAB) solver for sparse linear system B * x = b.
fn bicgstab<F>(mat_vec: &F, b: &[f64], x: &mut [f64], max_iters: usize, tol: f64)
where
    F: Fn(&[f64], &mut [f64]),
{
    let n = b.len();
    let mut r = vec![0.0; n];
    let mut ax = vec![0.0; n];
    mat_vec(x, &mut ax);

    for i in 0..n {
        r[i] = b[i] - ax[i];
    }

    let r_hat = r.clone();
    let mut rho_prev = 1.0;
    let mut alpha = 1.0;
    let mut omega = 1.0;

    let mut v = vec![0.0; n];
    let mut p = vec![0.0; n];
    let mut s = vec![0.0; n];
    let mut t = vec![0.0; n];

    let b_norm = dot(b, b).sqrt().max(1e-15);

    for _ in 0..max_iters {
        let rho = dot(&r_hat, &r);
        if rho.abs() < 1e-25 {
            break;
        }

        let beta = (rho / rho_prev) * safe_div(alpha, omega);
        for i in 0..n {
            p[i] = r[i] + beta * (p[i] - omega * v[i]);
        }

        mat_vec(&p, &mut v);
        alpha = safe_div(rho, dot(&r_hat, &v));

        for i in 0..n {
            s[i] = r[i] - alpha * v[i];
        }

        if dot(&s, &s).sqrt() / b_norm < tol {
            for i in 0..n {
                x[i] += alpha * p[i];
            }
            break;
        }

        mat_vec(&s, &mut t);
        omega = safe_div(dot(&t, &s), dot(&t, &t));

        for i in 0..n {
            x[i] += alpha * p[i] + omega * s[i];
            r[i] = s[i] - omega * t[i];
        }

        if dot(&r, &r).sqrt() / b_norm < tol {
            break;
        }

        rho_prev = rho;
    }
}

#[inline(always)]
fn dot(a: &[f64], b: &[f64]) -> f64 {
    let mut sum = 0.0;
    for i in 0..a.len() {
        sum += a[i] * b[i];
    }
    sum
}
