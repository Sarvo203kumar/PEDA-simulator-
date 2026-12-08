//! # diff_photonic_core
//!
//! Foundational data types, high-precision complex matrix operations,
//! modal port definitions, and physical S-matrix representations for
//! differentiable photonic circuit simulation.

pub mod complex;
pub mod error;
pub mod matrix;
pub mod smatrix;
pub mod types;

pub use complex::Complex;
pub use error::{PhotonicError, Result};
pub use matrix::MatrixC64;
pub use smatrix::SMatrix;
pub use types::{
    constants, dispersive_effective_index, evaluate_2mode_mzi_transmission, Coordinate2D,
    ModalPortId, OpticalPort, Polarization,
};
