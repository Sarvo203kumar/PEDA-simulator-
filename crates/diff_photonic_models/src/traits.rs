//! Compact Model Trait Definition.

use diff_photonic_core::{MatrixC64, Result, SMatrix};
use std::collections::HashMap;

/// Unified trait for all physical compact models in the library.
pub trait CompactModel: Send + Sync {
    /// Unique component identifier or model name
    fn model_name(&self) -> &str;

    /// Ordered list of logical port names
    fn port_names(&self) -> Vec<String>;

    /// Evaluate NxN complex S-matrix at a single optical wavelength (meters)
    fn evaluate_s(&self, wavelength_m: f64) -> Result<SMatrix>;

    /// Vectorized batch evaluation across a wavelength array
    fn evaluate_s_batch(&self, wavelengths_m: &[f64]) -> Result<Vec<SMatrix>> {
        wavelengths_m.iter().map(|&wl| self.evaluate_s(wl)).collect()
    }

    /// Analytical partial derivatives dS/dp_k for reverse-mode adjoint sensitivity propagation
    fn evaluate_jacobian(&self, wavelength_m: f64) -> Result<HashMap<String, MatrixC64>>;
}
