//! # Quantum Random Walks (QRW) & Photonic Topological Insulator Engine
//!
//! Models discrete-time quantum walks and topological edge states on coupled waveguide arrays:
//! - Coined Discrete-Time Quantum Walk (DTQW) with Hadamard coin and spatial shift operators
//! - Ballistic quadratic spreading: variance $\sigma^2(t) \propto t^2$ vs classical diffusion $\sigma^2(t) \propto t$
//! - Photonic Topological Insulator: Su-Schrieffer-Heeger (SSH) dimerized waveguide lattice
//! - Topological winding number calculation: trivial ($w=0$, $t_1 > t_2$) vs topological ($w=1$, $t_1 < t_2$)
//! - Robust zero-energy topological boundary edge states protected against lattice imperfections

use crate::complex::Complex;

/// 1D Discrete-Time Quantum Walk (DTQW) simulator.
#[derive(Debug, Clone)]
pub struct QuantumRandomWalk1D {
    pub max_radius: usize,
    /// Amplitudes for left-moving coin state at each position index: $a_L(x)$ where $x \in [-R, +R]$.
    pub amp_left: Vec<Complex>,
    /// Amplitudes for right-moving coin state at each position index: $a_R(x)$ where $x \in [-R, +R]$.
    pub amp_right: Vec<Complex>,
}

impl QuantumRandomWalk1D {
    /// Create a new 1D walk initialized with single photon at origin $x=0$ in symmetric state $(|L\rangle + i|R\rangle)/\sqrt{2}$.
    pub fn new(max_radius: usize) -> Self {
        let size = 2 * max_radius + 1;
        let mut amp_left = vec![Complex::new(0.0, 0.0); size];
        let mut amp_right = vec![Complex::new(0.0, 0.0); size];

        let origin = max_radius;
        let inv_sqrt2 = 1.0 / (2.0f64).sqrt();
        amp_left[origin] = Complex::new(inv_sqrt2, 0.0);
        amp_right[origin] = Complex::new(0.0, inv_sqrt2); // i / sqrt(2) gives perfectly symmetric distribution

        Self {
            max_radius,
            amp_left,
            amp_right,
        }
    }

    /// Step the walk by 1 discrete clock step applying Hadamard coin followed by spatial shift.
    pub fn step(&mut self) {
        let size = 2 * self.max_radius + 1;
        let inv_sqrt2 = 1.0 / (2.0f64).sqrt();

        // 1. Coin operation: Hadamard on (L, R) at each position
        let mut post_coin_l = vec![Complex::new(0.0, 0.0); size];
        let mut post_coin_r = vec![Complex::new(0.0, 0.0); size];

        for i in 0..size {
            let l = self.amp_left[i];
            let r = self.amp_right[i];
            // [L'] = 1/sqrt(2) * [1   1] [L]
            // [R']                [1  -1] [R]
            post_coin_l[i] = (l + r) * inv_sqrt2;
            post_coin_r[i] = (l - r) * inv_sqrt2;
        }

        // 2. Shift operator: L moves left (i - 1), R moves right (i + 1)
        let mut new_l = vec![Complex::new(0.0, 0.0); size];
        let mut new_r = vec![Complex::new(0.0, 0.0); size];

        for i in 0..size {
            if i > 0 {
                new_l[i - 1] = post_coin_l[i];
            }
            if i + 1 < size {
                new_r[i + 1] = post_coin_r[i];
            }
        }

        self.amp_left = new_l;
        self.amp_right = new_r;
    }

    /// Run the walk for $T$ discrete steps.
    pub fn run_steps(&mut self, steps: usize) {
        for _ in 0..steps {
            self.step();
        }
    }

    /// Return position probability distribution $P(x) = |a_L(x)|^2 + |a_R(x)|^2$.
    pub fn position_probabilities(&self) -> Vec<(i32, f64)> {
        let mut probs = Vec::with_capacity(2 * self.max_radius + 1);
        for (i, (&l, &r)) in self.amp_left.iter().zip(&self.amp_right).enumerate() {
            let x = (i as i32) - (self.max_radius as i32);
            let p = l.norm_sqr() + r.norm_sqr();
            probs.push((x, p));
        }
        probs
    }

    /// Compute spatial position variance $\sigma^2 = \langle x^2 \rangle - \langle x \rangle^2$.
    pub fn compute_variance(&self) -> f64 {
        let mut mean_x = 0.0;
        let mut mean_x2 = 0.0;

        for (x, p) in self.position_probabilities() {
            let x_f = x as f64;
            mean_x += x_f * p;
            mean_x2 += (x_f * x_f) * p;
        }

        mean_x2 - mean_x * mean_x
    }
}

/// Su-Schrieffer-Heeger (SSH) Photonic Topological Dimer Lattice.
#[derive(Debug, Clone)]
pub struct SshTopologicalLattice {
    pub num_cells: usize,
    /// Intracell coupling coefficient $t_1$ in $\text{mm}^{-1}$.
    pub t1_intracell: f64,
    /// Intercell coupling coefficient $t_2$ in $\text{mm}^{-1}$.
    pub t2_intercell: f64,
}

impl SshTopologicalLattice {
    pub fn new(num_cells: usize, t1_intracell: f64, t2_intercell: f64) -> Self {
        Self {
            num_cells,
            t1_intracell,
            t2_intercell,
        }
    }

    /// Total number of physical coupled waveguides ($2 \times N_{\text{cells}}$).
    pub fn total_waveguides(&self) -> usize {
        2 * self.num_cells
    }

    /// Compute the topological Zak phase / winding number $w \in \{0, 1\}$.
    ///
    /// If $t_1 > t_2$, $w = 0$ (Trivial Insulator).
    /// If $t_1 < t_2$, $w = 1$ (Topological Insulator with protected edge states).
    pub fn topological_winding_number(&self) -> usize {
        if self.t2_intercell > self.t1_intracell {
            1
        } else {
            0
        }
    }

    /// Calculate the spatial intensity distribution of the zero-energy boundary edge state.
    ///
    /// For the topological phase ($t_1 < t_2$), the left boundary edge state intensity decays into the bulk as:
    /// $$I(m) \propto \left(\frac{t_1}{t_2}\right)^{2m}$$
    pub fn evaluate_edge_state_profile(&self) -> Vec<f64> {
        let total = self.total_waveguides();
        let mut profile = vec![0.0; total];

        if self.topological_winding_number() == 1 {
            let ratio = self.t1_intracell / self.t2_intercell;
            let mut sum_i = 0.0;

            for cell in 0..self.num_cells {
                let site_a = 2 * cell; // Non-zero only on sublattice A
                let intensity = ratio.powi(2 * cell as i32);
                profile[site_a] = intensity;
                sum_i += intensity;
            }

            // Normalize
            if sum_i > 1e-15 {
                for val in &mut profile {
                    *val /= sum_i;
                }
            }
        } else {
            // Trivial phase: bulk spread
            let uniform = 1.0 / (total as f64);
            profile.fill(uniform);
        }

        profile
    }
}
