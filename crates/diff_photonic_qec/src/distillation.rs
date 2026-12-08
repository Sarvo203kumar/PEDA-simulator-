//! # Magic State Distillation & Fault-Tolerant Threshold Scaling
//! Implements 15-to-1 Bravyi-Kitaev magic state distillation factories
//! and topological optical quantum error rate scaling laws.

#[derive(Debug, Clone)]
pub struct MagicStateFactory {
    pub input_error_rate: f64,
    pub num_factories: usize,
    pub threshold_p_loss: f64,
}

impl Default for MagicStateFactory {
    fn default() -> Self {
        Self {
            input_error_rate: 0.01, // 1% raw injected T-state infidelity
            num_factories: 15,
            threshold_p_loss: 0.012, // 1.2% optical topological threshold
        }
    }
}

impl MagicStateFactory {
    pub fn new(input_error_rate: f64) -> Self {
        Self {
            input_error_rate,
            ..Default::default()
        }
    }

    /// Evaluates output error rate of a single 15-to-1 Bravyi-Kitaev distillation round:
    /// epsilon_out = 35 * epsilon_in^3 + O(epsilon_in^4)
    pub fn distill_round(&self, current_epsilon: f64) -> f64 {
        35.0 * current_epsilon.powi(3)
    }

    /// Computes the success probability of the 15-to-1 distillation:
    /// P_succ = 1 - 15 * epsilon_in
    pub fn success_probability(&self, current_epsilon: f64) -> f64 {
        (1.0 - 15.0 * current_epsilon).clamp(0.0, 1.0)
    }

    /// Distills through N concatenated factory rounds.
    pub fn multi_round_distill(&self, rounds: usize) -> (f64, f64) {
        let mut eps = self.input_error_rate;
        let mut total_prob = 1.0f64;

        for _ in 0..rounds {
            let p = self.success_probability(eps);
            total_prob *= p;
            eps = self.distill_round(eps);
        }

        (eps, total_prob)
    }

    /// Evaluates the logical error rate P_L for a code of distance d under physical loss rate p:
    /// P_L(d, p) = C * (p / p_th)^((d + 1) / 2)
    pub fn logical_error_rate(&self, code_distance: usize, physical_loss_rate: f64) -> f64 {
        let ratio = physical_loss_rate / self.threshold_p_loss;
        let exponent = (code_distance as f64 + 1.0) / 2.0;
        let c = 0.10;
        (c * ratio.powf(exponent)).clamp(1e-18, 1.0)
    }
}
