//! Ring Resonator Compact Models (All-Pass and Add-Drop topologies).

use crate::traits::CompactModel;
use diff_photonic_core::{Complex, MatrixC64, Result, SMatrix};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// 2-Port All-Pass Optical Ring Resonator notch filter.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AllPassRingModel {
    pub id: String,
    pub radius_m: f64,
    pub power_coupling: f64, // kappa^2
    pub loss_db_per_cm: f64,
    pub n_eff_0: f64,
    pub n_g: f64,
    pub lambda_0_m: f64,
}

impl AllPassRingModel {
    pub fn new(id: impl Into<String>, radius_m: f64, power_coupling: f64) -> Self {
        Self {
            id: id.into(),
            radius_m,
            power_coupling,
            loss_db_per_cm: 1.5,
            n_eff_0: 2.445,
            n_g: 4.18,
            lambda_0_m: 1.55e-6,
        }
    }

    pub fn with_loss(mut self, loss_db_per_cm: f64) -> Self {
        self.loss_db_per_cm = loss_db_per_cm;
        self
    }

    pub fn with_dispersion(mut self, n_eff_0: f64, n_g: f64, lambda_0_m: f64) -> Self {
        self.n_eff_0 = n_eff_0;
        self.n_g = n_g;
        self.lambda_0_m = lambda_0_m;
        self
    }

    /// Analytical Free Spectral Range (meters): FSR = lambda_0^2 / (n_g * 2*pi*R)
    pub fn analytical_fsr_m(&self) -> f64 {
        let l_roundtrip = 2.0 * std::f64::consts::PI * self.radius_m;
        (self.lambda_0_m * self.lambda_0_m) / (self.n_g * l_roundtrip)
    }

    /// Analytical Quality Factor (Q)
    pub fn analytical_q(&self) -> f64 {
        let l_roundtrip = 2.0 * std::f64::consts::PI * self.radius_m;
        let alpha_lin = self.loss_db_per_cm * 100.0 / (10.0 * std::f64::consts::LOG10_E);
        let a = (-alpha_lin * l_roundtrip / 2.0).exp();
        let tau = (1.0 - self.power_coupling).max(0.0).sqrt();

        let finesse = std::f64::consts::PI * (tau * a).sqrt() / (1.0 - tau * a);
        let fsr = self.analytical_fsr_m();
        (self.lambda_0_m / fsr) * finesse
    }

    fn effective_index(&self, wavelength_m: f64) -> f64 {
        let disp_term = ((wavelength_m - self.lambda_0_m) / self.lambda_0_m) * (self.n_g - self.n_eff_0);
        self.n_eff_0 - disp_term
    }
}

impl CompactModel for AllPassRingModel {
    fn model_name(&self) -> &str {
        "AllPassRing"
    }

    fn port_names(&self) -> Vec<String> {
        vec!["in".into(), "out".into()]
    }

    fn evaluate_s(&self, wavelength_m: f64) -> Result<SMatrix> {
        let l_roundtrip = 2.0 * std::f64::consts::PI * self.radius_m;
        let neff = self.effective_index(wavelength_m);
        let beta = 2.0 * std::f64::consts::PI * neff / wavelength_m;
        let phi = beta * l_roundtrip;

        let alpha_lin = self.loss_db_per_cm * 100.0 / (10.0 * std::f64::consts::LOG10_E);
        let a = (-alpha_lin * l_roundtrip / 2.0).exp();
        let tau = (1.0 - self.power_coupling).max(0.0).sqrt();

        // All-pass transfer function: t = (tau - a * exp(-i*phi)) / (1 - tau * a * exp(-i*phi))
        let prop = a * Complex::exp_i(-phi);
        let num = Complex::real(tau) - prop;
        let den = Complex::ONE - Complex::real(tau) * prop;
        let t = num / den;

        let mut mat = MatrixC64::zeros(2, 2);
        mat.set(0, 1, t);
        mat.set(1, 0, t);

        SMatrix::new(self.port_names(), wavelength_m, mat)
    }

    fn evaluate_jacobian(&self, wavelength_m: f64) -> Result<HashMap<String, MatrixC64>> {
        let mut jac = HashMap::new();
        let l_roundtrip = 2.0 * std::f64::consts::PI * self.radius_m;
        let neff = self.effective_index(wavelength_m);
        let beta = 2.0 * std::f64::consts::PI * neff / wavelength_m;
        let phi = beta * l_roundtrip;

        let alpha_lin = self.loss_db_per_cm * 100.0 / (10.0 * std::f64::consts::LOG10_E);
        let a = (-alpha_lin * l_roundtrip / 2.0).exp();
        let tau = (1.0 - self.power_coupling).max(0.0).sqrt();

        let prop = a * Complex::exp_i(-phi);
        let den = Complex::ONE - Complex::real(tau) * prop;

        // dt/dphi = -i * prop * (1 - tau^2) / den^2
        let dt_dphi = Complex::new(0.0, -1.0) * prop * (1.0 - tau * tau) / (den * den);

        // dphi/dradius = beta * 2*pi
        let dphi_dr = beta * 2.0 * std::f64::consts::PI;
        let dt_dr = dt_dphi * dphi_dr;

        let mut ds_dr = MatrixC64::zeros(2, 2);
        ds_dr.set(0, 1, dt_dr);
        ds_dr.set(1, 0, dt_dr);
        jac.insert("radius".into(), ds_dr);

        // dphi/dn0 = (2*pi*L / lambda_0)
        let dphi_dn0 = 2.0 * std::f64::consts::PI * l_roundtrip / self.lambda_0_m;
        let dt_dn0 = dt_dphi * dphi_dn0;

        let mut ds_dn0 = MatrixC64::zeros(2, 2);
        ds_dn0.set(0, 1, dt_dn0);
        ds_dn0.set(1, 0, dt_dn0);
        jac.insert("n_eff_0".into(), ds_dn0);

        Ok(jac)
    }
}
