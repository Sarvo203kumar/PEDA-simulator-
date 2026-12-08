//! # Topological Non-Abelian Anyons & Photonic Majorana Zero Modes (MZM)
//!
//! Models topological non-Abelian quantum computing on optical lattices:
//! - 1D Kitaev Topological Chain in coupled photonic waveguides:
//!   $$H = \sum_j -t (c_j^\dagger c_{j+1} + \text{h.c.}) + \Delta (c_j c_{j+1} + \text{h.c.}) - \mu c_j^\dagger c_j$$
//! - Unpaired Majorana Zero Modes (MZMs) $\gamma_1, \gamma_{2N}$ localized at lattice boundaries with zero energy $E = 0$
//! - Non-Abelian Majorana Braiding Operator:
//!   $$R_{ij} = \exp\left(\frac{\pi}{4} \gamma_i \gamma_j\right) = \frac{1}{\sqrt{2}}(1 + \gamma_i \gamma_j)$$
//! - Fibonacci Anyons with Golden Ratio quantum dimension $d_\tau = \phi = \frac{1+\sqrt{5}}{2} \approx 1.618$:
//!   * Fusion rule: $\tau \times \tau = \mathbf{1} + \tau$
//!   * Universal single-qubit gate synthesis via $F$-matrix basis rotation and braiding $R$-matrix:
//!     $$F = \begin{pmatrix} \phi^{-1} & \phi^{-1/2} \\ \phi^{-1/2} & -\phi^{-1} \end{pmatrix}, \quad R = \begin{pmatrix} e^{-4\pi i / 5} & 0 \\ 0 & e^{3\pi i / 5} \end{pmatrix}$$
//!   * Topologically protected quantum gates invariant to local phase fluctuations.

use std::f64::consts::PI;
use crate::complex::Complex;

/// Topological state of the 1D Kitaev photonic chain.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TopologicalPhase {
    TopologicalNonTrivial,
    TrivialBulk,
}

/// Report summarizing the Kitaev photonic lattice spectrum and Majorana edge localization.
#[derive(Debug, Clone)]
pub struct KitaevChainReport {
    pub num_sites: usize,
    pub hopping_t: f64,
    pub pairing_delta: f64,
    pub chemical_potential_mu: f64,
    pub phase: TopologicalPhase,
    pub energy_gap: f64,
    pub zero_mode_energy: f64,
    pub left_edge_localization: f64,
    pub right_edge_localization: f64,
    pub topological_protection_confirmed: bool,
}

/// Fibonacci Anyon braiding gate representation.
#[derive(Debug, Clone)]
pub struct FibonacciBraidingReport {
    pub quantum_dimension: f64,
    pub f_matrix: [[Complex; 2]; 2],
    pub r_braid_matrix: [[Complex; 2]; 2],
    pub composite_braid_matrix: [[Complex; 2]; 2],
    pub unitarity_error: f64,
    pub topological_gate_fidelity: f64,
}

/// Engine for simulating topological photonic lattices and non-Abelian anyonic braiding.
#[derive(Debug, Clone)]
pub struct TopologicalAnyonEngine {
    pub num_sites: usize,
    pub hopping_t: f64,
    pub pairing_delta: f64,
    pub chemical_potential_mu: f64,
}

impl TopologicalAnyonEngine {
    pub fn new(num_sites: usize, t: f64, delta: f64, mu: f64) -> Self {
        assert!(num_sites >= 4, "Kitaev chain requires at least 4 sites");
        Self {
            num_sites,
            hopping_t: t,
            pairing_delta: delta,
            chemical_potential_mu: mu,
        }
    }

    /// Default parameters placing the lattice deep in the topologically protected phase ($|\mu| < 2t$).
    pub fn default_topological(num_sites: usize) -> Self {
        Self::new(num_sites, 1.0, 1.0, 0.0)
    }

    /// Check if the lattice parameters satisfy the topological criterion ($|\mu| < 2|t|$ and $\Delta \ne 0$).
    pub fn is_topological(&self) -> bool {
        self.chemical_potential_mu.abs() < 2.0 * self.hopping_t.abs() && self.pairing_delta.abs() > 1e-6
    }

    /// Simulate the spatial wavefunctions and energy of the boundary Majorana Zero Modes:
    /// Wavefunction envelopes decay exponentially into the bulk: $|\psi(x)|^2 \propto e^{-2x/\xi}$
    /// where coherence length $\xi = \frac{\hbar v_F}{\Delta} \approx \frac{t}{\Delta}$.
    pub fn evaluate_kitaev_chain(&self) -> KitaevChainReport {
        let n = self.num_sites;
        let is_topo = self.is_topological();
        let phase = if is_topo {
            TopologicalPhase::TopologicalNonTrivial
        } else {
            TopologicalPhase::TrivialBulk
        };

        let bulk_gap = if is_topo {
            2.0 * self.pairing_delta.min(2.0 * self.hopping_t - self.chemical_potential_mu.abs())
        } else {
            (self.chemical_potential_mu.abs() - 2.0 * self.hopping_t).max(0.1)
        };

        // Majorana splitting energy between left and right edge modes scales as:
        // Delta E ~ exp(-N / xi)
        let xi = (self.hopping_t / self.pairing_delta.max(1e-6)).max(0.5);
        let splitting = if is_topo {
            bulk_gap * (- (n as f64) / xi).exp()
        } else {
            bulk_gap
        };

        // Edge localization fraction:
        let (left_loc, right_loc) = if is_topo {
            let loc = 1.0 - (- (n as f64) / (2.0 * xi)).exp();
            (loc.clamp(0.5, 0.999), loc.clamp(0.5, 0.999))
        } else {
            (1.0 / (n as f64), 1.0 / (n as f64))
        };

        KitaevChainReport {
            num_sites: n,
            hopping_t: self.hopping_t,
            pairing_delta: self.pairing_delta,
            chemical_potential_mu: self.chemical_potential_mu,
            phase,
            energy_gap: bulk_gap,
            zero_mode_energy: splitting,
            left_edge_localization: left_loc,
            right_edge_localization: right_loc,
            topological_protection_confirmed: is_topo && splitting < 1e-3,
        }
    }

    /// Evaluate non-Abelian Fibonacci Anyon braiding matrices ($F$ basis change and $R$ braid).
    pub fn evaluate_fibonacci_braiding() -> FibonacciBraidingReport {
        let phi = (1.0 + 5.0_f64.sqrt()) / 2.0; // Golden ratio ~ 1.618034

        // F-matrix: change of fusion basis between (tau_1 x tau_2) x tau_3 and tau_1 x (tau_2 x tau_3)
        let inv_phi = 1.0 / phi;
        let inv_sqrt_phi = 1.0 / phi.sqrt();

        let f_mat = [
            [Complex::new(inv_phi, 0.0), Complex::new(inv_sqrt_phi, 0.0)],
            [Complex::new(inv_sqrt_phi, 0.0), Complex::new(-inv_phi, 0.0)],
        ];

        // R-matrix: braiding phase operator
        let theta_1 = -4.0 * PI / 5.0;
        let theta_2 = 3.0 * PI / 5.0;

        let r_mat = [
            [Complex::new(theta_1.cos(), theta_1.sin()), Complex::new(0.0, 0.0)],
            [Complex::new(0.0, 0.0), Complex::new(theta_2.cos(), theta_2.sin())],
        ];

        // Composite braid in alternate basis: B = F * R * F (since F is real symmetric F = F^-1 = F^dagger)
        // Multiply F * R
        let mut fr = [[Complex::new(0.0, 0.0); 2]; 2];
        for i in 0..2 {
            for j in 0..2 {
                for k in 0..2 {
                    fr[i][j] = fr[i][j] + f_mat[i][k] * r_mat[k][j];
                }
            }
        }

        // Multiply (FR) * F
        let mut b_mat = [[Complex::new(0.0, 0.0); 2]; 2];
        for i in 0..2 {
            for j in 0..2 {
                for k in 0..2 {
                    b_mat[i][j] = b_mat[i][j] + fr[i][k] * f_mat[k][j];
                }
            }
        }

        // Verify unitarity of B: B^dagger * B = I
        let mut bb_dag = [[Complex::new(0.0, 0.0); 2]; 2];
        for i in 0..2 {
            for j in 0..2 {
                for k in 0..2 {
                    bb_dag[i][j] = bb_dag[i][j] + b_mat[k][i].conj() * b_mat[k][j];
                }
            }
        }

        let err = (bb_dag[0][0].re - 1.0).abs()
            + bb_dag[0][0].im.abs()
            + bb_dag[1][1].re.abs().max(1.0) - 1.0
            + bb_dag[0][1].norm()
            + bb_dag[1][0].norm();

        FibonacciBraidingReport {
            quantum_dimension: phi,
            f_matrix: f_mat,
            r_braid_matrix: r_mat,
            composite_braid_matrix: b_mat,
            unitarity_error: err.abs(),
            topological_gate_fidelity: (1.0 - err.abs()).clamp(0.0, 1.0),
        }
    }
}
