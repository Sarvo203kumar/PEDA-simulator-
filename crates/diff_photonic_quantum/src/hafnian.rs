//! Hafnian & Torontonian Engines for Gaussian Boson Sampling (GBS).
//!
//! Evaluates exact matrix Hafnians for Photon Number Resolving Detectors (PNRD)
//! and Torontonians / inclusion-exclusion for On/Off Threshold Detectors (SNSPD).
//! Implements canonical Continuous-Variable (CV) Gaussian Boson Sampling based on
//! Hamilton et al., Phys. Rev. Lett. 119, 170501 (2017).

use crate::gaussian::GaussianState;
use diff_photonic_core::{Complex, MatrixC64};

/// Computes the exact Hafnian of a 2N x 2N complex symmetric matrix A:
/// Haf(A) = \sum_{M \in \text{PMP}} \prod_{(i, j) \in M} A_{i, j}
/// Evaluated via canonical perfect matching recursive reduction in O((2N-1)!!).
pub fn compute_hafnian(mat: &[Vec<Complex>]) -> Complex {
    let n = mat.len();
    if n == 0 {
        return Complex::ONE;
    }
    if n % 2 != 0 {
        return Complex::ZERO; // Hafnian of odd-dimensional matrix is zero
    }
    if n == 2 {
        return mat[0][1];
    }
    if n == 4 {
        // Haf(4x4) = A_01 A_23 + A_02 A_13 + A_03 A_12
        return mat[0][1] * mat[2][3] + mat[0][2] * mat[1][3] + mat[0][3] * mat[1][2];
    }

    let active_indices: Vec<usize> = (0..n).collect();
    hafnian_recursive(mat, &active_indices)
}

fn hafnian_recursive(mat: &[Vec<Complex>], indices: &[usize]) -> Complex {
    let len = indices.len();
    if len == 0 {
        return Complex::ONE;
    }
    if len == 2 {
        return mat[indices[0]][indices[1]];
    }

    // Match the first element indices[0] with every remaining element indices[j]
    let first = indices[0];
    let mut total = Complex::ZERO;

    for j in 1..len {
        let second = indices[j];
        let weight = mat[first][second];
        if weight.norm_sqr() < 1e-30 {
            continue;
        }

        // Sub-indices excluding `first` and `second`
        let mut sub_indices = Vec::with_capacity(len - 2);
        for k in 1..len {
            if k != j {
                sub_indices.push(indices[k]);
            }
        }

        let sub_haf = hafnian_recursive(mat, &sub_indices);
        total = total + weight * sub_haf;
    }

    total
}

/// Computes the exact Loop Hafnian of an N x N complex symmetric matrix A where the diagonal
/// entries `mat[i][i]` represent self-loop weights (used for displaced Gaussian Boson Sampling).
pub fn compute_loop_hafnian(mat: &[Vec<Complex>]) -> Complex {
    let n = mat.len();
    if n == 0 {
        return Complex::ONE;
    }
    if n == 1 {
        return mat[0][0];
    }
    let active_indices: Vec<usize> = (0..n).collect();
    loop_hafnian_recursive(mat, &active_indices)
}

fn loop_hafnian_recursive(mat: &[Vec<Complex>], indices: &[usize]) -> Complex {
    let len = indices.len();
    if len == 0 {
        return Complex::ONE;
    }
    if len == 1 {
        return mat[indices[0]][indices[0]];
    }

    let first = indices[0];
    let mut total = Complex::ZERO;

    // 1. Self-loop singleton branch (vertex `first` matched with itself)
    let loop_wt = mat[first][first];
    if loop_wt.norm_sqr() >= 1e-30 {
        total += loop_wt * loop_hafnian_recursive(mat, &indices[1..]);
    }

    // 2. Pair matching branch (vertex `first` paired with `indices[j]`)
    for j in 1..len {
        let second = indices[j];
        let weight = mat[first][second];
        if weight.norm_sqr() < 1e-30 {
            continue;
        }
        let mut sub_indices = Vec::with_capacity(len - 2);
        for k in 1..len {
            if k != j {
                sub_indices.push(indices[k]);
            }
        }
        total += weight * loop_hafnian_recursive(mat, &sub_indices);
    }

    total
}

/// Computes the real Hafnian for real symmetric matrices.
pub fn compute_hafnian_real(mat: &[Vec<f64>]) -> f64 {
    let n = mat.len();
    if n == 0 {
        return 1.0;
    }
    if n % 2 != 0 {
        return 0.0;
    }
    if n == 2 {
        return mat[0][1];
    }
    if n == 4 {
        return mat[0][1] * mat[2][3] + mat[0][2] * mat[1][3] + mat[0][3] * mat[1][2];
    }

    let active_indices: Vec<usize> = (0..n).collect();
    hafnian_recursive_real(mat, &active_indices)
}

fn hafnian_recursive_real(mat: &[Vec<f64>], indices: &[usize]) -> f64 {
    let len = indices.len();
    if len == 0 {
        return 1.0;
    }
    if len == 2 {
        return mat[indices[0]][indices[1]];
    }

    let first = indices[0];
    let mut total = 0.0;

    for j in 1..len {
        let second = indices[j];
        let weight = mat[first][second];
        if weight.abs() < 1e-15 {
            continue;
        }

        let mut sub_indices = Vec::with_capacity(len - 2);
        for k in 1..len {
            if k != j {
                sub_indices.push(indices[k]);
            }
        }

        let sub_haf = hafnian_recursive_real(mat, &sub_indices);
        total += weight * sub_haf;
    }

    total
}

/// Gaussian Boson Sampler computing exact Fock state probabilities via Hafnians.
pub struct GaussianBosonSampler;

impl GaussianBosonSampler {
    /// Computes joint photon-number probability P(n_0, ..., n_{M-1}) for arbitrary
    /// (zero-mean or displaced) Gaussian states via Hafnians / Loop Hafnians.
    pub fn probability(state: &GaussianState, fock_counts: &[usize]) -> f64 {
        let is_displaced = state.d.iter().any(|&v| v.abs() > 1e-14);
        if is_displaced {
            return Self::displaced_probability(state, fock_counts);
        }
        Self::zero_mean_probability(state, fock_counts)
    }

    /// Computes joint photon-number probability for a displaced Gaussian state (d != 0)
    /// using the exact Loop Hafnian formula (Bjorklund / Quesada 2019).
    pub fn displaced_probability(state: &GaussianState, fock_counts: &[usize]) -> f64 {
        let m = state.num_modes;
        assert_eq!(fock_counts.len(), m);

        let total_photons: usize = fock_counts.iter().sum();
        let dim = 2 * m;

        // 1. Construct Husimi Q_xp = V + 0.5 * I
        let mut q_xp = vec![vec![0.0; dim]; dim];
        for r in 0..dim {
            for c in 0..dim {
                let add = if r == c { 0.5 } else { 0.0 };
                q_xp[r][c] = state.cov[r][c] + add;
            }
        }

        let det_q = Self::compute_real_det(&q_xp);
        if det_q <= 1e-15 {
            return 0.0;
        }
        let sqrt_det_q = det_q.sqrt();

        // 2. Transform to ladder basis (a_0, ..., a_{M-1}, a_0^\dagger, ..., a_{M-1}^\dagger)
        let inv_sqrt2 = 1.0 / std::f64::consts::SQRT_2;
        let mut t = MatrixC64::zeros(dim, dim);
        for k in 0..m {
            let x_idx = 2 * k;
            let p_idx = 2 * k + 1;
            t.set(k, x_idx, Complex::new(inv_sqrt2, 0.0));
            t.set(k, p_idx, Complex::new(0.0, inv_sqrt2));
            t.set(k + m, x_idx, Complex::new(inv_sqrt2, 0.0));
            t.set(k + m, p_idx, Complex::new(0.0, -inv_sqrt2));
        }

        // Complex displacement in ladder basis: mu = T * d
        let mut mu = vec![Complex::ZERO; dim];
        for r in 0..dim {
            let mut sum = Complex::ZERO;
            for c in 0..dim {
                sum += t.get(r, c) * Complex::new(state.d[c], 0.0);
            }
            mu[r] = sum;
        }

        let mut q_ladder = MatrixC64::zeros(dim, dim);
        for r in 0..dim {
            for c in 0..dim {
                let mut sum = Complex::ZERO;
                for j in 0..dim {
                    let t_rj = t.get(r, j);
                    if t_rj.norm_sqr() < 1e-15 {
                        continue;
                    }
                    for k in 0..dim {
                        let t_ck_conj = t.get(c, k).conj();
                        if t_ck_conj.norm_sqr() < 1e-15 {
                            continue;
                        }
                        sum += t_rj * Complex::new(q_xp[j][k], 0.0) * t_ck_conj;
                    }
                }
                q_ladder.set(r, c, sum);
            }
        }

        let q_inv = match q_ladder.inverse() {
            Ok(inv) => inv,
            Err(_) => return 0.0,
        };

        // Vacuum exponent: exp(-0.5 * Re(mu^\dagger * Q^{-1} * mu))
        let mut q_inv_mu = vec![Complex::ZERO; dim];
        let mut quad_mu = Complex::ZERO;
        for r in 0..dim {
            let mut row_s = Complex::ZERO;
            for c in 0..dim {
                row_s += q_inv.get(r, c) * mu[c];
            }
            q_inv_mu[r] = row_s;
            quad_mu += mu[r].conj() * row_s;
        }
        let p_vac = (1.0 / sqrt_det_q) * (-0.5 * quad_mu.re).exp();
        if total_photons == 0 {
            return p_vac.clamp(0.0, 1.0);
        }

        // Loop vector gamma = Q^{-1} * mu^*
        let mut gamma = vec![Complex::ZERO; dim];
        for r in 0..dim {
            let mut row_s = Complex::ZERO;
            for c in 0..dim {
                row_s += q_inv.get(r, c) * mu[c].conj();
            }
            gamma[r] = row_s;
        }

        // Matrix A = X * (I - Q^{-1})
        let mut a = vec![vec![Complex::ZERO; dim]; dim];
        for r in 0..dim {
            let x_row = if r < m { r + m } else { r - m };
            for c in 0..dim {
                let id = if x_row == c { Complex::ONE } else { Complex::ZERO };
                a[r][c] = id - q_inv.get(x_row, c);
            }
        }

        let expanded_dim = 2 * total_photons;
        let mut mode_indices = Vec::with_capacity(expanded_dim);
        for (mode, &count) in fock_counts.iter().enumerate() {
            for _ in 0..count {
                mode_indices.push(mode);
            }
        }
        for (mode, &count) in fock_counts.iter().enumerate() {
            for _ in 0..count {
                mode_indices.push(mode + m);
            }
        }

        let mut a_sub = vec![vec![Complex::ZERO; expanded_dim]; expanded_dim];
        for (i, &r_idx) in mode_indices.iter().enumerate() {
            for (j, &c_idx) in mode_indices.iter().enumerate() {
                a_sub[i][j] = a[r_idx][c_idx];
            }
        }
        for i in 0..expanded_dim {
            for j in 0..expanded_dim {
                if i == j {
                    a_sub[i][i] = gamma[mode_indices[i]];
                } else {
                    let sym = (a_sub[i][j] + a_sub[j][i]) * Complex::new(0.5, 0.0);
                    a_sub[i][j] = sym;
                }
            }
        }

        let lhaf = compute_loop_hafnian(&a_sub);

        let mut fact_denom = 1.0;
        for &k in fock_counts {
            for x in 1..=k {
                fact_denom *= x as f64;
            }
        }

        (p_vac * lhaf.re / fact_denom).clamp(0.0, 1.0)
    }

    /// Computes joint photon-number probability P(n_0, ..., n_{M-1}) for a zero-mean Gaussian state:
    /// P(n) = \frac{1}{\prod_k (n_k!) \sqrt{\det Q_{xp}}} \operatorname{Re}(\operatorname{Haf}(A_n))
    /// where Q_{xp} = V + (1/2) I_{2M}, and A = X (I_{2M} - Q^{-1}) in the ladder operator basis.
    pub fn zero_mean_probability(state: &GaussianState, fock_counts: &[usize]) -> f64 {
        let m = state.num_modes;
        assert_eq!(fock_counts.len(), m);

        let total_photons: usize = fock_counts.iter().sum();
        let dim = 2 * m;

        // 1. Construct Husimi Q matrix in quadrature basis: Q_xp = V + 0.5 * I_{2M}
        let mut q_xp = vec![vec![0.0; dim]; dim];
        for r in 0..dim {
            for c in 0..dim {
                let add = if r == c { 0.5 } else { 0.0 };
                q_xp[r][c] = state.cov[r][c] + add;
            }
        }

        let det_q = Self::compute_real_det(&q_xp);
        if det_q <= 1e-15 {
            return 0.0;
        }
        let sqrt_det_q = det_q.sqrt();

        if total_photons == 0 {
            return (1.0 / sqrt_det_q).clamp(0.0, 1.0);
        }

        // 2. Transform to ladder operator basis (a_0, ..., a_{M-1}, a_0^\dagger, ..., a_{M-1}^\dagger)
        // a_k = (x_k + i p_k) / \sqrt{2}, a_k^\dagger = (x_k - i p_k) / \sqrt{2}
        let inv_sqrt2 = 1.0 / std::f64::consts::SQRT_2;
        let mut t = MatrixC64::zeros(dim, dim);
        for k in 0..m {
            let x_idx = 2 * k;
            let p_idx = 2 * k + 1;
            // a_k row
            t.set(k, x_idx, Complex::new(inv_sqrt2, 0.0));
            t.set(k, p_idx, Complex::new(0.0, inv_sqrt2));
            // a_k^\dagger row
            t.set(k + m, x_idx, Complex::new(inv_sqrt2, 0.0));
            t.set(k + m, p_idx, Complex::new(0.0, -inv_sqrt2));
        }

        // Q_ladder = T * Q_xp * T^\dagger
        let mut q_ladder = MatrixC64::zeros(dim, dim);
        for r in 0..dim {
            for c in 0..dim {
                let mut sum = Complex::ZERO;
                for j in 0..dim {
                    let t_rj = t.get(r, j);
                    if t_rj.norm_sqr() < 1e-15 {
                        continue;
                    }
                    for k in 0..dim {
                        let t_ck_conj = t.get(c, k).conj();
                        if t_ck_conj.norm_sqr() < 1e-15 {
                            continue;
                        }
                        sum = sum + t_rj * Complex::new(q_xp[j][k], 0.0) * t_ck_conj;
                    }
                }
                q_ladder.set(r, c, sum);
            }
        }

        // 3. Compute Q^{-1}
        let q_inv = match q_ladder.inverse() {
            Ok(inv) => inv,
            Err(_) => return 0.0,
        };

        // 4. Construct A = X * (I - Q^{-1})
        // X swaps upper and lower M-blocks: X = [[0, I_M], [I_M, 0]]
        let mut b = MatrixC64::zeros(dim, dim);
        for r in 0..dim {
            for c in 0..dim {
                let id = if r == c { Complex::ONE } else { Complex::ZERO };
                b.set(r, c, id - q_inv.get(r, c));
            }
        }

        let mut a = vec![vec![Complex::ZERO; dim]; dim];
        for r in 0..dim {
            let x_row = if r < m { r + m } else { r - m };
            for c in 0..dim {
                a[r][c] = b.get(x_row, c);
            }
        }

        // 5. Build repeated indices for photon number pattern:
        // First append mode k (annihilation) n_k times, then mode k + m (creation) n_k times
        let expanded_dim = 2 * total_photons;
        let mut mode_indices = Vec::with_capacity(expanded_dim);
        for (mode, &count) in fock_counts.iter().enumerate() {
            for _ in 0..count {
                mode_indices.push(mode);
            }
        }
        for (mode, &count) in fock_counts.iter().enumerate() {
            for _ in 0..count {
                mode_indices.push(mode + m);
            }
        }

        // Extract submatrix A_n
        let mut a_sub = vec![vec![Complex::ZERO; expanded_dim]; expanded_dim];
        for (i, &r_idx) in mode_indices.iter().enumerate() {
            for (j, &c_idx) in mode_indices.iter().enumerate() {
                a_sub[i][j] = a[r_idx][c_idx];
            }
        }

        // Symmetrize A_sub: A_sym = 0.5 * (A + A^T)
        for i in 0..expanded_dim {
            for j in 0..expanded_dim {
                let sym = (a_sub[i][j] + a_sub[j][i]) * Complex::new(0.5, 0.0);
                a_sub[i][j] = sym;
            }
        }

        let haf = compute_hafnian(&a_sub);

        let mut denom = sqrt_det_q;
        for &k in fock_counts {
            let mut fact = 1.0;
            for x in 1..=k {
                fact *= x as f64;
            }
            denom *= fact;
        }

        (haf.re / denom).abs().clamp(0.0, 1.0)
    }

    /// Computes determinant of a real square matrix via Gaussian elimination with partial pivoting.
    fn compute_real_det(mat: &[Vec<f64>]) -> f64 {
        let n = mat.len();
        if n == 0 {
            return 1.0;
        }
        let mut a = mat.to_vec();
        let mut det = 1.0;

        for i in 0..n {
            let mut max_row = i;
            let mut max_val = a[i][i].abs();
            for k in (i + 1)..n {
                if a[k][i].abs() > max_val {
                    max_val = a[k][i].abs();
                    max_row = k;
                }
            }

            if max_val < 1e-15 {
                return 0.0;
            }

            if max_row != i {
                a.swap(i, max_row);
                det = -det;
            }

            let pivot = a[i][i];
            det *= pivot;

            for k in (i + 1)..n {
                let factor = a[k][i] / pivot;
                for j in (i + 1)..n {
                    a[k][j] -= factor * a[i][j];
                }
            }
        }

        det.max(0.0)
    }

    /// Evaluates threshold detection click probability P(c_0, ..., c_{M-1}) with c_i \in {0, 1}
    /// using inclusion-exclusion over the unclicked sub-state vacuum probabilities:
    /// P(C) = \sum_{Z \subseteq C} (-1)^{|Z|} \frac{1}{\sqrt{\det Q_Z}}
    pub fn threshold_probability(state: &GaussianState, clicks: &[bool]) -> f64 {
        let m = state.num_modes;
        assert_eq!(clicks.len(), m);

        let clicked_indices: Vec<usize> = clicks
            .iter()
            .enumerate()
            .filter_map(|(i, &c)| if c { Some(i) } else { None })
            .collect();

        let k = clicked_indices.len();
        let dim = 2 * m;

        // Construct full Q_xp
        let mut q_xp = vec![vec![0.0; dim]; dim];
        for r in 0..dim {
            for c in 0..dim {
                let add = if r == c { 0.5 } else { 0.0 };
                q_xp[r][c] = state.cov[r][c] + add;
            }
        }

        if k == 0 {
            // All unclicked: P(0, ..., 0) = 1 / \sqrt{\det Q_xp}
            let det = Self::compute_real_det(&q_xp);
            return if det > 1e-15 { 1.0 / det.sqrt() } else { 0.0 };
        }

        // Inclusion-exclusion over the subsets of clicked modes
        let num_subsets = 1usize << k;
        let mut prob = 0.0;

        for s in 0..num_subsets {
            let mut subset_modes = Vec::with_capacity(k);
            for bit in 0..k {
                if (s & (1 << bit)) != 0 {
                    subset_modes.push(clicked_indices[bit]);
                }
            }

            let subset_size = subset_modes.len();
            let sign = if subset_size % 2 == 1 { -1.0 } else { 1.0 };

            let p_zero = if subset_size == 0 {
                1.0
            } else {
                // Extract submatrix of Q_xp corresponding to (2 * mode, 2 * mode + 1)
                let sub_dim = 2 * subset_size;
                let mut sub_q = vec![vec![0.0; sub_dim]; sub_dim];
                for (i, &m_i) in subset_modes.iter().enumerate() {
                    for (j, &m_j) in subset_modes.iter().enumerate() {
                        sub_q[2 * i][2 * j] = q_xp[2 * m_i][2 * m_j];
                        sub_q[2 * i][2 * j + 1] = q_xp[2 * m_i][2 * m_j + 1];
                        sub_q[2 * i + 1][2 * j] = q_xp[2 * m_i + 1][2 * m_j];
                        sub_q[2 * i + 1][2 * j + 1] = q_xp[2 * m_i + 1][2 * m_j + 1];
                    }
                }
                let det_sub = Self::compute_real_det(&sub_q);
                if det_sub > 1e-15 {
                    1.0 / det_sub.sqrt()
                } else {
                    0.0
                }
            };

            prob += sign * p_zero;
        }

        prob.clamp(0.0, 1.0)
    }
}
