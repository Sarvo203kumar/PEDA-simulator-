//! Eigenmode Expansion (EME) Solver with Redheffer Star Products.
//!
//! Solves longitudinally varying photonic structures (adiabatic tapers, MMIs, spot-size converters)
//! by decomposing the device into z-invariant dielectric slices, computing exact modal bases via
//! symmetric tridiagonal QL eigendecomposition, matching tangential power waves at interfaces,
//! and cascading segment S-matrices via unconditionally stable Redheffer star products.

use diff_photonic_core::{Complex, MatrixC64, PhotonicError, Result};
use serde::{Deserialize, Serialize};
use std::f64::consts::PI;

/// Specification of a single z-invariant slab segment along propagation axis z.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct EmeSegment {
    pub length_m: f64,
    pub core_width_m: f64,
    pub n_core: f64,
    pub n_clad: f64,
    /// Optional bend radius [m] for conformal transformation n_eq(x) = n(x) * (1 + x / R).
    #[serde(default)]
    pub bend_radius_m: Option<f64>,
}

impl EmeSegment {
    pub fn new(length_m: f64, core_width_m: f64, n_core: f64, n_clad: f64) -> Self {
        Self {
            length_m,
            core_width_m,
            n_core,
            n_clad,
            bend_radius_m: None,
        }
    }

    pub fn with_bend_radius(mut self, radius_m: f64) -> Self {
        self.bend_radius_m = Some(radius_m);
        self
    }
}

/// Comparison result between tight circular bend and equal-footprint Euler bend via conformal EME.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct BendEmeComparison {
    pub effective_radius_um: f64,
    pub circular_transmission: f64,
    pub euler_transmission: f64,
    pub circular_loss_db: f64,
    pub euler_loss_db: f64,
    pub circular_higher_order_crosstalk: f64,
    pub euler_higher_order_crosstalk: f64,
}

/// Modal basis solved on a 1D transverse slab cross-section.
#[derive(Clone, Debug)]
pub struct SlabModalBasis {
    pub betas: Vec<Complex>,      // Complex propagation constants [rad/m], length K
    pub beta_sq: Vec<f64>,        // Real eigenvalues beta^2, length K
    pub profiles: Vec<Vec<f64>>,  // Orthonormal mode profiles profiles[mode][grid_i], shape K x N
    pub num_propagating: usize,
}

/// Result of full EME cascaded simulation.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct EmeResult {
    pub num_modes: usize,
    pub num_segments: usize,
    pub num_propagating_in: usize,
    pub num_propagating_out: usize,
    pub fundamental_transmission: f64, // |S21[0, 0]|^2
    pub fundamental_reflection: f64,   // |S11[0, 0]|^2
    pub fundamental_phase_rad: f64,    // arg(S21[0, 0])
    pub total_transmission_from_fundamental: f64, // sum_{m in prop_out} |S21[m, 0]|^2
    pub total_reflection_from_fundamental: f64,   // sum_{m in prop_in}  |S11[m, 0]|^2
    pub propagating_unitarity_error: f64,
    pub s_matrix: MatrixC64, // 2K x 2K scattering matrix in [left_out; right_out] = S [left_in; right_in]
}

/// Pure-Rust Eigenmode Expansion (EME) Simulator.
#[derive(Clone, Debug)]
pub struct EmeSolver {
    pub wavelength_m: f64,
    pub domain_width_m: f64,
    pub num_grid_points: usize,
    pub num_modes: usize,
}

impl EmeSolver {
    pub fn new(
        wavelength_m: f64,
        domain_width_m: f64,
        num_grid_points: usize,
        num_modes: usize,
    ) -> Self {
        let n = num_grid_points.max(16);
        let k = num_modes.min(n).max(1);
        Self {
            wavelength_m,
            domain_width_m,
            num_grid_points: n,
            num_modes: k,
        }
    }

    /// Generates a linear or parabolic adiabatic taper sliced into `num_slices` EME segments.
    pub fn build_taper_segments(
        total_length_m: f64,
        width_start_m: f64,
        width_end_m: f64,
        n_core: f64,
        n_clad: f64,
        num_slices: usize,
    ) -> Vec<EmeSegment> {
        let slices = num_slices.max(1);
        let dz = total_length_m / slices as f64;
        (0..slices)
            .map(|i| {
                let frac = if slices == 1 {
                    0.5
                } else {
                    (i as f64 + 0.5) / slices as f64
                };
                let w = width_start_m + (width_end_m - width_start_m) * frac;
                EmeSegment::new(dz, w, n_core, n_clad)
            })
            .collect()
    }

    /// Solves the 1D slab Helmholtz operator d^2 phi / dx^2 + k0^2 n(x)^2 phi = beta^2 phi
    /// via exact implicit QL tridiagonal eigendecomposition in pure Rust.
    pub fn solve_slab_modes(&self, seg: &EmeSegment) -> Result<SlabModalBasis> {
        let n = self.num_grid_points;
        let dx = self.domain_width_m / (n - 1).max(1) as f64;
        let k0 = 2.0 * PI / self.wavelength_m;
        let inv_dx2 = 1.0 / (dx * dx);

        let mut diag = vec![0.0; n];
        let mut off = vec![0.0; n];

        for i in 0..n {
            let x = (i as f64 - 0.5 * (n - 1) as f64) * dx;
            let n_base = if x.abs() <= 0.5 * seg.core_width_m {
                seg.n_core
            } else {
                seg.n_clad
            };
            let n_val = match seg.bend_radius_m {
                Some(r) if r.abs() > 1e-9 => n_base * (1.0 + x / r).max(0.2),
                _ => n_base,
            };
            diag[i] = -2.0 * inv_dx2 + (k0 * n_val).powi(2);
            if i > 0 {
                off[i] = inv_dx2;
            }
        }

        // Eigenvector matrix initialized to identity (column-major flattened or row-major Z[row][col])
        let (evals, evecs) = tridiag_ql_eigen(&mut diag, &mut off)?;

        // Sort eigenvalues in descending order (largest beta^2 first -> fundamental guided mode)
        let mut order: Vec<usize> = (0..n).collect();
        order.sort_by(|&a, &b| evals[b].partial_cmp(&evals[a]).unwrap_or(std::cmp::Ordering::Equal));

        let k = self.num_modes;
        let mut betas = Vec::with_capacity(k);
        let mut beta_sq = Vec::with_capacity(k);
        let mut profiles = Vec::with_capacity(k);
        let mut num_propagating = 0;

        for &mode_idx in order.iter().take(k) {
            let b2 = evals[mode_idx];
            beta_sq.push(b2);
            if b2 >= 0.0 {
                betas.push(Complex::new(b2.max(1e-12).sqrt(), 0.0));
                num_propagating += 1;
            } else {
                betas.push(Complex::new(0.0, (-b2).max(1e-12).sqrt()));
            }

            let mut mode_vec = Vec::with_capacity(n);
            for row in 0..n {
                mode_vec.push(evecs[row][mode_idx]);
            }
            profiles.push(mode_vec);
        }

        Ok(SlabModalBasis {
            betas,
            beta_sq,
            profiles,
            num_propagating,
        })
    }

    /// Computes exact 2K x 2K propagation S-matrix for a uniform segment of length L.
    /// Ports ordered as [left (1..K), right (1..K)] with outgoing = S * incoming:
    /// S = [[0, P], [P, 0]], P = diag(exp(i * beta_m * L)).
    pub fn propagation_s_matrix(basis: &SlabModalBasis, length_m: f64) -> MatrixC64 {
        let k = basis.betas.len();
        let mut s = MatrixC64::zeros(2 * k, 2 * k);
        for m in 0..k {
            let arg = basis.betas[m] * Complex::new(length_m, 0.0);
            // exp(i * arg) = exp(-Im(arg)) * exp(i * Re(arg))
            let decay = (-arg.im).exp();
            let prop = Complex::from_polar(decay, arg.re);
            s.set(m, k + m, prop);
            s.set(k + m, m, prop);
        }
        s
    }

    /// Computes exact 2K x 2K interface S-matrix between adjacent bases `left` and `right`
    /// using impedance-weighted Galerkin power-wave matching.
    pub fn interface_s_matrix(left: &SlabModalBasis, right: &SlabModalBasis) -> Result<MatrixC64> {
        let k = left.betas.len();
        if right.betas.len() != k {
            return Err(PhotonicError::DimensionMismatch {
                expected: k,
                found: right.betas.len(),
            });
        }
        let n_pts = left.profiles[0].len();

        // Modal overlap O[m, n] = sum_i phi_L[m][i] * phi_R[n][i]
        let mut overlap = MatrixC64::zeros(k, k);
        for m in 0..k {
            for n in 0..k {
                let mut sum = 0.0;
                let p_l = &left.profiles[m];
                let p_r = &right.profiles[n];
                for i in 0..n_pts {
                    sum += p_l[i] * p_r[i];
                }
                overlap.set(m, n, Complex::new(sum, 0.0));
            }
        }

        // Precompute sqrt(beta) and 1/sqrt(beta)
        let mut sqrt_a = Vec::with_capacity(k);
        let mut inv_sqrt_a = Vec::with_capacity(k);
        let mut sqrt_b = Vec::with_capacity(k);
        let mut inv_sqrt_b = Vec::with_capacity(k);

        for m in 0..k {
            let sa = complex_sqrt(left.betas[m]);
            let sb = complex_sqrt(right.betas[m]);
            sqrt_a.push(sa);
            inv_sqrt_a.push(Complex::ONE / sa);
            sqrt_b.push(sb);
            inv_sqrt_b.push(Complex::ONE / sb);
        }

        // Continuity system:
        // [ inv_sA,    -O * inv_sB ] [ b1 ]   [ -inv_sA,   O * inv_sB ] [ a1 ]
        // [ O^T * sA,   sB         ] [ b2 ] = [  O^T * sA, sB         ] [ a2 ]
        let dim = 2 * k;
        let mut m_out = MatrixC64::zeros(dim, dim);
        let mut m_in = MatrixC64::zeros(dim, dim);

        for m in 0..k {
            m_out.set(m, m, inv_sqrt_a[m]);
            m_in.set(m, m, -inv_sqrt_a[m]);

            m_out.set(k + m, k + m, sqrt_b[m]);
            m_in.set(k + m, k + m, sqrt_b[m]);

            for n in 0..k {
                let o_mn = overlap.get(m, n);
                let val_upper_right = o_mn * inv_sqrt_b[n];
                m_out.set(m, k + n, -val_upper_right);
                m_in.set(m, k + n, val_upper_right);

                let o_nm = overlap.get(n, m); // O^T[m, n] = O[n, m]
                let val_lower_left = o_nm * sqrt_a[n];
                m_out.set(k + m, n, val_lower_left);
                m_in.set(k + m, n, val_lower_left);
            }
        }

        m_out.solve(&m_in)
    }

    /// Unconditionally stable Redheffer Star Product of two 2K x 2K multi-mode scattering matrices.
    pub fn redheffer_star_product(a: &MatrixC64, b: &MatrixC64, k: usize) -> Result<MatrixC64> {
        let dim = 2 * k;
        if a.rows != dim || a.cols != dim || b.rows != dim || b.cols != dim {
            return Err(PhotonicError::DimensionMismatch {
                expected: dim,
                found: a.rows,
            });
        }

        let left_idx: Vec<usize> = (0..k).collect();
        let right_idx: Vec<usize> = (k..dim).collect();

        let s11_a = a.submatrix(&left_idx, &left_idx);
        let s12_a = a.submatrix(&left_idx, &right_idx);
        let s21_a = a.submatrix(&right_idx, &left_idx);
        let s22_a = a.submatrix(&right_idx, &right_idx);

        let s11_b = b.submatrix(&left_idx, &left_idx);
        let s12_b = b.submatrix(&left_idx, &right_idx);
        let s21_b = b.submatrix(&right_idx, &left_idx);
        let s22_b = b.submatrix(&right_idx, &right_idx);

        let id = MatrixC64::identity(k);
        // D1 = (I - S11_B * S22_A)^-1
        let d1 = id.sub(&s11_b.matmul(&s22_a))?.inverse()?;
        // D2 = (I - S22_A * S11_B)^-1
        let d2 = id.sub(&s22_a.matmul(&s11_b))?.inverse()?;

        let s11 = s11_a.add(&s12_a.matmul(&d1).matmul(&s11_b).matmul(&s21_a))?;
        let s12 = s12_a.matmul(&d1).matmul(&s12_b);
        let s21 = s21_b.matmul(&d2).matmul(&s21_a);
        let s22 = s22_b.add(&s21_b.matmul(&d2).matmul(&s22_a).matmul(&s12_b))?;

        let mut out = MatrixC64::zeros(dim, dim);
        for r in 0..k {
            for c in 0..k {
                out.set(r, c, s11.get(r, c));
                out.set(r, k + c, s12.get(r, c));
                out.set(k + r, c, s21.get(r, c));
                out.set(k + r, k + c, s22.get(r, c));
            }
        }
        Ok(out)
    }

    /// Runs full cascaded EME simulation across an ordered slice of segments.
    pub fn solve(&self, segments: &[EmeSegment]) -> Result<EmeResult> {
        if segments.is_empty() {
            return Err(PhotonicError::SimulationError("EME requires at least 1 segment".into()));
        }

        let k = self.num_modes;
        let mut bases = Vec::with_capacity(segments.len());
        for seg in segments {
            bases.push(self.solve_slab_modes(seg)?);
        }

        let mut s_total = Self::propagation_s_matrix(&bases[0], segments[0].length_m);
        for idx in 1..segments.len() {
            let s_iface = Self::interface_s_matrix(&bases[idx - 1], &bases[idx])?;
            s_total = Self::redheffer_star_product(&s_total, &s_iface, k)?;
            let s_prop = Self::propagation_s_matrix(&bases[idx], segments[idx].length_m);
            s_total = Self::redheffer_star_product(&s_total, &s_prop, k)?;
        }

        let first_basis = &bases[0];
        let last_basis = &bases[segments.len() - 1];

        let s21_00 = s_total.get(k, 0);
        let s11_00 = s_total.get(0, 0);

        let mut prop_in = Vec::new();
        let mut prop_out = Vec::new();
        for m in 0..k {
            if first_basis.beta_sq[m] > 0.0 {
                prop_in.push(m);
            }
            if last_basis.beta_sq[m] > 0.0 {
                prop_out.push(m);
            }
        }

        let mut total_t0 = 0.0;
        for &m in &prop_out {
            total_t0 += s_total.get(k + m, 0).norm_sqr();
        }
        let mut total_r0 = 0.0;
        for &m in &prop_in {
            total_r0 += s_total.get(m, 0).norm_sqr();
        }

        // Propagating submatrix unitarity check: ||S_pp^H * S_pp - I||_max
        let mut prop_ports = Vec::with_capacity(prop_in.len() + prop_out.len());
        for &m in &prop_in {
            prop_ports.push(m);
        }
        for &m in &prop_out {
            prop_ports.push(k + m);
        }

        let s_pp = s_total.submatrix(&prop_ports, &prop_ports);
        let p_dim = prop_ports.len();
        let mut unitarity_err = 0.0;
        for r in 0..p_dim {
            for c in 0..p_dim {
                let mut dot = Complex::ZERO;
                for m in 0..p_dim {
                    dot += s_pp.get(m, r).conj() * s_pp.get(m, c);
                }
                let expected = if r == c { Complex::ONE } else { Complex::ZERO };
                let diff = (dot - expected).norm();
                if diff > unitarity_err {
                    unitarity_err = diff;
                }
            }
        }

        Ok(EmeResult {
            num_modes: k,
            num_segments: segments.len(),
            num_propagating_in: prop_in.len(),
            num_propagating_out: prop_out.len(),
            fundamental_transmission: s21_00.norm_sqr(),
            fundamental_reflection: s11_00.norm_sqr(),
            fundamental_phase_rad: s21_00.arg(),
            total_transmission_from_fundamental: total_t0,
            total_reflection_from_fundamental: total_r0,
            propagating_unitarity_error: unitarity_err,
            s_matrix: s_total,
        })
    }

    /// Evaluates fundamental transmission and higher-order mode excitation for a 90-degree bend
    /// comparing an abrupt circular arc against an equal-footprint Clothoid (Euler) curvature ramp
    /// using conformal mapping n_eq(x) = n(x)(1 + x * kappa(s)) with straight input/output leads.
    pub fn compare_circular_vs_euler_bend(
        &self,
        eff_radius_um: f64,
        core_width_m: f64,
        n_core: f64,
        n_clad: f64,
        num_bend_slices: usize,
    ) -> Result<BendEmeComparison> {
        let r_m = eff_radius_um.max(0.2) * 1e-6;
        let lead_m = 1.0e-6;
        let slices = num_bend_slices.max(6);

        // 1. Circular 90-deg bend: straight -> constant curvature 1/R -> straight
        let circ_arc = std::f64::consts::FRAC_PI_2 * r_m;
        let dz_circ = circ_arc / slices as f64;
        let mut segs_circ = Vec::with_capacity(slices + 2);
        segs_circ.push(EmeSegment::new(lead_m, core_width_m, n_core, n_clad));
        for _ in 0..slices {
            segs_circ.push(EmeSegment::new(dz_circ, core_width_m, n_core, n_clad).with_bend_radius(r_m));
        }
        segs_circ.push(EmeSegment::new(lead_m, core_width_m, n_core, n_clad));
        let res_circ = self.solve(&segs_circ)?;

        // 2. Euler 90-deg bend of equal bounding footprint: linear curvature ramp 0 -> kappa_max -> 0
        // Analytical total arc length S / r_eff for pi/2 clothoid ~ 1.6535 -> exact integral
        let raw_endpoint_factor = 0.60475; // approx x(1)/S for normalized clothoid pi*u^2
        let euler_arc = r_m / raw_endpoint_factor;
        let dz_eul = euler_arc / slices as f64;
        let mut segs_eul = Vec::with_capacity(slices + 2);
        segs_eul.push(EmeSegment::new(lead_m, core_width_m, n_core, n_clad));
        for i in 0..slices {
            let u = (i as f64 + 0.5) / slices as f64;
            let k_u = if u <= 0.5 {
                2.0 * PI * u
            } else {
                2.0 * PI * (1.0 - u)
            };
            let kappa_m = k_u / euler_arc;
            let seg = if kappa_m > 1e-3 {
                EmeSegment::new(dz_eul, core_width_m, n_core, n_clad).with_bend_radius(1.0 / kappa_m)
            } else {
                EmeSegment::new(dz_eul, core_width_m, n_core, n_clad)
            };
            segs_eul.push(seg);
        }
        segs_eul.push(EmeSegment::new(lead_m, core_width_m, n_core, n_clad));
        let res_eul = self.solve(&segs_eul)?;

        let circ_t = res_circ.fundamental_transmission;
        let eul_t = res_eul.fundamental_transmission;
        let circ_xt = (res_circ.total_transmission_from_fundamental - circ_t).max(0.0);
        let eul_xt = (res_eul.total_transmission_from_fundamental - eul_t).max(0.0);

        Ok(BendEmeComparison {
            effective_radius_um: eff_radius_um,
            circular_transmission: circ_t,
            euler_transmission: eul_t,
            circular_loss_db: -10.0 * circ_t.max(1e-12).log10(),
            euler_loss_db: -10.0 * eul_t.max(1e-12).log10(),
            circular_higher_order_crosstalk: circ_xt,
            euler_higher_order_crosstalk: eul_xt,
        })
    }
}

#[inline]
fn complex_sqrt(z: Complex) -> Complex {
    let r = z.norm().sqrt();
    let half_theta = 0.5 * z.arg();
    Complex::from_polar(r, half_theta)
}

/// Pure-Rust implicit QL eigensolver for real symmetric tridiagonal matrices (`tql2`).
/// Inputs:
/// - `d`: diagonal elements (length n) -> overwritten with eigenvalues
/// - `e`: off-diagonal elements (`e[1..n]` are subdiagonal; `e[0]` ignored)
/// Returns `(eigenvalues, eigenvectors[row][col])`.
fn tridiag_ql_eigen(d: &mut [f64], e: &mut [f64]) -> Result<(Vec<f64>, Vec<Vec<f64>>)> {
    let n = d.len();
    let mut z = vec![vec![0.0; n]; n];
    for i in 0..n {
        z[i][i] = 1.0;
    }

    if n == 1 {
        return Ok((d.to_vec(), z));
    }

    for i in 1..n {
        e[i - 1] = e[i];
    }
    e[n - 1] = 0.0;

    for l in 0..n {
        let mut iter = 0usize;
        loop {
            let mut m = l;
            while m < n - 1 {
                let dd = d[m].abs() + d[m + 1].abs();
                if (e[m].abs() + dd) == dd || e[m].abs() <= 1e-15 * dd.max(1e-15) {
                    break;
                }
                m += 1;
            }
            if m == l {
                break;
            }
            if iter >= 60 {
                return Err(PhotonicError::SimulationError("QL tridiagonal eigensolver failed to converge".into()));
            }
            iter += 1;

            let mut g = (d[l + 1] - d[l]) / (2.0 * e[l]);
            let mut r = g.hypot(1.0);
            g = d[m] - d[l] + e[l] / (g + r.copysign(g));
            let mut s = 1.0;
            let mut c = 1.0;
            let mut p = 0.0;

            let mut underflow = false;
            for i in (l..m).rev() {
                let mut f = s * e[i];
                let b = c * e[i];
                r = f.hypot(g);
                e[i + 1] = r;
                if r == 0.0 {
                    d[i + 1] -= p;
                    e[m] = 0.0;
                    underflow = true;
                    break;
                }
                s = f / r;
                c = g / r;
                g = d[i + 1] - p;
                r = (d[i] - g) * s + 2.0 * c * b;
                p = s * r;
                d[i + 1] = g + p;
                g = c * r - b;

                for row in 0..n {
                    f = z[row][i + 1];
                    z[row][i + 1] = s * z[row][i] + c * f;
                    z[row][i] = c * z[row][i] - s * f;
                }
            }
            if underflow {
                continue;
            }
            d[l] -= p;
            e[l] = g;
            e[m] = 0.0;
        }
    }

    Ok((d.to_vec(), z))
}
