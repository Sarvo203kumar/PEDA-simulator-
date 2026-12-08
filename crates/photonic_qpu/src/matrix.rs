//! Unitary matrix operations and Glynn/Ryser matrix permanent algorithms.

use crate::complex::Complex;
use crate::fock::FockState;

#[derive(Clone, Debug, PartialEq)]
pub struct UnitaryMatrix {
    pub size: usize,
    pub data: Vec<Complex>,
}

impl UnitaryMatrix {
    pub fn new(size: usize, data: Vec<Complex>) -> Self {
        assert_eq!(data.len(), size * size, "Matrix data length mismatch");
        Self { size, data }
    }

    pub fn identity(size: usize) -> Self {
        let mut data = vec![Complex::ZERO; size * size];
        for i in 0..size {
            data[i * size + i] = Complex::ONE;
        }
        Self { size, data }
    }

    #[inline(always)]
    pub fn get(&self, r: usize, c: usize) -> Complex {
        self.data[r * self.size + c]
    }

    #[inline(always)]
    pub fn set(&mut self, r: usize, c: usize, val: Complex) {
        self.data[r * self.size + c] = val;
    }

    /// Multiply two unitary matrices: C = A * B
    pub fn matmul(&self, rhs: &UnitaryMatrix) -> Self {
        assert_eq!(self.size, rhs.size, "Matrix size mismatch in multiplication");
        let n = self.size;
        let mut out = vec![Complex::ZERO; n * n];

        for i in 0..n {
            for k in 0..n {
                let a_ik = self.get(i, k);
                if a_ik == Complex::ZERO {
                    continue;
                }
                for j in 0..n {
                    out[i * n + j] += a_ik * rhs.get(k, j);
                }
            }
        }
        Self { size: n, data: out }
    }

    /// Embed an active 2-mode gate acting on modes (m1, m2) into the full m-mode system.
    pub fn embed_2mode(full_size: usize, m1: usize, m2: usize, gate_2x2: &UnitaryMatrix) -> Self {
        assert_eq!(gate_2x2.size, 2);
        assert!(m1 < full_size && m2 < full_size);
        let mut full = Self::identity(full_size);

        full.set(m1, m1, gate_2x2.get(0, 0));
        full.set(m1, m2, gate_2x2.get(0, 1));
        full.set(m2, m1, gate_2x2.get(1, 0));
        full.set(m2, m2, gate_2x2.get(1, 1));

        full
    }

    /// Embed an active single-mode phase shift on mode m into full m-mode system.
    pub fn embed_1mode(full_size: usize, mode: usize, phase: Complex) -> Self {
        assert!(mode < full_size);
        let mut full = Self::identity(full_size);
        full.set(mode, mode, phase);
        full
    }

    /// Computes the conjugate transpose (adjoint / dagger): U^\dagger_{ij} = U^*_{ji}
    pub fn dagger(&self) -> Self {
        let n = self.size;
        let mut out = vec![Complex::ZERO; n * n];
        for i in 0..n {
            for j in 0..n {
                out[j * n + i] = self.get(i, j).conj();
            }
        }
        Self { size: n, data: out }
    }

    /// Computes the exact matrix permanent using Ryser's algorithm with Gray codes:
    /// Perm(A) = \sum_{S} (-1)^{n - |S|} \prod_{i=1}^n (\sum_{j \in S} A_{ij})
    pub fn permanent(mat: &[Vec<Complex>]) -> Complex {
        let n = mat.len();
        if n == 0 {
            return Complex::ONE;
        }
        if n == 1 {
            return mat[0][0];
        }
        if n == 2 {
            return mat[0][0] * mat[1][1] + mat[0][1] * mat[1][0];
        }

        let num_subsets = 1usize << n;
        let mut row_sums = vec![Complex::ZERO; n];
        let mut total_perm = Complex::ZERO;

        for s in 1..num_subsets {
            let k = s.count_ones() as usize;
            let sign = if (n - k) % 2 == 1 { -1.0 } else { 1.0 };

            for i in 0..n {
                row_sums[i] = Complex::ZERO;
            }

            for j in 0..n {
                if (s & (1 << j)) != 0 {
                    for i in 0..n {
                        row_sums[i] += mat[i][j];
                    }
                }
            }

            let mut prod = Complex::ONE;
            for i in 0..n {
                prod *= row_sums[i];
            }

            total_perm += prod * sign;
        }

        total_perm
    }

    /// Calculates quantum photonic transition amplitude <out_state | U | in_state>:
    /// Amplitude = Perm(U_{in, out}) / sqrt(prod(in_i!) * prod(out_j!))
    pub fn transition_amplitude(&self, in_state: &FockState, out_state: &FockState) -> Complex {
        assert_eq!(self.size, in_state.num_modes());
        assert_eq!(self.size, out_state.num_modes());

        let total_in = in_state.total_photons();
        let total_out = out_state.total_photons();

        if total_in != total_out {
            return Complex::ZERO;
        }
        if total_in == 0 {
            return Complex::ONE;
        }

        // Build submatrix repeating rows and columns
        let mut submat: Vec<Vec<Complex>> = Vec::with_capacity(total_in);
        for (row_mode, &count) in in_state.modes.iter().enumerate() {
            for _ in 0..count {
                let mut row = Vec::with_capacity(total_out);
                for (col_mode, &out_count) in out_state.modes.iter().enumerate() {
                    let val = self.get(row_mode, col_mode);
                    for _ in 0..out_count {
                        row.push(val);
                    }
                }
                submat.push(row);
            }
        }

        let perm = Self::permanent(&submat);
        let norm_factor = (in_state.factorial_prod() * out_state.factorial_prod()).sqrt();
        perm / norm_factor
    }
}
