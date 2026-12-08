//! Soref-Bennett Free-Carrier Plasma Dispersion & Electro-Absorption Model.
//!
//! Provides empirical change in silicon refractive index $\Delta n$ and optical absorption $\Delta \alpha$
//! as a function of injected/depleted electron density $\Delta N_e$ and hole density $\Delta N_h$
//! with strict numerical domain clamping and analytical gradient evaluation.

use serde::{Deserialize, Serialize};

/// Operating wavelength band for Soref-Bennett coefficients.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum WavelengthBand {
    Band1550nm,
    Band1310nm,
}

/// Soref-Bennett empirical parameters for crystalline silicon.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct SorefBennettParams {
    pub c_e_n: f64,      // Electron index coefficient
    pub c_h_n: f64,      // Hole index coefficient
    pub h_power: f64,    // Hole exponent (typically 0.8)
    pub c_e_alpha: f64,  // Electron absorption coefficient (cm^-1 per cm^-3)
    pub c_h_alpha: f64,  // Hole absorption coefficient (cm^-1 per cm^-3)
    pub max_density: f64,// Maximum physical carrier density clamping (cm^-3)
}

impl SorefBennettParams {
    /// Canonical parameters at $\lambda = 1550\,\text{nm}$:
    /// $\Delta n = -8.8 \times 10^{-22} \Delta N_e - 8.5 \times 10^{-18} (\Delta N_h)^{0.8}$
    /// $\Delta \alpha = 8.5 \times 10^{-18} \Delta N_e + 6.0 \times 10^{-18} \Delta N_h$ [cm^-1]
    pub fn silicon_1550nm() -> Self {
        Self {
            c_e_n: 8.8e-22,
            c_h_n: 8.5e-18,
            h_power: 0.8,
            c_e_alpha: 8.5e-18,
            c_h_alpha: 6.0e-18,
            max_density: 1.0e20,
        }
    }

    /// Canonical parameters at $\lambda = 1310\,\text{nm}$:
    /// $\Delta n = -6.2 \times 10^{-22} \Delta N_e - 6.0 \times 10^{-18} (\Delta N_h)^{0.8}$
    /// $\Delta \alpha = 6.0 \times 10^{-18} \Delta N_e + 4.0 \times 10^{-18} \Delta N_h$ [cm^-1]
    pub fn silicon_1310nm() -> Self {
        Self {
            c_e_n: 6.2e-22,
            c_h_n: 6.0e-18,
            h_power: 0.8,
            c_e_alpha: 6.0e-18,
            c_h_alpha: 4.0e-18,
            max_density: 1.0e20,
        }
    }

    /// Select parameters based on wavelength.
    pub fn for_wavelength(wavelength_m: f64) -> Self {
        if wavelength_m < 1.43e-6 {
            Self::silicon_1310nm()
        } else {
            Self::silicon_1550nm()
        }
    }
}

/// Evaluated optical perturbation results.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct PlasmaPerturbation {
    pub delta_n: f64,            // Change in real refractive index (dimensionless, negative)
    pub delta_alpha_per_cm: f64, // Change in power absorption coefficient (cm^-1)
    pub delta_alpha_per_m: f64,  // Change in power absorption coefficient (m^-1)
}

/// Analytical sensitivities (Jacobian) of perturbation w.r.t carrier concentrations.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct PlasmaSensitivities {
    pub d_dn_d_ne: f64,
    pub d_dn_d_nh: f64,
    pub d_dalpha_d_ne: f64, // per cm
    pub d_dalpha_d_nh: f64, // per cm
}

/// Soref-Bennett Evaluator with strict domain clamping.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SorefBennettModel {
    pub params: SorefBennettParams,
}

impl SorefBennettModel {
    pub fn new(params: SorefBennettParams) -> Self {
        Self { params }
    }

    pub fn silicon_1550nm() -> Self {
        Self::new(SorefBennettParams::silicon_1550nm())
    }

    pub fn silicon_1310nm() -> Self {
        Self::new(SorefBennettParams::silicon_1310nm())
    }

    /// Clamp carrier densities to physical interval $[0, \text{max\_density}]$.
    #[inline]
    pub fn clamp_density(&self, density: f64) -> f64 {
        density.clamp(0.0, self.params.max_density)
    }

    /// Evaluate optical perturbation given electron and hole carrier density changes ($\text{cm}^{-3}$).
    pub fn evaluate(&self, delta_ne_cm3: f64, delta_nh_cm3: f64) -> PlasmaPerturbation {
        let ne = self.clamp_density(delta_ne_cm3);
        let nh = self.clamp_density(delta_nh_cm3);

        let delta_n = -self.params.c_e_n * ne - self.params.c_h_n * nh.powf(self.params.h_power);
        let delta_alpha_cm = self.params.c_e_alpha * ne + self.params.c_h_alpha * nh;
        let delta_alpha_m = delta_alpha_cm * 100.0; // 1 cm^-1 = 100 m^-1

        PlasmaPerturbation {
            delta_n,
            delta_alpha_per_cm: delta_alpha_cm,
            delta_alpha_per_m: delta_alpha_m,
        }
    }

    /// Evaluate analytical sensitivities (derivatives) w.r.t $(\Delta N_e, \Delta N_h)$.
    pub fn evaluate_sensitivities(&self, delta_ne_cm3: f64, delta_nh_cm3: f64) -> PlasmaSensitivities {
        let _ne = self.clamp_density(delta_ne_cm3);
        let nh = self.clamp_density(delta_nh_cm3);

        let d_dn_d_ne = if delta_ne_cm3 >= 0.0 && delta_ne_cm3 <= self.params.max_density {
            -self.params.c_e_n
        } else {
            0.0
        };

        let d_dn_d_nh = if delta_nh_cm3 >= 0.0 && delta_nh_cm3 <= self.params.max_density {
            // d(nh^p)/dnh = p * nh^(p-1)
            let reg_nh = (nh + 1.0e-30).max(1.0e-30);
            -self.params.c_h_n * self.params.h_power * reg_nh.powf(self.params.h_power - 1.0)
        } else {
            0.0
        };

        let d_dalpha_d_ne = if delta_ne_cm3 >= 0.0 && delta_ne_cm3 <= self.params.max_density {
            self.params.c_e_alpha
        } else {
            0.0
        };

        let d_dalpha_d_nh = if delta_nh_cm3 >= 0.0 && delta_nh_cm3 <= self.params.max_density {
            self.params.c_h_alpha
        } else {
            0.0
        };

        PlasmaSensitivities {
            d_dn_d_ne,
            d_dn_d_nh,
            d_dalpha_d_ne,
            d_dalpha_d_nh,
        }
    }
}

/// PN Junction Reverse-Bias Depletion Modulator Model.
///
/// Under reverse bias $V_{\text{rev}} \ge 0$ ($V \le 0$):
/// Depletion width expands as $w(V) = w_0 \sqrt{1 - V/V_{\text{bi}}}$,
/// sweeping carriers out of the optical mode overlap area.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PnJunctionDepletionModel {
    pub v_bi: f64,               // Built-in potential (typically 0.8 V - 0.9 V)
    pub background_doping_cm3: f64, // Effective doping concentration (e.g. 3e17 cm^-3)
    pub optical_overlap_factor: f64, // Modal overlap factor with depletion region (e.g. 0.65)
    pub active_length_m: f64,    // Active phase shifter length (e.g. 1 mm - 3 mm)
    pub plasma_model: SorefBennettModel,
}

impl PnJunctionDepletionModel {
    pub fn new(
        v_bi: f64,
        background_doping_cm3: f64,
        optical_overlap_factor: f64,
        active_length_m: f64,
    ) -> Self {
        Self {
            v_bi,
            background_doping_cm3,
            optical_overlap_factor,
            active_length_m,
            plasma_model: SorefBennettModel::silicon_1550nm(),
        }
    }

    /// Calculate effective carrier modulation for an applied voltage $V$ (Volts, reverse bias is negative).
    pub fn carrier_change(&self, voltage_volts: f64) -> (f64, f64) {
        // Reverse bias is negative; clamp forward bias to avoid breakdown/forward conduction in depletion mode
        let v_clamped = voltage_volts.min(self.v_bi * 0.9);
        let ratio = (1.0 - v_clamped / self.v_bi).max(0.0).sqrt();
        // Change in effective depleted carrier density relative to zero-bias:
        // More reverse bias -> wider depletion -> carriers removed -> Delta N_eff changes
        let delta_n = self.background_doping_cm3 * self.optical_overlap_factor * (1.0 - ratio);
        (delta_n.abs(), delta_n.abs())
    }

    /// Optical phase shift (radians) and excess loss (dB) as a function of voltage and optical wavelength.
    pub fn optical_response(&self, voltage_volts: f64, wavelength_m: f64) -> (f64, f64) {
        let (ne, nh) = self.carrier_change(voltage_volts);
        let pert = self.plasma_model.evaluate(ne, nh);

        let k0 = 2.0 * std::f64::consts::PI / wavelength_m;
        let phase_shift_rad = pert.delta_n * k0 * self.active_length_m;
        // alpha is power loss in m^-1: P_out = P_in * exp(-alpha * L)
        // Loss in dB = 10 * log10(exp(alpha * L)) = 4.3429448 * alpha * L
        let loss_db = 4.342944819 * pert.delta_alpha_per_m * self.active_length_m;

        (phase_shift_rad, loss_db)
    }
}
