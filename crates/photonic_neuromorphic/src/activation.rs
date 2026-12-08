//! # All-Optical & Electro-Optic Nonlinear Activation Functions
//! Implements saturable absorption, microring resonator bistability,
//! and optical approximations to ReLU, Sigmoid, and GeLU activations.

use std::f64::consts::PI;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActivationFunctionKind {
    OpticalRelu,
    OpticalSigmoid,
    OpticalGelu,
    SaturableAbsorber,
    MicroringBistable,
}

#[derive(Debug, Clone)]
pub struct OpticalActivation {
    pub kind: ActivationFunctionKind,
    pub saturation_power_mw: f64,
    pub linear_attenuation: f64, // fraction in (0.0, 1.0]
    pub response_latency_ps: f64,
    pub energy_per_activation_fj: f64,
}

impl Default for OpticalActivation {
    fn default() -> Self {
        Self {
            kind: ActivationFunctionKind::OpticalSigmoid,
            saturation_power_mw: 5.0,
            linear_attenuation: 0.90, // 0.45 dB insertion loss
            response_latency_ps: 0.25, // 250 fs response time
            energy_per_activation_fj: 12.5, // 12.5 fJ/MAC
        }
    }
}

impl OpticalActivation {
    pub fn new(kind: ActivationFunctionKind) -> Self {
        match kind {
            ActivationFunctionKind::OpticalRelu => Self {
                kind,
                saturation_power_mw: 8.0,
                linear_attenuation: 0.92,
                response_latency_ps: 0.15,
                energy_per_activation_fj: 8.0,
            },
            ActivationFunctionKind::OpticalSigmoid => Self {
                kind,
                saturation_power_mw: 4.0,
                linear_attenuation: 0.88,
                response_latency_ps: 0.30,
                energy_per_activation_fj: 15.0,
            },
            ActivationFunctionKind::OpticalGelu => Self {
                kind,
                saturation_power_mw: 5.0,
                linear_attenuation: 0.89,
                response_latency_ps: 0.28,
                energy_per_activation_fj: 14.0,
            },
            ActivationFunctionKind::SaturableAbsorber => Self {
                kind,
                saturation_power_mw: 2.5,
                linear_attenuation: 0.85,
                response_latency_ps: 0.10,
                energy_per_activation_fj: 6.0,
            },
            ActivationFunctionKind::MicroringBistable => Self {
                kind,
                saturation_power_mw: 3.5,
                linear_attenuation: 0.80,
                response_latency_ps: 1.20,
                energy_per_activation_fj: 25.0,
            },
        }
    }

    /// Evaluates the output optical power (mW) given input optical power (mW).
    pub fn forward(&self, p_in: f64) -> f64 {
        let p = p_in.max(0.0);
        let p_sat = self.saturation_power_mw;

        match self.kind {
            ActivationFunctionKind::OpticalRelu => {
                // Soft optical thresholding: P_out = P_in / (1 + exp(-2 * (P - P_thresh)))
                let thresh = 0.5 * p_sat;
                let sig = 1.0 / (1.0 + (-3.0 * (p - thresh)).exp());
                p * sig * self.linear_attenuation
            }
            ActivationFunctionKind::OpticalSigmoid => {
                // Mach-Zehnder push-pull sinusoidal transfer: P_out = P_max * sin^2(pi/2 * P_in / P_sat)
                let phase = (PI / 2.0) * (p / p_sat).clamp(0.0, 1.0);
                let t = phase.sin().powi(2);
                p_sat * t * self.linear_attenuation
            }
            ActivationFunctionKind::OpticalGelu => {
                // Optical GeLU: P * 0.5 * (1 + erf(P / sqrt(2)))
                let x = (p - 0.5 * p_sat) / 2.0;
                let erf_approx = (2.0 / PI.sqrt()) * (x - x.powi(3) / 3.0).clamp(-1.0, 1.0);
                (p * 0.5 * (1.0 + erf_approx)).max(0.0) * self.linear_attenuation
            }
            ActivationFunctionKind::SaturableAbsorber => {
                // Carrier bleaching transmission: T(P) = 1 - alpha_0 / (1 + P / P_sat)
                let alpha_0 = 0.70;
                let t = 1.0 - alpha_0 / (1.0 + p / p_sat);
                p * t * self.linear_attenuation
            }
            ActivationFunctionKind::MicroringBistable => {
                // Lorentzian resonance with Kerr nonlinear shift: P_out = P_in / [1 + (delta - n2 * P_in)^2]
                let delta = 2.0; // detuning in linewidths
                let kerr_shift = 1.2 * (p / p_sat);
                let detuning = delta - kerr_shift;
                let t = 1.0 / (1.0 + detuning * detuning);
                p * t * self.linear_attenuation
            }
        }
    }

    /// Evaluates the analytical derivative d(P_out) / d(P_in) for in-situ backpropagation.
    pub fn derivative(&self, p_in: f64) -> f64 {
        let eps = 1e-5;
        let y_plus = self.forward(p_in + eps);
        let y_minus = self.forward((p_in - eps).max(0.0));
        (y_plus - y_minus) / (2.0 * eps)
    }
}
