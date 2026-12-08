//! Foundational types, optical ports, and physical units.

use serde::{Deserialize, Serialize};

/// Optical polarization state.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Polarization {
    TE,
    TM,
    TEM,
}

impl Polarization {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::TE => "TE",
            Self::TM => "TM",
            Self::TEM => "TEM",
        }
    }
}

/// 2D Cartesian spatial coordinate in micrometers.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Coordinate2D {
    pub x_um: f64,
    pub y_um: f64,
}

impl Coordinate2D {
    pub const fn new(x_um: f64, y_um: f64) -> Self {
        Self { x_um, y_um }
    }

    pub fn distance_to(&self, other: &Self) -> f64 {
        let dx = self.x_um - other.x_um;
        let dy = self.y_um - other.y_um;
        (dx * dx + dy * dy).sqrt()
    }
}

/// Optical port identifier with modal and polarization indexing.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ModalPortId {
    pub component_id: String,
    pub port_name: String,
    pub mode_idx: usize,
    pub polarization: Polarization,
}

impl ModalPortId {
    pub fn new(component_id: impl Into<String>, port_name: impl Into<String>, mode_idx: usize, polarization: Polarization) -> Self {
        Self {
            component_id: component_id.into(),
            port_name: port_name.into(),
            mode_idx,
            polarization,
        }
    }

    /// Default fundamental TE00 modal port constructor
    pub fn te00(component_id: impl Into<String>, port_name: impl Into<String>) -> Self {
        Self::new(component_id, port_name, 0, Polarization::TE)
    }

    /// Full canonical identifier string: "component.port[TE0]"
    pub fn canonical_name(&self) -> String {
        format!("{}.{}[{}{}]", self.component_id, self.port_name, self.polarization.as_str(), self.mode_idx)
    }
}

/// Spatial physical optical port for layout-to-circuit extraction.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OpticalPort {
    pub name: String,
    pub position: Coordinate2D,
    pub angle_deg: f64,
    pub width_um: f64,
    pub mode_idx: usize,
    pub polarization: Polarization,
}

impl OpticalPort {
    pub fn new(name: impl Into<String>, position: Coordinate2D, angle_deg: f64, width_um: f64) -> Self {
        Self {
            name: name.into(),
            position,
            angle_deg,
            width_um,
            mode_idx: 0,
            polarization: Polarization::TE,
        }
    }

    /// Checks whether two optical ports are co-located and anti-parallel within tolerances.
    pub fn can_connect_to(&self, other: &Self, dist_tol_um: f64, angle_tol_deg: f64) -> bool {
        let dist = self.position.distance_to(&other.position);
        if dist > dist_tol_um {
            return false;
        }

        // Ports must point in opposite directions (anti-parallel: 180 degrees difference)
        let diff = (self.angle_deg - other.angle_deg).abs() % 360.0;
        let angle_diff = if diff > 180.0 { 360.0 - diff } else { diff };
        (angle_diff - 180.0).abs() <= angle_tol_deg
    }
}

/// Physical and simulation constants.
pub mod constants {
    /// Speed of light in vacuum (m/s)
    pub const SPEED_OF_LIGHT: f64 = 299_792_458.0;

    /// Vacuum permittivity epsilon_0 (F/m)
    pub const EPSILON_0: f64 = 8.854_187_8128e-12;

    /// Vacuum permeability mu_0 (H/m)
    pub const MU_0: f64 = 1.256_637_062_12e-6;

    /// Standard telecommunication wavelength lambda_0 (meters)
    pub const C_BAND_CENTER_WAVELENGTH: f64 = 1.55e-6;

    /// Default silicon core refractive index at 1550 nm
    pub const SI_INDEX_1550: f64 = 3.476;

    /// Default silicon dioxide (SiO2) cladding refractive index at 1550 nm
    pub const SIO2_INDEX_1550: f64 = 1.444;
}

/// First-order dispersive waveguide effective index around `lambda_0_m`.
pub fn dispersive_effective_index(
    wavelength_m: f64,
    n_eff_0: f64,
    n_g: f64,
    lambda_0_m: f64,
) -> f64 {
    if lambda_0_m <= 0.0 {
        return n_eff_0;
    }
    n_eff_0 - ((wavelength_m - lambda_0_m) / lambda_0_m) * (n_g - n_eff_0)
}

/// Evaluates canonical 2-mode 50:50 MZI bar/cross power transmission `(T_bar, T_cross)`
/// consistent with both `ElectroPhotonicBridge::solve_2mode_mzi_schur` (`0.5*(1 - cos(dphi))`)
/// and `MziModel::effective_index` dispersion around `lambda_0_m`.
pub fn evaluate_2mode_mzi_transmission(
    wavelength_m: f64,
    delta_phi_heater_rad: f64,
    delta_l_m: f64,
    n_eff_0: f64,
    n_g: f64,
    lambda_0_m: f64,
) -> (f64, f64) {
    let wl = wavelength_m.max(1e-9);
    let wl0 = lambda_0_m.max(1e-9);
    let n_eff = dispersive_effective_index(wl, n_eff_0, n_g, wl0);
    let beta_wl = 2.0 * std::f64::consts::PI * n_eff / wl;
    let beta_wl0 = 2.0 * std::f64::consts::PI * n_eff_0 / wl0;
    let total_phase = delta_phi_heater_rad + delta_l_m * (beta_wl - beta_wl0);
    let t_bar = (0.5 * (1.0 - total_phase.cos())).clamp(0.0, 1.0);
    let t_cross = (1.0 - t_bar).clamp(0.0, 1.0);
    (t_bar, t_cross)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_mzi_transmission_parity_at_center_wavelength() {
        let (bar0, cross0) =
            evaluate_2mode_mzi_transmission(1.55e-6, 0.0, 50e-6, 2.445, 4.18, 1.55e-6);
        assert!(bar0.abs() < 1e-12, "at dphi=0 & lambda0, bar={bar0} must be 0");
        assert!((cross0 - 1.0).abs() < 1e-12);

        let (bar_pi, cross_pi) = evaluate_2mode_mzi_transmission(
            1.55e-6,
            std::f64::consts::PI,
            50e-6,
            2.445,
            4.18,
            1.55e-6,
        );
        assert!((bar_pi - 1.0).abs() < 1e-12);
        assert!(cross_pi.abs() < 1e-12);
    }
}
