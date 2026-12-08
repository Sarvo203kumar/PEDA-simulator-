//! Thermo-Optic & Free-Carrier Plasma Dispersion Phase Shifter Compact Models.

use crate::traits::CompactModel;
use diff_photonic_core::{Complex, MatrixC64, Result, SMatrix};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Thermo-optic phase shifter with electrical heater power parameterization.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ThermoOpticPhaseShifter {
    pub id: String,
    pub p_pi_watts: f64, // Electrical heater power required for pi phase shift (e.g. 15-25 mW)
    pub heater_power_watts: f64,
    pub insertion_loss_db: f64,
}

impl ThermoOpticPhaseShifter {
    pub fn new(id: impl Into<String>, p_pi_watts: f64) -> Self {
        Self {
            id: id.into(),
            p_pi_watts,
            heater_power_watts: 0.0,
            insertion_loss_db: 0.2,
        }
    }

    pub fn with_power(mut self, power_watts: f64) -> Self {
        self.heater_power_watts = power_watts;
        self
    }

    /// Induced optical phase shift: Delta phi = pi * (P / P_pi)
    pub fn phase_shift_rad(&self) -> f64 {
        std::f64::consts::PI * (self.heater_power_watts / self.p_pi_watts)
    }
}

impl CompactModel for ThermoOpticPhaseShifter {
    fn model_name(&self) -> &str {
        "ThermoOpticPhaseShifter"
    }

    fn port_names(&self) -> Vec<String> {
        vec!["in".into(), "out".into()]
    }

    fn evaluate_s(&self, wavelength_m: f64) -> Result<SMatrix> {
        let dphi = self.phase_shift_rad();
        let loss_amp = 10.0_f64.powf(-self.insertion_loss_db / 20.0);
        let t = loss_amp * Complex::exp_i(-dphi);

        let mut mat = MatrixC64::zeros(2, 2);
        mat.set(0, 1, t);
        mat.set(1, 0, t);

        SMatrix::new(self.port_names(), wavelength_m, mat)
    }

    fn evaluate_jacobian(&self, _wavelength_m: f64) -> Result<HashMap<String, MatrixC64>> {
        let mut jac = HashMap::new();
        let dphi = self.phase_shift_rad();
        let loss_amp = 10.0_f64.powf(-self.insertion_loss_db / 20.0);
        let t = loss_amp * Complex::exp_i(-dphi);

        // dt/dP = -i * (pi / P_pi) * t
        let d_dphi_dp = std::f64::consts::PI / self.p_pi_watts;
        let dt_dp = Complex::new(0.0, -d_dphi_dp) * t;

        let mut ds_dp = MatrixC64::zeros(2, 2);
        ds_dp.set(0, 1, dt_dp);
        ds_dp.set(1, 0, dt_dp);
        jac.insert("heater_power".into(), ds_dp);

        Ok(jac)
    }
}

/// Free-carrier plasma dispersion phase shifter (Soref-Bennett empirical model).
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CarrierDispersionPhaseShifter {
    pub id: String,
    pub length_m: f64,
    pub delta_n_e_cm3: f64, // Electron concentration change (cm^-3)
    pub delta_n_h_cm3: f64, // Hole concentration change (cm^-3)
}

impl CarrierDispersionPhaseShifter {
    pub fn new(id: impl Into<String>, length_m: f64) -> Self {
        Self {
            id: id.into(),
            length_m,
            delta_n_e_cm3: 0.0,
            delta_n_h_cm3: 0.0,
        }
    }

    pub fn with_carriers(mut self, delta_n_e: f64, delta_n_h: f64) -> Self {
        // Enforce non-negative domain clamping
        self.delta_n_e_cm3 = delta_n_e.max(0.0);
        self.delta_n_h_cm3 = delta_n_h.max(0.0);
        self
    }

    /// Refractive index change Delta n at 1550 nm (Soref & Bennett)
    pub fn delta_index(&self) -> f64 {
        let ne = self.delta_n_e_cm3.max(0.0);
        let nh = self.delta_n_h_cm3.max(0.0);
        -8.8e-22 * ne - 8.5e-18 * nh.powf(0.8)
    }

    /// Absorption coefficient change Delta alpha (cm^-1) at 1550 nm
    pub fn delta_alpha_cm(&self) -> f64 {
        let ne = self.delta_n_e_cm3.max(0.0);
        let nh = self.delta_n_h_cm3.max(0.0);
        8.5e-18 * ne + 6.0e-18 * nh
    }
}

impl CompactModel for CarrierDispersionPhaseShifter {
    fn model_name(&self) -> &str {
        "CarrierDispersionPhaseShifter"
    }

    fn port_names(&self) -> Vec<String> {
        vec!["in".into(), "out".into()]
    }

    fn evaluate_s(&self, wavelength_m: f64) -> Result<SMatrix> {
        let dn = self.delta_index();
        let dalpha_m = self.delta_alpha_cm() * 100.0; // cm^-1 to m^-1
        let dbeta = 2.0 * std::f64::consts::PI * dn / wavelength_m;

        let t = (-dalpha_m * self.length_m / 2.0).exp() * Complex::exp_i(-dbeta * self.length_m);

        let mut mat = MatrixC64::zeros(2, 2);
        mat.set(0, 1, t);
        mat.set(1, 0, t);

        SMatrix::new(self.port_names(), wavelength_m, mat)
    }

    fn evaluate_jacobian(&self, wavelength_m: f64) -> Result<HashMap<String, MatrixC64>> {
        let mut jac = HashMap::new();
        let dn = self.delta_index();
        let dalpha_m = self.delta_alpha_cm() * 100.0;
        let dbeta = 2.0 * std::f64::consts::PI * dn / wavelength_m;

        let t = (-dalpha_m * self.length_m / 2.0).exp() * Complex::exp_i(-dbeta * self.length_m);
        let dt_dl = Complex::new(-dalpha_m / 2.0, -dbeta) * t;

        let mut ds_dl = MatrixC64::zeros(2, 2);
        ds_dl.set(0, 1, dt_dl);
        ds_dl.set(1, 0, dt_dl);
        jac.insert("length".into(), ds_dl);

        Ok(jac)
    }
}
