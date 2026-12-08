//! Dispersive, lossy optical strip and rib waveguide compact model.

use crate::traits::CompactModel;
use diff_photonic_core::{Complex, MatrixC64, Result, SMatrix};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Parameterized optical strip waveguide.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct WaveguideModel {
    pub id: String,
    pub length_m: f64,
    pub loss_db_per_cm: f64,
    pub n_eff_0: f64,
    pub n_g: f64,
    pub lambda_0_m: f64,
    pub dn_dt: f64,
    pub delta_t_k: f64,
}

impl WaveguideModel {
    pub fn new(id: impl Into<String>, length_m: f64) -> Self {
        Self {
            id: id.into(),
            length_m,
            loss_db_per_cm: 1.5,
            n_eff_0: 2.445,
            n_g: 4.18,
            lambda_0_m: 1.55e-6,
            dn_dt: 1.86e-4, // Silicon thermo-optic coefficient (K^-1)
            delta_t_k: 0.0,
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

    pub fn with_temperature(mut self, delta_t_k: f64) -> Self {
        self.delta_t_k = delta_t_k;
        self
    }

    /// Evaluates effective index at given wavelength and temperature offset.
    pub fn effective_index(&self, wavelength_m: f64) -> f64 {
        let disp_term = ((wavelength_m - self.lambda_0_m) / self.lambda_0_m) * (self.n_g - self.n_eff_0);
        let thermal_term = self.dn_dt * self.delta_t_k;
        self.n_eff_0 - disp_term + thermal_term
    }
}

impl CompactModel for WaveguideModel {
    fn model_name(&self) -> &str {
        "Waveguide"
    }

    fn port_names(&self) -> Vec<String> {
        vec!["in".into(), "out".into()]
    }

    fn evaluate_s(&self, wavelength_m: f64) -> Result<SMatrix> {
        let neff = self.effective_index(wavelength_m);
        let beta = 2.0 * std::f64::consts::PI * neff / wavelength_m;
        let alpha_lin = self.loss_db_per_cm * 100.0 / (10.0 * std::f64::consts::LOG10_E);
        let t = (-alpha_lin * self.length_m / 2.0).exp() * Complex::exp_i(-beta * self.length_m);

        let mut mat = MatrixC64::zeros(2, 2);
        mat.set(0, 1, t);
        mat.set(1, 0, t);

        SMatrix::new(self.port_names(), wavelength_m, mat)
    }

    fn evaluate_jacobian(&self, wavelength_m: f64) -> Result<HashMap<String, MatrixC64>> {
        let mut jac = HashMap::new();
        let neff = self.effective_index(wavelength_m);
        let beta = 2.0 * std::f64::consts::PI * neff / wavelength_m;
        let alpha_lin = self.loss_db_per_cm * 100.0 / (10.0 * std::f64::consts::LOG10_E);
        let t = (-alpha_lin * self.length_m / 2.0).exp() * Complex::exp_i(-beta * self.length_m);

        // dt/dL = (-alpha/2 - i*beta) * t
        let dt_dl = Complex::new(-alpha_lin / 2.0, -beta) * t;
        let mut ds_dl = MatrixC64::zeros(2, 2);
        ds_dl.set(0, 1, dt_dl);
        ds_dl.set(1, 0, dt_dl);
        jac.insert("length".into(), ds_dl);

        // dt/dn0 = -i * (2*pi*L / lambda_0) * t
        let dt_dn0 = Complex::new(0.0, -2.0 * std::f64::consts::PI * self.length_m / self.lambda_0_m) * t;
        let mut ds_dn0 = MatrixC64::zeros(2, 2);
        ds_dn0.set(0, 1, dt_dn0);
        ds_dn0.set(1, 0, dt_dn0);
        jac.insert("n_eff_0".into(), ds_dn0);

        // dt/dDeltaT = -i * (2*pi*L / lambda) * dn/dT * t
        let dt_dt = Complex::new(0.0, -2.0 * std::f64::consts::PI * self.length_m / wavelength_m * self.dn_dt) * t;
        let mut ds_dt = MatrixC64::zeros(2, 2);
        ds_dt.set(0, 1, dt_dt);
        ds_dt.set(1, 0, dt_dt);
        jac.insert("delta_t".into(), ds_dt);

        Ok(jac)
    }
}
