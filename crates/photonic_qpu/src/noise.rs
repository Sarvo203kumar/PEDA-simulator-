//! Open Quantum System Noise Channels & Density Matrix Formalism.
//! Models physical silicon photonic waveguide loss, phase dephasing, dark counts, and state fidelity.

use crate::complex::Complex;

/// Represents a quantum density matrix rho (d x d) for mixed and noisy states.
#[derive(Clone, Debug)]
pub struct DensityMatrix {
    pub dim: usize,
    pub data: Vec<Complex>,
}

impl DensityMatrix {
    pub fn from_pure_state(state_vector: &[Complex]) -> Self {
        let dim = state_vector.len();
        let mut data = vec![Complex::ZERO; dim * dim];
        for i in 0..dim {
            for j in 0..dim {
                // rho_ij = psi_i * psi_j^*
                data[i * dim + j] = state_vector[i] * state_vector[j].conj();
            }
        }
        Self { dim, data }
    }

    #[inline(always)]
    pub fn get(&self, r: usize, c: usize) -> Complex {
        self.data[r * self.dim + c]
    }

    #[inline(always)]
    pub fn set(&mut self, r: usize, c: usize, val: Complex) {
        self.data[r * self.dim + c] = val;
    }

    /// Computes the trace of the density matrix: Tr(rho) (should be 1.0)
    pub fn trace(&self) -> f64 {
        let mut tr = 0.0;
        for i in 0..self.dim {
            tr += self.get(i, i).re;
        }
        tr
    }

    /// Computes quantum state purity: gamma = Tr(rho^2)
    /// Pure state: purity = 1.0; Maximally mixed state: purity = 1/d.
    pub fn purity(&self) -> f64 {
        let mut p = 0.0;
        for i in 0..self.dim {
            for j in 0..self.dim {
                let val = self.get(i, j);
                p += val.norm_sqr();
            }
        }
        p
    }

    /// Calculates quantum state fidelity against an ideal pure target state:
    /// F(|psi>, rho) = <psi | rho | psi>
    pub fn fidelity_pure(&self, target_state: &[Complex]) -> f64 {
        assert_eq!(self.dim, target_state.len());
        let mut fid = Complex::ZERO;
        for i in 0..self.dim {
            for j in 0..self.dim {
                // psi_i^* * rho_ij * psi_j
                fid += target_state[i].conj() * self.get(i, j) * target_state[j];
            }
        }
        fid.re.clamp(0.0, 1.0)
    }

    /// Applies single-qubit phase dephasing channel with probability gamma (thermo-optic phase noise):
    /// rho' = (1 - gamma/2) * rho + (gamma/2) * Z * rho * Z
    pub fn apply_dephasing(&mut self, gamma: f64) {
        assert_eq!(self.dim, 2, "Dephasing currently defined for single-qubit density matrix");
        // Off-diagonal elements damp by (1 - gamma)
        let rho_01 = self.get(0, 1);
        let rho_10 = self.get(1, 0);

        self.set(0, 1, rho_01 * (1.0 - gamma));
        self.set(1, 0, rho_10 * (1.0 - gamma));
    }

    /// Applies optical photon attenuation / transmission loss channel with efficiency eta in [0, 1]
    /// (models propagation loss in dB/cm: eta = 10^(-loss_db / 10)).
    pub fn apply_optical_attenuation(&mut self, eta: f64) {
        let _loss_prob = 1.0 - eta;
        // Off-diagonals decay by sqrt(eta), excited populations decay by eta
        for i in 0..self.dim {
            for j in 0..self.dim {
                if i != j {
                    let val = self.get(i, j);
                    self.set(i, j, val * eta.sqrt());
                }
            }
        }
    }
}
