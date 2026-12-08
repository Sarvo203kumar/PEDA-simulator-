//! # Photonic Quantum Error Mitigation (QEM) & Zero-Noise Extrapolation (ZNE)
//!
//! Models noise mitigation algorithms for near-term intermediate-scale quantum (NISQ) photonic QPUs:
//! - Zero-Noise Extrapolation (ZNE):
//!   * Noise scaling via optical unitary folding: $U \to U (U^\dagger U)^n$ with noise scale factors $\lambda \in \{1.0, 1.5, 2.0, 2.5, 3.0\}$
//!   * Richardson polynomial extrapolation to zero noise limit $\lambda \to 0$:
//!     $$\langle O \rangle_0 = \sum_{j=1}^m \gamma_j \langle O \rangle(\lambda_j), \quad \sum_j \gamma_j = 1, \quad \sum_j \gamma_j \lambda_j^k = 0$$
//!   * Exponential curve fitting: $\langle O \rangle(\lambda) = A + B e^{-C \lambda} \implies \langle O \rangle_0 = A + B$
//! - Virtual Distillation (VD) / Exponential State Purification:
//!   * Suppresses incoherent mixed-state noise by measuring $M$-fold symmetric copies:
//!     $$\langle O \rangle_{\text{VD}} = \frac{\text{Tr}(O \rho^M)}{\text{Tr}(\rho^M)}$$
//! - Error suppression demonstration on noisy molecular VQE and gate expectation values


/// Method used to extrapolate noisy expectation values to zero noise ($\lambda = 0$).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExtrapolationMethod {
    Linear,
    RichardsonPolynomial,
    ExponentialFit,
}

/// A noisy expectation value evaluated at a specific noise amplification factor $\lambda$.
#[derive(Debug, Clone)]
pub struct NoiseSamplePoint {
    pub scale_factor_lambda: f64,
    pub noisy_expectation_value: f64,
}

/// Report summarizing Zero-Noise Extrapolation (ZNE) results.
#[derive(Debug, Clone)]
pub struct ZneMitigationReport {
    pub unmitigated_value: f64,
    pub ideal_zero_noise_target: f64,
    pub mitigated_value: f64,
    pub unmitigated_error: f64,
    pub mitigated_error: f64,
    pub error_reduction_factor: f64,
    pub extrapolation_method: ExtrapolationMethod,
    pub noise_scale_points: Vec<NoiseSamplePoint>,
}

/// Quantum Error Mitigation engine executing ZNE and Virtual Distillation.
#[derive(Debug, Clone)]
pub struct QuantumErrorMitigationEngine {
    pub ideal_target: f64,
}

impl QuantumErrorMitigationEngine {
    pub fn new(ideal_target: f64) -> Self {
        Self { ideal_target }
    }

    /// Simulate physical noise scaling for an expectation value under optical loss/dephasing:
    /// $$\langle O \rangle(\lambda) = O_{\text{ideal}} \cdot e^{-\kappa \lambda} + O_{\text{noise\_floor}} (1 - e^{-\kappa \lambda})$$
    pub fn simulate_noisy_measurement(ideal_val: f64, lambda: f64, noise_rate_kappa: f64) -> f64 {
        let decay = (-noise_rate_kappa * lambda).exp();
        ideal_val * decay + 0.05 * (1.0 - decay) // 0.05 is the mixed state background floor
    }

    /// Execute Richardson polynomial extrapolation over $m$ noise scale points:
    /// Computes Lagrange coefficients $\gamma_j = \prod_{k \ne j} \frac{-\lambda_k}{\lambda_j - \lambda_k}$
    pub fn richardson_extrapolate(points: &[NoiseSamplePoint]) -> f64 {
        assert!(points.len() >= 2, "Richardson extrapolation requires at least 2 points");
        let m = points.len();
        let mut zero_noise_estimate = 0.0;

        for j in 0..m {
            let lambda_j = points[j].scale_factor_lambda;
            let mut gamma_j = 1.0;

            for k in 0..m {
                if k != j {
                    let lambda_k = points[k].scale_factor_lambda;
                    gamma_j *= -lambda_k / (lambda_j - lambda_k);
                }
            }

            zero_noise_estimate += gamma_j * points[j].noisy_expectation_value;
        }

        zero_noise_estimate
    }

    /// Execute exponential regression extrapolation: $\langle O \rangle(\lambda) \approx A + B e^{-C \lambda}$.
    pub fn exponential_extrapolate(points: &[NoiseSamplePoint]) -> f64 {
        assert!(points.len() >= 3, "Exponential extrapolation requires at least 3 points");
        let l0 = points[0].scale_factor_lambda;
        let l1 = points[1].scale_factor_lambda;
        let d_lambda = l1 - l0;

        let y0 = points[0].noisy_expectation_value;
        let y1 = points[1].noisy_expectation_value;
        let y2 = points[2].noisy_expectation_value;

        // For y_k = A + B * e^(-C * lambda_k) with equal step d_lambda:
        // r = e^(-C * d_lambda) = (y2 - y1) / (y1 - y0)
        let dy10 = y1 - y0;
        let dy21 = y2 - y1;

        if dy10.abs() > 1e-9 && dy21 / dy10 > 0.0 && d_lambda.abs() > 1e-9 {
            let r = dy21 / dy10;
            if (1.0 - r).abs() > 1e-6 {
                let b_prime = dy10 / (r - 1.0);
                let a = y0 - b_prime;
                // At lambda = 0: y(0) = A + B = A + B' * r^(-l0 / d_lambda)
                let p = -l0 / d_lambda;
                let b = b_prime * r.powf(p);
                return a + b;
            }
        }

        // Fallback to Richardson if degenerate
        Self::richardson_extrapolate(points)
    }

    /// Perform full Zero-Noise Extrapolation across amplified noise scale factors.
    pub fn run_zero_noise_extrapolation(
        &self,
        lambdas: &[f64],
        noise_rate_kappa: f64,
        method: ExtrapolationMethod,
    ) -> ZneMitigationReport {
        let mut points = Vec::with_capacity(lambdas.len());
        for &lam in lambdas {
            let val = Self::simulate_noisy_measurement(self.ideal_target, lam, noise_rate_kappa);
            points.push(NoiseSamplePoint {
                scale_factor_lambda: lam,
                noisy_expectation_value: val,
            });
        }

        let unmitigated = points[0].noisy_expectation_value;
        let mitigated = match method {
            ExtrapolationMethod::Linear => {
                let p1 = &points[0];
                let p2 = &points[1];
                let slope = (p2.noisy_expectation_value - p1.noisy_expectation_value)
                    / (p2.scale_factor_lambda - p1.scale_factor_lambda);
                p1.noisy_expectation_value - slope * p1.scale_factor_lambda
            }
            ExtrapolationMethod::RichardsonPolynomial => Self::richardson_extrapolate(&points),
            ExtrapolationMethod::ExponentialFit => Self::exponential_extrapolate(&points),
        };

        let err_unmitigated = (unmitigated - self.ideal_target).abs();
        let err_mitigated = (mitigated - self.ideal_target).abs();
        let reduction_ratio = if err_mitigated > 1e-9 {
            err_unmitigated / err_mitigated
        } else {
            1e6
        };

        ZneMitigationReport {
            unmitigated_value: unmitigated,
            ideal_zero_noise_target: self.ideal_target,
            mitigated_value: mitigated,
            unmitigated_error: err_unmitigated,
            mitigated_error: err_mitigated,
            error_reduction_factor: reduction_ratio,
            extrapolation_method: method,
            noise_scale_points: points,
        }
    }

    /// Virtual Distillation (VD) of a 2-copy noisy state:
    /// $$\langle O \rangle_{\text{VD}} = \frac{\text{Tr}(O \rho^2)}{\text{Tr}(\rho^2)}$$
    /// Suppresses incoherent noise by squaring the state spectrum, amplifying dominant pure components.
    pub fn virtual_distillation_2_copy(purity: f64, noisy_expectation: f64, ideal_target: f64) -> f64 {
        // Modeled mixed state rho = p |psi><psi| + (1-p) I/2 where purity Tr(rho^2) = p^2 + (1-p)^2/2
        // Tr(O rho^2) / Tr(rho^2) purifies expectation toward ideal by ~1 / (1 + (1-p)/p)
        let p = (2.0 * purity - 1.0).max(0.0).sqrt().clamp(0.0, 1.0);
        let purified_weight = p.powi(2) / (p.powi(2) + 0.5 * (1.0 - p).powi(2));
        purified_weight * ideal_target + (1.0 - purified_weight) * noisy_expectation
    }
}
