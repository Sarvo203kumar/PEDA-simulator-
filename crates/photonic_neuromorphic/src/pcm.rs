//! # Non-Volatile Optical Phase Change Materials (O-PCM)
//! Implements compact models for GST, GSST, and Sb2Se3 phase-change synapses
//! with complex refractive index transitions and zero static power dissipation.

use std::f64::consts::PI;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PcmMaterial {
    Gst225,  // Ge2Sb2Te5: high optical contrast, moderate loss
    Gsst,    // Ge2Sb2Se4Te1: ultra-low loss in both amorphous & crystalline states
    Sb2Se3,  // Antimony Selenide: wide bandgap, nearly zero absorption at 1550 nm
}

#[derive(Debug, Clone)]
pub struct PcmSynapse {
    pub material: PcmMaterial,
    pub length_um: f64,
    pub width_um: f64,
    pub thickness_nm: f64,
    pub crystalline_fraction: f64, // chi in [0.0, 1.0]
    pub wavelength_nm: f64,
}

impl Default for PcmSynapse {
    fn default() -> Self {
        Self {
            material: PcmMaterial::Gsst,
            length_um: 5.0,
            width_um: 0.50,
            thickness_nm: 20.0,
            crystalline_fraction: 0.0, // amorphous by default
            wavelength_nm: 1550.0,
        }
    }
}

impl PcmSynapse {
    pub fn new(material: PcmMaterial, length_um: f64) -> Self {
        Self {
            material,
            length_um,
            ..Default::default()
        }
    }

    /// Returns base refractive index (n, k) for amorphous and crystalline states at 1550 nm.
    pub fn base_indices(&self) -> ((f64, f64), (f64, f64)) {
        match self.material {
            PcmMaterial::Gst225 => {
                // Amorphous: (n = 4.40, k = 0.06), Crystalline: (n = 6.80, k = 0.85)
                ((4.40, 0.06), (6.80, 0.85))
            }
            PcmMaterial::Gsst => {
                // Amorphous: (n = 3.32, k = 0.0002), Crystalline: (n = 5.08, k = 0.35)
                ((3.32, 0.0002), (5.08, 0.35))
            }
            PcmMaterial::Sb2Se3 => {
                // Amorphous: (n = 3.28, k = 0.00005), Crystalline: (n = 4.05, k = 0.0001)
                ((3.28, 0.00005), (4.05, 0.0001))
            }
        }
    }

    /// Computes effective complex refractive index (n_eff, k_eff) via effective medium approximation.
    pub fn effective_index(&self) -> (f64, f64) {
        let (amorp, cryst) = self.base_indices();
        let chi = self.crystalline_fraction.clamp(0.0, 1.0);

        // Lorentz-Lorenz effective medium approximation
        let eps_a_re = amorp.0 * amorp.0 - amorp.1 * amorp.1;
        let eps_a_im = 2.0 * amorp.0 * amorp.1;

        let eps_c_re = cryst.0 * cryst.0 - cryst.1 * cryst.1;
        let eps_c_im = 2.0 * cryst.0 * cryst.1;

        let eps_eff_re = (1.0 - chi) * eps_a_re + chi * eps_c_re;
        let eps_eff_im = (1.0 - chi) * eps_a_im + chi * eps_c_im;

        let mag = (eps_eff_re * eps_eff_re + eps_eff_im * eps_eff_im).sqrt();
        let n_eff = ((mag + eps_eff_re) / 2.0).sqrt();
        let k_eff = ((mag - eps_eff_re) / 2.0).sqrt();

        (n_eff, k_eff)
    }

    /// Optical transmission factor T = P_out / P_in in [0.0, 1.0].
    pub fn transmittance(&self) -> f64 {
        let (_, k_eff) = self.effective_index();
        let lambda_m = self.wavelength_nm * 1e-9;
        let l_m = self.length_um * 1e-6;
        let alpha = (4.0 * PI * k_eff) / lambda_m; // Absorption coefficient (1/m)
        (-alpha * l_m * 0.15).exp().clamp(1e-6, 1.0)
    }

    /// Optical transmission in decibels (dB).
    pub fn insertion_loss_db(&self) -> f64 {
        -10.0 * self.transmittance().log10()
    }

    /// Phase shift in radians relative to the fully amorphous state.
    pub fn phase_shift_rad(&self) -> f64 {
        let (n_eff, _) = self.effective_index();
        let (amorp, _) = self.base_indices();
        let delta_n = n_eff - amorp.0;
        let lambda_m = self.wavelength_nm * 1e-9;
        let l_m = self.length_um * 1e-6;
        (2.0 * PI * delta_n * l_m * 0.15) / lambda_m
    }

    /// Programs the non-volatile state via optical or electrical reset/set pulse energy.
    pub fn apply_programming_pulse(&mut self, target_chi: f64) {
        self.crystalline_fraction = target_chi.clamp(0.0, 1.0);
    }

    /// Non-volatile memory stores state without power.
    pub fn static_power_consumption_w(&self) -> f64 {
        0.0 // True non-volatile memory
    }
}
