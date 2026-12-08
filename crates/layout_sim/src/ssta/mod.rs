//! Statistical Static Timing Analysis (SSTA / POCV) & Spatial Correlation Engine
//!
//! Models sub-2nm manufacturing variations across advanced node layouts:
//! 1. Parametric-On-Chip-Variation (POCV) modeling gate delay distributions.
//! 2. Distance-dependent Gaussian spatial correlation kernel $\rho(r) = \exp(-r / L_{\text{corr}})$.
//! 3. Cross-gate covariance aggregation for critical path delay standard deviation ($\sigma_{\text{path}}$).
//! 4. 3-Sigma statistical signoff timing and timing yield estimation ($\Phi(Z)$).

/// Individual standard cell timing gate instance along a critical path
#[derive(Debug, Clone)]
pub struct TimingGate {
    pub name: String,
    pub x_nm: i32,
    pub y_nm: i32,
    pub nominal_delay_ps: f64,
    /// Delay variation standard deviation percentage (e.g. 5.5%)
    pub variation_sigma_pct: f64,
}

impl TimingGate {
    pub fn new(name: impl Into<String>, x_nm: i32, y_nm: i32, nominal_delay_ps: f64, variation_sigma_pct: f64) -> Self {
        Self {
            name: name.into(),
            x_nm,
            y_nm,
            nominal_delay_ps,
            variation_sigma_pct,
        }
    }
}

/// SSTA Analysis Configuration
#[derive(Debug, Clone)]
pub struct SstaConfig {
    /// Spatial correlation length in micrometers (nominal 25.0 um)
    pub correlation_length_um: f64,
    /// Target clock period in picoseconds (e.g. 200.0 ps for 5.0 GHz)
    pub target_clock_period_ps: f64,
}

impl Default for SstaConfig {
    fn default() -> Self {
        Self {
            correlation_length_um: 25.0,
            target_clock_period_ps: 200.0,
        }
    }
}

/// SSTA Path Signoff Report
#[derive(Debug, Clone)]
pub struct SstaReport {
    /// Number of gates along the analyzed critical path
    pub gate_count: usize,
    /// Nominal (mean) path delay in picoseconds
    pub nominal_delay_ps: f64,
    /// Statistical standard deviation of the path delay in picoseconds
    pub path_sigma_ps: f64,
    /// Ratio of sigma to nominal delay (percentage)
    pub variation_pct: f64,
    /// 3-Sigma worst-case signoff path delay in picoseconds
    pub signoff_delay_3sigma_ps: f64,
    /// Target clock period in picoseconds
    pub target_clock_period_ps: f64,
    /// 3-Sigma statistical timing slack in picoseconds
    pub slack_3sigma_ps: f64,
    /// Timing yield percentage (probability path meets clock period)
    pub timing_yield_pct: f64,
    /// Signoff status: true if 3-sigma slack >= 0.0 ps
    pub is_timing_closed: bool,
}

/// Statistical Static Timing Analysis Engine
#[derive(Debug, Clone, Default)]
pub struct SstaEngine;

impl SstaEngine {
    pub fn new() -> Self {
        Self
    }

    /// Evaluates statistical timing distribution across a critical path under spatial correlation
    pub fn evaluate_path(&self, gates: &[TimingGate], config: &SstaConfig) -> SstaReport {
        if gates.is_empty() {
            return SstaReport {
                gate_count: 0,
                nominal_delay_ps: 0.0,
                path_sigma_ps: 0.0,
                variation_pct: 0.0,
                signoff_delay_3sigma_ps: 0.0,
                target_clock_period_ps: config.target_clock_period_ps,
                slack_3sigma_ps: config.target_clock_period_ps,
                timing_yield_pct: 100.0,
                is_timing_closed: true,
            };
        }

        // 1. Calculate Nominal Path Delay
        let nominal_delay: f64 = gates.iter().map(|g| g.nominal_delay_ps).sum();

        // 2. Compute Individual Gate Sigmas
        let sigmas: Vec<f64> = gates
            .iter()
            .map(|g| g.nominal_delay_ps * (g.variation_sigma_pct / 100.0))
            .collect();

        // 3. Compute Spatial Covariance Matrix and Total Path Variance
        // sigma_path^2 = sum_i sum_j (rho_ij * sigma_i * sigma_j)
        // rho_ij = exp(-d_ij / L_corr)
        let l_corr = config.correlation_length_um.max(1e-3);
        let mut total_variance = 0.0f64;

        for i in 0..gates.len() {
            for j in 0..gates.len() {
                let dx_um = (gates[i].x_nm - gates[j].x_nm) as f64 * 1e-3;
                let dy_um = (gates[i].y_nm - gates[j].y_nm) as f64 * 1e-3;
                let dist_um = (dx_um * dx_um + dy_um * dy_um).sqrt();

                let rho_ij = (-dist_um / l_corr).exp();
                total_variance += rho_ij * sigmas[i] * sigmas[j];
            }
        }

        let path_sigma = total_variance.sqrt();
        let variation_pct = (path_sigma / nominal_delay.max(1e-6)) * 100.0;
        let signoff_delay_3sigma = nominal_delay + 3.0 * path_sigma;
        let slack_3sigma = config.target_clock_period_ps - signoff_delay_3sigma;
        let is_timing_closed = slack_3sigma >= 0.0;

        // 4. Compute Statistical Timing Yield via standard normal CDF
        // Z = (T_clk - nominal) / sigma
        let z = (config.target_clock_period_ps - nominal_delay) / path_sigma.max(1e-6);
        let timing_yield_pct = normal_cdf(z) * 100.0;

        SstaReport {
            gate_count: gates.len(),
            nominal_delay_ps: nominal_delay,
            path_sigma_ps: path_sigma,
            variation_pct,
            signoff_delay_3sigma_ps: signoff_delay_3sigma,
            target_clock_period_ps: config.target_clock_period_ps,
            slack_3sigma_ps: slack_3sigma,
            timing_yield_pct,
            is_timing_closed,
        }
    }
}

/// Standard normal cumulative distribution function Phi(z) = 0.5 * (1 + erf(z / sqrt(2)))
fn normal_cdf(z: f64) -> f64 {
    0.5 * (1.0 + approx_erf(z / std::f64::consts::SQRT_2))
}

/// Abramowitz & Stegun erf(x) approximation (accurate to 1.5e-7)
fn approx_erf(x: f64) -> f64 {
    let sign = if x < 0.0 { -1.0 } else { 1.0 };
    let x_abs = x.abs();

    let a1 = 0.254829592;
    let a2 = -0.284496736;
    let a3 = 1.421413741;
    let a4 = -1.453152027;
    let a5 = 1.061405429;
    let p = 0.3275911;

    let t = 1.0 / (1.0 + p * x_abs);
    let poly = (((((a5 * t + a4) * t) + a3) * t + a2) * t + a1) * t;
    let y = 1.0 - poly * (-x_abs * x_abs).exp();
    sign * y
}
