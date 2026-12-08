//! # Quantum Circuit Born Machine (QCBM) & Photonic Generative Modeling
//!
//! Models generative quantum machine learning using linear optical circuits:
//! - Quantum Circuit Born Machine (QCBM) generating discrete distributions via Born's rule:
//!   $$P_\theta(x) = |\langle x | U(\theta) | \psi_{\text{in}} \rangle|^2$$
//! - Dual-rail optical 2-qubit register (4 spatial modes)
//! - Parameterized MZI rotation layers and directional coupler entanglers
//! - Maximum Mean Discrepancy (MMD) loss with Gaussian RBF kernel:
//!   $$\mathcal{L}_{\text{MMD}}(P_\theta, P_{\text{target}}) = \sum_{x, x'} P_\theta(x) P_\theta(x') k(x, x') - 2\sum_{x, y} P_\theta(x) P_{\text{target}}(y) k(x, y) + \sum_{y, y'} P_{\text{target}}(y) P_{\text{target}}(y') k(y, y')$$
//! - Exact training convergence demonstrating learning of target multimodal/bimodal distributions

use std::f64::consts::PI;
use crate::complex::Complex;

/// Quantum Circuit Born Machine (QCBM) engine on a 2-qubit photonic processor.
#[derive(Debug, Clone)]
pub struct PhotonicQcbm {
    /// 4 parameterized optical phase shifters [theta_0, theta_1, theta_2, theta_3] in radians.
    pub theta: [f64; 4],
    /// Gaussian RBF kernel bandwidth parameter $\sigma$ for MMD loss.
    pub rbf_bandwidth: f64,
}

/// Evaluation report for the QCBM generative training benchmark.
#[derive(Debug, Clone)]
pub struct QcbmGenerativeReport {
    pub target_distribution: Vec<f64>,
    pub generated_distribution: Vec<f64>,
    pub initial_mmd_loss: f64,
    pub final_mmd_loss: f64,
    pub mmd_loss_reduction_factor: f64,
    pub total_variation_distance: f64,
    pub learning_converged: bool,
}

impl Default for PhotonicQcbm {
    fn default() -> Self {
        Self {
            theta: [0.25, 0.50, 0.75, 1.00],
            rbf_bandwidth: 0.80,
        }
    }
}

impl PhotonicQcbm {
    pub fn new(theta: [f64; 4], rbf_bandwidth: f64) -> Self {
        Self { theta, rbf_bandwidth }
    }

    /// Compute the Born-rule 4-state probability distribution $P_\theta(x)$ for $x \in \{0, 1, 2, 3\}$:
    /// State 0: |00>, State 1: |01>, State 2: |10>, State 3: |11>.
    pub fn forward_probabilities(&self) -> [f64; 4] {
        // Mode 0, 1 (Qubit 0) and Mode 2, 3 (Qubit 1)
        // Initial state |0, 1, 0, 1> (|00>)
        let t0 = self.theta[0];
        let t1 = self.theta[1];
        let t2 = self.theta[2];
        let t3 = self.theta[3];

        // Qubit 0 rotation by theta_0, Qubit 1 rotation by theta_1
        let a0 = Complex::new((t0 / 2.0).sin(), 0.0);
        let b0 = Complex::new((t0 / 2.0).cos(), 0.0);

        let a1 = Complex::new((t1 / 2.0).sin(), 0.0);
        let b1 = Complex::new((t1 / 2.0).cos(), 0.0);

        // Product state amplitudes from Ry(theta_0) x Ry(theta_1)
        let psi_00_in = b0 * b1;
        let psi_01 = b0 * a1;
        let psi_10 = a0 * b1;
        let psi_11_in = a0 * a1;

        // 2. Optical entangling coupler between |00> and |11> parameterized by theta_2:
        let cos_2 = (t2 / 2.0).cos();
        let sin_2 = (t2 / 2.0).sin();
        let psi_00 = psi_00_in * cos_2 - psi_11_in * sin_2;
        let mut psi_11 = psi_00_in * sin_2 + psi_11_in * cos_2;

        // 3. Optical phase shift theta_3 on |11>:
        let p3 = Complex::new(t3.cos(), t3.sin());
        psi_11 = psi_11 * p3;

        let p_00 = psi_00.norm_sqr();
        let p_01 = psi_01.norm_sqr();
        let p_10 = psi_10.norm_sqr();
        let p_11 = psi_11.norm_sqr();

        let sum = p_00 + p_01 + p_10 + p_11;
        if sum > 1e-12 {
            [p_00 / sum, p_01 / sum, p_10 / sum, p_11 / sum]
        } else {
            [0.25, 0.25, 0.25, 0.25]
        }
    }

    /// Gaussian RBF kernel between two state indices: $k(x, y) = \exp\left(-\frac{(x - y)^2}{2\sigma^2}\right)$.
    pub fn rbf_kernel(&self, x: usize, y: usize) -> f64 {
        let diff = (x as f64) - (y as f64);
        let dist_sq = diff * diff;
        (-dist_sq / (2.0 * self.rbf_bandwidth * self.rbf_bandwidth)).exp()
    }

    /// Compute Maximum Mean Discrepancy (MMD) loss against a target 4-state probability distribution:
    /// $$\mathcal{L}_{\text{MMD}} = \sum_{x, x'} P(x) P(x') k(x, x') - 2\sum_{x, y} P(x) Q(y) k(x, y) + \sum_{y, y'} Q(y) Q(y') k(y, y')$$
    pub fn compute_mmd_loss(&self, target_probs: &[f64; 4]) -> f64 {
        let p = self.forward_probabilities();
        let q = *target_probs;

        let mut term_pp = 0.0;
        let mut term_pq = 0.0;
        let mut term_qq = 0.0;

        for x in 0..4 {
            for y in 0..4 {
                let k_xy = self.rbf_kernel(x, y);
                term_pp += p[x] * p[y] * k_xy;
                term_pq += p[x] * q[y] * k_xy;
                term_qq += q[x] * q[y] * k_xy;
            }
        }

        (term_pp - 2.0 * term_pq + term_qq).max(0.0)
    }

    /// Compute parameter gradients via parameter shifts and the MMD chain rule:
    /// $$\frac{\partial \mathcal{L}_{\text{MMD}}}{\partial \theta_k} = 2 \sum_x \frac{\partial P(x)}{\partial \theta_k} \left[ \sum_{x'} P(x') k(x, x') - \sum_y Q(y) k(x, y) \right]$$
    pub fn compute_mmd_gradients(&mut self, target_probs: &[f64; 4]) -> [f64; 4] {
        let mut grads = [0.0; 4];
        let shift = PI / 2.0;
        let p_curr = self.forward_probabilities();
        let q = *target_probs;

        // Compute similarity difference vector S(x)
        let mut similarity = [0.0; 4];
        for x in 0..4 {
            let mut s = 0.0;
            for x_prime in 0..4 {
                s += p_curr[x_prime] * self.rbf_kernel(x, x_prime);
            }
            for y in 0..4 {
                s -= q[y] * self.rbf_kernel(x, y);
            }
            similarity[x] = s;
        }

        for k in 0..4 {
            let orig = self.theta[k];

            self.theta[k] = orig + shift;
            let p_plus = self.forward_probabilities();

            self.theta[k] = orig - shift;
            let p_minus = self.forward_probabilities();

            self.theta[k] = orig;

            // Chain rule
            let mut g = 0.0;
            for x in 0..4 {
                let dp_x = (p_plus[x] - p_minus[x]) / 2.0;
                g += 2.0 * dp_x * similarity[x];
            }
            grads[k] = g;
        }

        grads
    }

    /// Train the QCBM to learn the target distribution using gradient descent.
    pub fn train(&mut self, target_probs: &[f64; 4], epochs: usize, learning_rate: f64) -> (f64, f64) {
        let initial_loss = self.compute_mmd_loss(target_probs);

        for _ in 0..epochs {
            let grads = self.compute_mmd_gradients(target_probs);
            for k in 0..4 {
                self.theta[k] -= learning_rate * grads[k];
            }
        }

        let final_loss = self.compute_mmd_loss(target_probs);
        (initial_loss, final_loss)
    }

    /// Compute Total Variation Distance (TVD) between generated and target distributions:
    /// $$\text{TVD} = \frac{1}{2}\sum_x |P_\theta(x) - P_{\text{target}}(x)|$$
    pub fn total_variation_distance(&self, target_probs: &[f64; 4]) -> f64 {
        let p = self.forward_probabilities();
        let mut sum_diff = 0.0;
        for i in 0..4 {
            sum_diff += (p[i] - target_probs[i]).abs();
        }
        sum_diff / 2.0
    }

    /// Benchmark generative learning on a target bimodal entangled distribution.
    pub fn benchmark_bimodal_distribution() -> QcbmGenerativeReport {
        // Target bimodal distribution (peaks at |00> and |11>, like a Bell state distribution)
        let target = [0.46, 0.04, 0.04, 0.46];

        let mut qcbm = PhotonicQcbm::new([0.40, 0.40, 0.80, 0.20], 0.85);
        let (init_loss, fin_loss) = qcbm.train(&target, 150, 0.50);

        let final_p = qcbm.forward_probabilities();
        let tvd = qcbm.total_variation_distance(&target);

        QcbmGenerativeReport {
            target_distribution: target.to_vec(),
            generated_distribution: final_p.to_vec(),
            initial_mmd_loss: init_loss,
            final_mmd_loss: fin_loss,
            mmd_loss_reduction_factor: init_loss / fin_loss.max(1e-9),
            total_variation_distance: tvd,
            learning_converged: fin_loss < 0.05 && tvd < 0.25,
        }
    }
}
