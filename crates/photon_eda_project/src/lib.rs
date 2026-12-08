//! # photon_eda_project
//!
//! Unified project manifest (`photon_eda.toml` / `photon_eda.json`) and session model
//! linking HDL simulation, Photonic Quantum simulation, and Physical VLSI/PDK layout.

pub mod manifest;

pub use manifest::{
    BindingDirection, BridgeBindingSpec, BridgeConfig, CouplingModeSpec, HdlConfig,
    PhotonEdaProject, PhotonicConfig, PhysicalConfig, ProjectMetadata,
};
