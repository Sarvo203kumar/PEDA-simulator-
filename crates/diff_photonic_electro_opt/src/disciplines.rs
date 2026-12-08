//! Verilog-A Nature Disciplines & Multi-Physics Terminals.
//!
//! Standardized representation of potential and flow variables for:
//! - Optical: `opt_re`, `opt_im` (potential in $\sqrt{\text{W}}$), `power_flux` (flow in $\text{W}$).
//! - Electrical: `voltage` (potential in $\text{V}$), `current` (flow in $\text{A}$).
//! - Thermal: `temperature` (potential in $\text{K}$), `heat_flux` (flow in $\text{W}$).

use diff_photonic_core::Complex;
use serde::{Deserialize, Serialize};

/// Optical discipline potential variable: real and imaginary parts of envelope in $\sqrt{\text{W}}$.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct OptPotential {
    pub re: f64,
    pub im: f64,
}

impl OptPotential {
    pub fn new(re: f64, im: f64) -> Self {
        Self { re, im }
    }

    pub fn zero() -> Self {
        Self { re: 0.0, im: 0.0 }
    }

    pub fn from_complex(c: Complex) -> Self {
        Self {
            re: c.re,
            im: c.im,
        }
    }

    pub fn to_complex(&self) -> Complex {
        Complex::new(self.re, self.im)
    }

    /// Optical power in Watts: $P = |A|^2 = \text{re}^2 + \text{im}^2$.
    pub fn power_watts(&self) -> f64 {
        self.re * self.re + self.im * self.im
    }

    /// Optical phase in radians $\in (-\pi, \pi]$.
    pub fn phase_rad(&self) -> f64 {
        self.im.atan2(self.re)
    }

    /// Scale amplitude by real factor.
    pub fn scale(&self, factor: f64) -> Self {
        Self {
            re: self.re * factor,
            im: self.im * factor,
        }
    }

    /// Multiply by complex transfer factor $H$.
    pub fn apply_transfer(&self, h: Complex) -> Self {
        let out = self.to_complex() * h;
        Self::from_complex(out)
    }
}

/// Optical discipline flow variable: optical power flux in Watts.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct OptFlow {
    pub power_flux: f64,
}

impl OptFlow {
    pub fn new(power_flux: f64) -> Self {
        Self { power_flux }
    }
}

/// Electrical discipline potential variable: Voltage in Volts.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct ElectricalPotential {
    pub v: f64,
}

impl ElectricalPotential {
    pub fn new(v: f64) -> Self {
        Self { v }
    }
}

/// Electrical discipline flow variable: Current in Amperes.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct ElectricalFlow {
    pub i: f64,
}

impl ElectricalFlow {
    pub fn new(i: f64) -> Self {
        Self { i }
    }
}

/// Thermal discipline potential variable: Absolute temperature in Kelvin.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct ThermalPotential {
    pub temp_k: f64,
}

impl ThermalPotential {
    pub fn new(temp_k: f64) -> Self {
        Self { temp_k }
    }

    /// Standard room temperature: 300.0 Kelvin (26.85 °C).
    pub fn room_temperature() -> Self {
        Self { temp_k: 300.0 }
    }

    pub fn delta_t(&self, reference_temp_k: f64) -> f64 {
        self.temp_k - reference_temp_k
    }
}

/// Thermal discipline flow variable: Heat flux in Watts.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct ThermalFlow {
    pub heat_flux_w: f64,
}

impl ThermalFlow {
    pub fn new(heat_flux_w: f64) -> Self {
        Self { heat_flux_w }
    }
}

/// Multi-physics terminal carrying potential and flow variables.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MultiPhysicsTerminal<P, F> {
    pub name: String,
    pub potential: P,
    pub flow: F,
}

impl<P, F> MultiPhysicsTerminal<P, F> {
    pub fn new(name: impl Into<String>, potential: P, flow: F) -> Self {
        Self {
            name: name.into(),
            potential,
            flow,
        }
    }
}

pub type OpticalTerminal = MultiPhysicsTerminal<OptPotential, OptFlow>;
pub type ElectricalTerminal = MultiPhysicsTerminal<ElectricalPotential, ElectricalFlow>;
pub type ThermalTerminal = MultiPhysicsTerminal<ThermalPotential, ThermalFlow>;
