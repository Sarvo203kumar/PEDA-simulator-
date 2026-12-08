//! Unbalanced Mach-Zehnder Interferometer (MZI) Compact Model.

use crate::traits::CompactModel;
use diff_photonic_core::{Complex, MatrixC64, Result, SMatrix};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Unbalanced 4-port Mach-Zehnder Interferometer.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct MziModel {
    pub id: String,
    pub delta_l_m: f64,
    pub l_base_m: f64,
    pub loss_db_per_cm: f64,
    pub n_eff_0: f64,
    pub n_g: f64,
    pub lambda_0_m: f64,
}

impl MziModel {
    pub fn new(id: impl Into<String>, delta_l_m: f64) -> Self {
        Self {
            id: id.into(),
            delta_l_m,
            l_base_m: 100e-6,
            loss_db_per_cm: 1.5,
            n_eff_0: 2.445,
            n_g: 4.18,
            lambda_0_m: 1.55e-6,
        }
    }

    /// Analytical Free Spectral Range (meters): FSR = lambda_0^2 / (n_g * delta_L)
    pub fn analytical_fsr_m(&self) -> f64 {
        (self.lambda_0_m * self.lambda_0_m) / (self.n_g * self.delta_l_m)
    }

    fn effective_index(&self, wavelength_m: f64) -> f64 {
        let disp_term = ((wavelength_m - self.lambda_0_m) / self.lambda_0_m) * (self.n_g - self.n_eff_0);
        self.n_eff_0 - disp_term
    }
}

impl CompactModel for MziModel {
    fn model_name(&self) -> &str {
        "Mzi"
    }

    fn port_names(&self) -> Vec<String> {
        vec!["in0".into(), "in1".into(), "out0".into(), "out1".into()]
    }

    fn evaluate_s(&self, wavelength_m: f64) -> Result<SMatrix> {
        let neff = self.effective_index(wavelength_m);
        let beta = 2.0 * std::f64::consts::PI * neff / wavelength_m;

        // Path phases
        let phi1 = beta * self.l_base_m;
        let phi2 = beta * (self.l_base_m + self.delta_l_m);
        let delta_phi = phi2 - phi1;

        // Ideal 50:50 directional coupler splitting:
        // t_bar = -sin(delta_phi / 2) * exp(-i * (phi1 + phi2)/2)
        // t_cross = -i * cos(delta_phi / 2) * exp(-i * (phi1 + phi2)/2)
        let common_phase = Complex::exp_i(-0.5 * (phi1 + phi2));
        let half_dphi = 0.5 * delta_phi;

        let s_bar = -Complex::real(half_dphi.sin()) * common_phase;
        let s_cross = Complex::imag(-half_dphi.cos()) * common_phase;

        let mut mat = MatrixC64::zeros(4, 4);
        mat.set(0, 2, s_bar);
        mat.set(0, 3, s_cross);
        mat.set(1, 2, s_cross);
        mat.set(1, 3, s_bar);

        mat.set(2, 0, s_bar);
        mat.set(2, 1, s_cross);
        mat.set(3, 0, s_cross);
        mat.set(3, 1, s_bar);

        SMatrix::new(self.port_names(), wavelength_m, mat)
    }

    fn evaluate_jacobian(&self, wavelength_m: f64) -> Result<HashMap<String, MatrixC64>> {
        let mut jac = HashMap::new();
        let neff = self.effective_index(wavelength_m);
        let beta = 2.0 * std::f64::consts::PI * neff / wavelength_m;

        let phi1 = beta * self.l_base_m;
        let phi2 = beta * (self.l_base_m + self.delta_l_m);
        let delta_phi = phi2 - phi1;
        let half_dphi = 0.5 * delta_phi;
        let common_phase = Complex::exp_i(-0.5 * (phi1 + phi2));

        // Derivative w.r.t delta_L:
        // d(half_dphi)/d(delta_L) = beta / 2
        // d(common_phase)/d(delta_L) = -i * (beta / 2) * common_phase
        let d_dphi_ddl = 0.5 * beta;
        let d_cphase_ddl = Complex::new(0.0, -0.5 * beta) * common_phase;

        let ds_bar_ddl = -(Complex::real(half_dphi.cos() * d_dphi_ddl) * common_phase
            + Complex::real(half_dphi.sin()) * d_cphase_ddl);

        let ds_cross_ddl = -(Complex::imag(-half_dphi.sin() * d_dphi_ddl) * common_phase
            + Complex::imag(half_dphi.cos()) * d_cphase_ddl);

        let mut ds_ddl = MatrixC64::zeros(4, 4);
        ds_ddl.set(0, 2, ds_bar_ddl);
        ds_ddl.set(0, 3, ds_cross_ddl);
        ds_ddl.set(1, 2, ds_cross_ddl);
        ds_ddl.set(1, 3, ds_bar_ddl);
        ds_ddl.set(2, 0, ds_bar_ddl);
        ds_ddl.set(2, 1, ds_cross_ddl);
        ds_ddl.set(3, 0, ds_cross_ddl);
        ds_ddl.set(3, 1, ds_bar_ddl);
        jac.insert("delta_l".into(), ds_ddl);

        Ok(jac)
    }
}
