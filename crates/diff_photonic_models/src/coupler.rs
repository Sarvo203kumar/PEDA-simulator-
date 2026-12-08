//! 4-Port Symmetric Directional Coupler Compact Model.

use crate::traits::CompactModel;
use diff_photonic_core::{Complex, MatrixC64, Result, SMatrix};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// 4-port directional coupler based on coupled-mode supermode theory.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DirectionalCouplerModel {
    pub id: String,
    pub length_m: f64,
    pub coupling_length_m: f64, // L_c: length for 100% cross-coupling
    pub loss_db: f64,
}

impl DirectionalCouplerModel {
    pub fn new(id: impl Into<String>, length_m: f64, coupling_length_m: f64) -> Self {
        Self {
            id: id.into(),
            length_m,
            coupling_length_m,
            loss_db: 0.0,
        }
    }

    /// Helper for standard 50:50 3-dB splitter/combiner (L = L_c / 2)
    pub fn splitter_50_50(id: impl Into<String>, coupling_length_m: f64) -> Self {
        Self::new(id, coupling_length_m / 2.0, coupling_length_m)
    }

    pub fn with_loss(mut self, loss_db: f64) -> Self {
        self.loss_db = loss_db;
        self
    }
}

impl CompactModel for DirectionalCouplerModel {
    fn model_name(&self) -> &str {
        "DirectionalCoupler"
    }

    fn port_names(&self) -> Vec<String> {
        vec!["in0".into(), "in1".into(), "out0".into(), "out1".into()]
    }

    fn evaluate_s(&self, wavelength_m: f64) -> Result<SMatrix> {
        let theta = std::f64::consts::PI * self.length_m / (2.0 * self.coupling_length_m);
        let tau = theta.cos();
        let kappa = -theta.sin(); // -90 degree cross coupling: -i*sin(theta)

        let loss_amp = 10.0_f64.powf(-self.loss_db / 20.0);
        let s_through = Complex::real(tau * loss_amp);
        let s_cross = Complex::imag(kappa * loss_amp);

        let mut mat = MatrixC64::zeros(4, 4);
        // in0 -> out0 (through), in0 -> out1 (cross)
        mat.set(0, 2, s_through);
        mat.set(0, 3, s_cross);
        // in1 -> out0 (cross), in1 -> out1 (through)
        mat.set(1, 2, s_cross);
        mat.set(1, 3, s_through);
        // Reciprocal symmetry:
        mat.set(2, 0, s_through);
        mat.set(2, 1, s_cross);
        mat.set(3, 0, s_cross);
        mat.set(3, 1, s_through);

        SMatrix::new(self.port_names(), wavelength_m, mat)
    }

    fn evaluate_jacobian(&self, _wavelength_m: f64) -> Result<HashMap<String, MatrixC64>> {
        let mut jac = HashMap::new();
        let theta = std::f64::consts::PI * self.length_m / (2.0 * self.coupling_length_m);
        let dtheta_dl = std::f64::consts::PI / (2.0 * self.coupling_length_m);
        let dtheta_dlc = -std::f64::consts::PI * self.length_m / (2.0 * self.coupling_length_m * self.coupling_length_m);

        let loss_amp = 10.0_f64.powf(-self.loss_db / 20.0);

        // d(through)/dL = -sin(theta) * dtheta/dL
        let d_through_dl = Complex::real(-theta.sin() * dtheta_dl * loss_amp);
        // d(cross)/dL = -i * cos(theta) * dtheta/dL
        let d_cross_dl = Complex::imag(-theta.cos() * dtheta_dl * loss_amp);

        let mut ds_dl = MatrixC64::zeros(4, 4);
        ds_dl.set(0, 2, d_through_dl);
        ds_dl.set(0, 3, d_cross_dl);
        ds_dl.set(1, 2, d_cross_dl);
        ds_dl.set(1, 3, d_through_dl);
        ds_dl.set(2, 0, d_through_dl);
        ds_dl.set(2, 1, d_cross_dl);
        ds_dl.set(3, 0, d_cross_dl);
        ds_dl.set(3, 1, d_through_dl);
        jac.insert("length".into(), ds_dl);

        // Derivatives w.r.t L_c
        let d_through_dlc = Complex::real(-theta.sin() * dtheta_dlc * loss_amp);
        let d_cross_dlc = Complex::imag(-theta.cos() * dtheta_dlc * loss_amp);

        let mut ds_dlc = MatrixC64::zeros(4, 4);
        ds_dlc.set(0, 2, d_through_dlc);
        ds_dlc.set(0, 3, d_cross_dlc);
        ds_dlc.set(1, 2, d_cross_dlc);
        ds_dlc.set(1, 3, d_through_dlc);
        ds_dlc.set(2, 0, d_through_dlc);
        ds_dlc.set(2, 1, d_cross_dlc);
        ds_dlc.set(3, 0, d_cross_dlc);
        ds_dlc.set(3, 1, d_through_dlc);
        jac.insert("coupling_length".into(), ds_dlc);

        Ok(jac)
    }
}
