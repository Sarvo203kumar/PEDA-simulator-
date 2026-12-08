//! # diff_photonic_layout
//!
//! Photonic layout extraction, Optical Layout-Versus-Schematic (LVS),
//! sub-nanometer spatial pin snapping, topological DRC checking, and netlist synthesis.

pub mod centerline;
pub mod extractor;
pub mod lvs;

pub use centerline::{BendGeometry, BendGeometrySummary, WaveguidePathSample};
pub use extractor::{LayoutExtractor, PlacedCell};
pub use lvs::{LayoutOpticalPin, LvsReport, OpticalLink, OpticalLvsEngine};
