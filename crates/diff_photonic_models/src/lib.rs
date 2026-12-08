//! # diff_photonic_models
//!
//! Canonical compact models (waveguide, directional coupler, ring resonator, MZI, phase shifter)
//! and zero-copy Touchstone reader/writer for differentiable photonic simulation.

pub mod coupler;
pub mod mzi;
pub mod phase_shifter;
pub mod ring;
pub mod touchstone;
pub mod traits;
pub mod waveguide;

pub use coupler::DirectionalCouplerModel;
pub use mzi::MziModel;
pub use phase_shifter::{CarrierDispersionPhaseShifter, ThermoOpticPhaseShifter};
pub use ring::AllPassRingModel;
pub use touchstone::{DataFormat, FrequencyUnit, TouchstoneData};
pub use traits::CompactModel;
pub use waveguide::WaveguideModel;
