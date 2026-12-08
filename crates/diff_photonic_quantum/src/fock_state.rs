//! Continuous-Variable Truncated Fock-Space Statevector Engine.
//!
//! Models multi-mode non-Gaussian quantum optical circuits in the truncated
//! Fock basis |n_0, n_1, ..., n_{M-1}> with cutoff dimension C per mode.

use diff_photonic_core::{Complex, MatrixC64, PhotonicError, Result};

/// Multi-mode truncated Fock-space quantum statevector.
#[derive(Clone, Debug)]
pub struct FockStateVector {
    pub n_modes: usize,
    pub cutoff: usize,
    pub hbar: f64,
    pub amplitudes: Vec<Complex>,
}

impl FockStateVector {
    /// Creates a Fock state |n_0, ..., n_{M-1}> with truncation `cutoff` per mode.
    pub fn from_fock(
        n_modes: usize,
        cutoff: usize,
        init_fock: &[usize],
        hbar: f64,
    ) -> Result<Self> {
        if n_modes == 0 || cutoff == 0 || init_fock.len() != n_modes {
            return Err(PhotonicError::SimulationError(
                "Invalid n_modes, cutoff, or init_fock length".to_string(),
            ));
        }
        let dim = cutoff
            .checked_pow(n_modes as u32)
            .ok_or_else(|| PhotonicError::SimulationError("Fock dimension overflow".to_string()))?;
        let mut amplitudes = vec![Complex::ZERO; dim];
        let mut idx = 0usize;
        for &n in init_fock {
            if n >= cutoff {
                return Err(PhotonicError::SimulationError(
                    "Initial Fock number >= cutoff".to_string(),
                ));
            }
            idx = idx * cutoff + n;
        }
        amplitudes[idx] = Complex::ONE;
        Ok(Self {
            n_modes,
            cutoff,
            hbar,
            amplitudes,
        })
    }

    #[inline]
    fn mode_stride(&self, mode: usize) -> usize {
        self.cutoff.pow((self.n_modes - 1 - mode) as u32)
    }

    fn apply_single_mode_matrix(&mut self, mode: usize, u: &MatrixC64) -> Result<()> {
        if mode >= self.n_modes || u.rows != self.cutoff || u.cols != self.cutoff {
            return Err(PhotonicError::SimulationError(
                "Invalid mode or unitary dimension".to_string(),
            ));
        }
        let c = self.cutoff;
        let stride = self.mode_stride(mode);
        let block = stride * c;
        let dim = self.amplitudes.len();
        let mut out = vec![Complex::ZERO; dim];

        for base in (0..dim).step_by(block) {
            for off in 0..stride {
                for r in 0..c {
                    let mut sum = Complex::ZERO;
                    for col in 0..c {
                        sum += u.get(r, col) * self.amplitudes[base + col * stride + off];
                    }
                    out[base + r * stride + off] = sum;
                }
            }
        }
        self.amplitudes = out;
        Ok(())
    }

    /// Applies single-mode Rotation R(phi) = exp(i * phi * n).
    pub fn apply_rotation(&mut self, mode: usize, phi: f64) -> Result<()> {
        if mode >= self.n_modes {
            return Err(PhotonicError::SimulationError("Mode out of bounds".to_string()));
        }
        let stride = self.mode_stride(mode);
        let c = self.cutoff;
        let phases: Vec<Complex> = (0..c).map(|n| Complex::exp_i(phi * (n as f64))).collect();
        for (idx, amp) in self.amplitudes.iter_mut().enumerate() {
            let n = (idx / stride) % c;
            *amp *= phases[n];
        }
        Ok(())
    }

    /// Applies single-mode Kerr gate K(kappa) = exp(i * kappa * n^2).
    pub fn apply_kerr(&mut self, mode: usize, kappa: f64) -> Result<()> {
        if mode >= self.n_modes {
            return Err(PhotonicError::SimulationError("Mode out of bounds".to_string()));
        }
        let stride = self.mode_stride(mode);
        let c = self.cutoff;
        let phases: Vec<Complex> = (0..c)
            .map(|n| Complex::exp_i(kappa * ((n * n) as f64)))
            .collect();
        for (idx, amp) in self.amplitudes.iter_mut().enumerate() {
            let n = (idx / stride) % c;
            *amp *= phases[n];
        }
        Ok(())
    }

    /// Applies two-mode Cross-Kerr gate CK(kappa) = exp(i * kappa * n_0 * n_1).
    pub fn apply_cross_kerr(&mut self, m0: usize, m1: usize, kappa: f64) -> Result<()> {
        if m0 >= self.n_modes || m1 >= self.n_modes || m0 == m1 {
            return Err(PhotonicError::SimulationError("Invalid mode indices".to_string()));
        }
        let s0 = self.mode_stride(m0);
        let s1 = self.mode_stride(m1);
        let c = self.cutoff;
        for (idx, amp) in self.amplitudes.iter_mut().enumerate() {
            let n0 = (idx / s0) % c;
            let n1 = (idx / s1) % c;
            *amp *= Complex::exp_i(kappa * ((n0 * n1) as f64));
        }
        Ok(())
    }

    /// Applies exp(G) on `mode` via O(C) sparse matrix-vector Taylor scaling-and-squaring.
    fn apply_single_mode_expmv<F>(&mut self, mode: usize, norm_est: f64, apply_gen: F) -> Result<()>
    where
        F: Fn(&[Complex], &mut [Complex], f64),
    {
        if mode >= self.n_modes {
            return Err(PhotonicError::SimulationError("Mode out of bounds".to_string()));
        }
        let c = self.cutoff;
        let stride = self.mode_stride(mode);
        let block = stride * c;
        let dim = self.amplitudes.len();

        let mut steps = 1usize;
        let mut scaled = norm_est;
        while scaled > 0.5 && steps < (1 << 16) {
            steps *= 2;
            scaled *= 0.5;
        }
        let inv_steps = 1.0 / (steps as f64);

        let mut slice_in = vec![Complex::ZERO; c];
        let mut term = vec![Complex::ZERO; c];
        let mut next = vec![Complex::ZERO; c];
        let mut acc = vec![Complex::ZERO; c];

        for base in (0..dim).step_by(block) {
            for off in 0..stride {
                for n in 0..c {
                    slice_in[n] = self.amplitudes[base + n * stride + off];
                }
                for _ in 0..steps {
                    acc.copy_from_slice(&slice_in);
                    term.copy_from_slice(&slice_in);
                    for k in 1..=20 {
                        apply_gen(&term, &mut next, inv_steps);
                        let inv_k = 1.0 / (k as f64);
                        let mut max_norm = 0.0f64;
                        for n in 0..c {
                            let t = next[n] * inv_k;
                            term[n] = t;
                            acc[n] += t;
                            let ns = t.norm_sqr();
                            if ns > max_norm {
                                max_norm = ns;
                            }
                        }
                        if max_norm < 1e-32 {
                            break;
                        }
                    }
                    slice_in.copy_from_slice(&acc);
                }
                for n in 0..c {
                    self.amplitudes[base + n * stride + off] = slice_in[n];
                }
            }
        }
        Ok(())
    }

    /// Applies single-mode Displacement D(r, phi) = exp(alpha a^\dagger - alpha^* a).
    pub fn apply_displacement(&mut self, mode: usize, r: f64, phi: f64) -> Result<()> {
        let c = self.cutoff;
        let alpha = Complex::from_polar(r, phi);
        let alpha_conj = alpha.conj();
        let norm_est = 2.0 * r.abs() * (c as f64).sqrt();
        self.apply_single_mode_expmv(mode, norm_est, |src, dst, scale| {
            dst.fill(Complex::ZERO);
            let a_p = alpha * scale;
            let a_m = -alpha_conj * scale;
            for n in 1..c {
                let sq = (n as f64).sqrt();
                dst[n] += a_p * sq * src[n - 1];
                dst[n - 1] += a_m * sq * src[n];
            }
        })
    }

    /// Applies single-mode Squeezing S(r, phi) = exp(0.5 * (z^* a^2 - z (a^\dagger)^2)).
    pub fn apply_squeezing(&mut self, mode: usize, r: f64, phi: f64) -> Result<()> {
        let c = self.cutoff;
        let z = Complex::from_polar(r, phi);
        let z_conj = z.conj();
        let norm_est = r.abs() * (c as f64);
        self.apply_single_mode_expmv(mode, norm_est, |src, dst, scale| {
            dst.fill(Complex::ZERO);
            let z_p = z_conj * (0.5 * scale);
            let z_m = -z * (0.5 * scale);
            for n in 2..c {
                let coeff = ((n * (n - 1)) as f64).sqrt();
                dst[n - 2] += z_p * coeff * src[n];
                dst[n] += z_m * coeff * src[n - 2];
            }
        })
    }

    /// Applies single-mode Cubic Phase gate V(gamma) = exp(i * (gamma / (3 * hbar)) * x^3).
    pub fn apply_cubic_phase(&mut self, mode: usize, gamma: f64) -> Result<()> {
        let c = self.cutoff;
        let x_scale = (self.hbar / 2.0).sqrt();
        let norm_est = (gamma.abs() / (3.0 * self.hbar)) * (2.0 * x_scale * (c as f64).sqrt()).powi(3);
        let apply_x = |src: &[Complex], dst: &mut [Complex]| {
            dst.fill(Complex::ZERO);
            for n in 1..c {
                let v = x_scale * (n as f64).sqrt();
                dst[n - 1] += src[n] * v;
                dst[n] += src[n - 1] * v;
            }
        };
        let factor = Complex::imag(gamma / (3.0 * self.hbar));
        self.apply_single_mode_expmv(mode, norm_est, |src, dst, scale| {
            let mut t1 = vec![Complex::ZERO; c];
            let mut t2 = vec![Complex::ZERO; c];
            apply_x(src, &mut t1);
            apply_x(&t1, &mut t2);
            apply_x(&t2, dst);
            let f = factor * scale;
            for v in dst.iter_mut() {
                *v *= f;
            }
        })
    }

    /// Applies two-mode Beamsplitter BS(theta, phi) = exp(theta * (e^{i phi} a0^\dagger a1 - e^{-i phi} a0 a1^\dagger)).
    pub fn apply_beamsplitter(
        &mut self,
        m0: usize,
        m1: usize,
        theta: f64,
        phi: f64,
    ) -> Result<()> {
        if m0 >= self.n_modes || m1 >= self.n_modes || m0 == m1 {
            return Err(PhotonicError::SimulationError("Invalid mode indices".to_string()));
        }
        let c = self.cutoff;
        let s0 = self.mode_stride(m0);
        let s1 = self.mode_stride(m1);
        let norm_est = 2.0 * theta.abs() * (c as f64);
        let mut steps = 1usize;
        let mut scaled = norm_est;
        while scaled > 0.5 && steps < (1 << 16) {
            steps *= 2;
            scaled *= 0.5;
        }
        let inv_steps = 1.0 / (steps as f64);
        let c_fwd = Complex::from_polar(theta * inv_steps, phi);
        let c_bwd = -Complex::from_polar(theta * inv_steps, -phi);
        let dim = self.amplitudes.len();

        let apply_gen = |src: &[Complex], dst: &mut [Complex]| {
            dst.fill(Complex::ZERO);
            for (idx, &amp) in src.iter().enumerate() {
                if amp.re == 0.0 && amp.im == 0.0 {
                    continue;
                }
                let n0 = (idx / s0) % c;
                let n1 = (idx / s1) % c;
                if n0 + 1 < c && n1 > 0 {
                    let w = (((n0 + 1) * n1) as f64).sqrt();
                    dst[idx + s0 - s1] += c_fwd * w * amp;
                }
                if n0 > 0 && n1 + 1 < c {
                    let w = ((n0 * (n1 + 1)) as f64).sqrt();
                    dst[idx - s0 + s1] += c_bwd * w * amp;
                }
            }
        };

        let mut term = vec![Complex::ZERO; dim];
        let mut next = vec![Complex::ZERO; dim];
        let mut acc = vec![Complex::ZERO; dim];
        for _ in 0..steps {
            acc.copy_from_slice(&self.amplitudes);
            term.copy_from_slice(&self.amplitudes);
            for k in 1..=20 {
                apply_gen(&term, &mut next);
                let inv_k = 1.0 / (k as f64);
                let mut max_norm = 0.0f64;
                for i in 0..dim {
                    let t = next[i] * inv_k;
                    term[i] = t;
                    acc[i] += t;
                    let ns = t.norm_sqr();
                    if ns > max_norm {
                        max_norm = ns;
                    }
                }
                if max_norm < 1e-32 {
                    break;
                }
            }
            self.amplitudes.copy_from_slice(&acc);
        }
        Ok(())
    }

    /// Returns P(|target>) = |<target | psi>|^2.
    pub fn fock_prob(&self, target: &[usize]) -> Result<f64> {
        if target.len() != self.n_modes {
            return Err(PhotonicError::SimulationError("Invalid target length".to_string()));
        }
        let mut idx = 0usize;
        for &n in target {
            if n >= self.cutoff {
                return Ok(0.0);
            }
            idx = idx * self.cutoff + n;
        }
        Ok(self.amplitudes[idx].norm_sqr())
    }

    /// Returns <psi | n_mode | psi>.
    pub fn mean_photon(&self, mode: usize) -> Result<f64> {
        if mode >= self.n_modes {
            return Err(PhotonicError::SimulationError("Mode out of bounds".to_string()));
        }
        let stride = self.mode_stride(mode);
        let c = self.cutoff;
        let mut sum = 0.0;
        for (idx, amp) in self.amplitudes.iter().enumerate() {
            let n = (idx / stride) % c;
            sum += (n as f64) * amp.norm_sqr();
        }
        Ok(sum)
    }

    /// Returns <psi | x_mode | psi> where x = sqrt(hbar / 2) * (a + a^\dagger).
    pub fn expval_x(&self, mode: usize) -> Result<f64> {
        if mode >= self.n_modes {
            return Err(PhotonicError::SimulationError("Mode out of bounds".to_string()));
        }
        let stride = self.mode_stride(mode);
        let c = self.cutoff;
        let x_scale = (self.hbar / 2.0).sqrt();
        let mut sum = 0.0;
        for (idx, &amp) in self.amplitudes.iter().enumerate() {
            let n = (idx / stride) % c;
            if n + 1 < c {
                let amp_up = self.amplitudes[idx + stride];
                let prod = amp.conj() * amp_up;
                sum += 2.0 * x_scale * ((n + 1) as f64).sqrt() * prod.re;
            }
        }
        Ok(sum)
    }

    /// Returns <psi | psi>.
    pub fn norm(&self) -> f64 {
        self.amplitudes.iter().map(|a| a.norm_sqr()).sum()
    }
}

fn matmul_c64(a: &MatrixC64, b: &MatrixC64) -> MatrixC64 {
    let n = a.rows;
    let mut out = MatrixC64::zeros(n, n);
    for r in 0..n {
        for c in 0..n {
            let mut sum = Complex::ZERO;
            for k in 0..n {
                sum += a.get(r, k) * b.get(k, c);
            }
            out.set(r, c, sum);
        }
    }
    out
}

/// Dense matrix exponential exp(A) via scaling-and-squaring Taylor series.
fn matrix_exp(a: &MatrixC64) -> MatrixC64 {
    let n = a.rows;
    let mut norm_inf = 0.0f64;
    for r in 0..n {
        let mut row_sum = 0.0;
        for c in 0..n {
            row_sum += a.get(r, c).norm();
        }
        if row_sum > norm_inf {
            norm_inf = row_sum;
        }
    }
    let mut s = 0u32;
    let mut scaled_norm = norm_inf;
    while scaled_norm > 0.25 && s < 24 {
        s += 1;
        scaled_norm *= 0.5;
    }
    let scale = 0.5f64.powi(s as i32);
    let mut m = MatrixC64::zeros(n, n);
    for r in 0..n {
        for c in 0..n {
            m.set(r, c, a.get(r, c) * scale);
        }
    }

    let mut res = MatrixC64::identity(n);
    let mut term = MatrixC64::identity(n);
    for k in 1..=24 {
        term = matmul_c64(&term, &m);
        let inv_k = 1.0 / (k as f64);
        let mut max_elem = 0.0f64;
        for r in 0..n {
            for c in 0..n {
                let v = term.get(r, c) * inv_k;
                term.set(r, c, v);
                res.set(r, c, res.get(r, c) + v);
                let ns = v.norm_sqr();
                if ns > max_elem {
                    max_elem = ns;
                }
            }
        }
        if max_elem < 1e-32 {
            break;
        }
    }

    for _ in 0..s {
        res = matmul_c64(&res, &res);
    }
    res
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_fock_displacement_and_kerr() {
        let mut st = FockStateVector::from_fock(1, 20, &[0], 2.0).unwrap();
        st.apply_displacement(0, 1.0, 0.0).unwrap();
        assert!((st.mean_photon(0).unwrap() - 1.0).abs() < 1e-10);
        assert!((st.expval_x(0).unwrap() - 2.0).abs() < 1e-10);
        st.apply_kerr(0, 0.25).unwrap();
        assert!((st.norm() - 1.0).abs() < 1e-10);
    }
}
