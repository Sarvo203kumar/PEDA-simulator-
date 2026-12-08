//! Photonic Quantum Hardware Bridge.
//! Decomposes optical unitaries into physical Mach-Zehnder Interferometers (MZI) meshes
//! and computes electro-optic micro-heater drive voltages.

use diff_photonic_core::{Complex, MatrixC64};
use diff_photonic_quantum::clements::ClementsMesh;

/// Bridge linking high-level PennyLane optical operations to silicon photonic hardware.
pub struct PhotonicBridge;

impl PhotonicBridge {
    /// Decomposes an m x m optical mode unitary into an MZI Clements mesh.
    pub fn compile_unitary_to_mzi_mesh(unitary: &MatrixC64) -> Result<ClementsMesh, String> {
        if unitary.rows != unitary.cols {
            return Err("Unitary matrix must be square".to_string());
        }
        ClementsMesh::decompose(unitary).map_err(|e| format!("Decomposition error: {:?}", e))
    }

    /// Converts an MZI phase shift (radians) to thermo-optic micro-heater DAC drive voltage.
    ///
    /// Physical relationship:
    /// Phase shift: Delta_phi = pi * (P / P_pi)
    /// Electrical Power: P = V^2 / R
    /// Drive Voltage: V = sqrt((phi / pi) * P_pi * R)
    pub fn phase_to_heater_voltage(phi_rad: f64, p_pi_mw: f64, resistance_ohms: f64) -> f64 {
        let normalized_phi = phi_rad.rem_euclid(2.0 * std::f64::consts::PI);
        let power_watts = (normalized_phi / std::f64::consts::PI) * (p_pi_mw * 1e-3);
        (power_watts * resistance_ohms).sqrt()
    }

    /// Creates a 50:50 Directional Coupler 2x2 transfer matrix.
    pub fn directional_coupler_50_50() -> MatrixC64 {
        let inv_sqrt2 = 1.0 / std::f64::consts::SQRT_2;
        let mut m = MatrixC64::zeros(2, 2);
        m.set(0, 0, Complex::new(inv_sqrt2, 0.0));
        m.set(0, 1, Complex::new(-inv_sqrt2, 0.0));
        m.set(1, 0, Complex::new(inv_sqrt2, 0.0));
        m.set(1, 1, Complex::new(inv_sqrt2, 0.0));
        m
    }
}
