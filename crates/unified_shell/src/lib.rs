//! # unified_shell
//!
//! Unified Shell-and-Panel Architecture ("Photon-EDA") integrating:
//! - HDL Discrete-Event Simulator (`HdlSimPanel`)
//! - Photonic & Quantum Simulation (`PhotonicPanel`)
//! - Physical PDK Layout & DRC (`PhysicalLayoutPanel`)
//! - Live Electro-Photonic Co-Simulation Bridge & Cross-Domain Event Bus

pub mod panels;
#[cfg(windows)]
pub mod win32_host;
pub mod workbench;

pub use panels::{
    CrossDomainEvent, HdlSimPanel, PhotonicPanel, PhysicalLayoutPanel, WorkbenchPanel,
};
pub use workbench::{ActiveWorkspaceView, UnifiedWorkbench};
