//! # diff_photonic_pdk
//!
//! Foundry PDK Adapters, GDSII Stream Generator, and Optical DRC/LVS Verification.
//!
//! Provides:
//! - Multi-foundry PDK specifications (`SiEpicUbc`, `AimPhotonics`, `GfFotonix`).
//! - Pure-Rust standard GDSII binary stream generator (`GdsStreamWriter`).
//! - Parameterized component standard cells (Waveguide, Coupler, Phase Shifter, MZI).
//! - 4-Mode Clements QPU mesh physical layout synthesizer.
//! - Design Rule Checking (DRC) and Layout-Versus-Schematic (LVS) verification engine.

pub mod cells;
pub mod drc_lvs;
pub mod gds_stream;
pub mod pdk_spec;
pub mod qpu_mesh_layout;

pub use cells::{DirectionalCoupler5050Cell, MziClementsCell, StripWaveguideCell, ThermalPhaseShifterCell};
pub use drc_lvs::{DrcReport, DrcViolation, PdkDrcEngine, PdkLvsEngine};
pub use gds_stream::GdsStreamWriter;
pub use pdk_spec::{DesignRules, Foundry, LayerDef, LayerPurpose, PhotonicPdk};
pub use qpu_mesh_layout::QpuMeshLayoutSynthesizer;
