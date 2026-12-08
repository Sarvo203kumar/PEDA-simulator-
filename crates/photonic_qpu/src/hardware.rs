//! Electro-Optic Hardware Compilation & Voltage Calibration in Rust.

use std::f64::consts::PI;

#[derive(Clone, Debug)]
pub struct HeaterDriveSpec {
    pub heater_id: String,
    pub target_phase_rad: f64,
    pub target_phase_deg: f64,
    pub power_mw: f64,
    pub voltage_v: f64,
    pub dac_code: u16,
    pub dac_hex: String,
}

pub struct HardwareCompiler {
    pub p_pi: f64,       // Watts per pi phase shift (default 0.020 W = 20 mW)
    pub resistance: f64, // Heater resistance in Ohms (default 100.0 Ohms)
    pub v_ref: f64,      // DAC full-scale reference voltage (default 5.0 V)
}

impl Default for HardwareCompiler {
    fn default() -> Self {
        Self {
            p_pi: 0.020,
            resistance: 100.0,
            v_ref: 5.0,
        }
    }
}

impl HardwareCompiler {
    pub fn new(p_pi: f64, resistance: f64, v_ref: f64) -> Self {
        Self {
            p_pi,
            resistance,
            v_ref,
        }
    }

    /// Converts a target phase shift phi into physical electrical drive specifications
    pub fn compile_phase(&self, heater_id: &str, phi: f64) -> HeaterDriveSpec {
        let phi_norm = phi.rem_euclid(2.0 * PI);
        let power_w = (phi_norm / PI) * self.p_pi;
        let power_mw = power_w * 1000.0;
        let voltage = (power_w * self.resistance).sqrt();

        let max_code = 65535.0;
        let code_raw = ((voltage / self.v_ref) * max_code).round();
        let dac_code = code_raw.clamp(0.0, max_code) as u16;

        HeaterDriveSpec {
            heater_id: heater_id.to_string(),
            target_phase_rad: phi_norm,
            target_phase_deg: phi_norm.to_degrees(),
            power_mw,
            voltage_v: voltage,
            dac_code,
            dac_hex: format!("0x{:04X}", dac_code),
        }
    }
}
