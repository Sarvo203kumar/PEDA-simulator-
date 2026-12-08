use crate::geometry::Point;
use crate::simulator::semiconductor::Grid2D;

/// Co-Packaged Silicon Optical Waveguide on Semiconductor Substrate.
#[derive(Debug, Clone)]
pub struct PhotonicWaveguide {
    pub name: String,
    pub start: Point,
    pub end: Point,
    pub width_nm: i64,                    // 450 nm single-mode strip waveguide
    pub length_um: f64,                   // Waveguide physical path length
    pub nominal_index: f64,               // Silicon core refractive index at 1550 nm (n = 3.476)
    pub group_index: f64,                 // Group index n_g (~ 4.20)
    pub thermo_optic_coeff: f64,          // dn/dT = 1.86e-4 K^-1
}

impl PhotonicWaveguide {
    pub fn new(name: impl Into<String>, start: Point, end: Point, width_nm: i64) -> Self {
        let dx = (end.x - start.x) as f64 * 1e-3;
        let dy = (end.y - start.y) as f64 * 1e-3;
        let length_um = (dx * dx + dy * dy).sqrt();

        Self {
            name: name.into(),
            start,
            end,
            width_nm,
            length_um,
            nominal_index: 3.476,
            group_index: 4.20,
            thermo_optic_coeff: 1.86e-4,
        }
    }
}

/// Silicon Photonics Microring Resonator Modulator / Filter.
#[derive(Debug, Clone)]
pub struct CpoMicroring {
    pub name: String,
    pub center: Point,
    pub radius_um: f64,                   // e.g. 5.0 um
    pub resonant_wavelength_nm: f64,      // e.g. 1550.0 nm (C-band)
    pub free_spectral_range_nm: f64,      // FSR (e.g. 18.2 nm)
}

impl CpoMicroring {
    pub fn new(name: impl Into<String>, center: Point, radius_um: f64, wavelength_nm: f64) -> Self {
        Self {
            name: name.into(),
            center,
            radius_um,
            resonant_wavelength_nm: wavelength_nm,
            free_spectral_range_nm: 18.2,
        }
    }
}

/// Verification Signoff Report for Co-Packaged Optics & Thermo-Optic Stability.
#[derive(Debug, Clone, Default)]
pub struct CpoReport {
    pub waveguides_count: usize,
    pub microrings_count: usize,
    pub base_temp_c: f64,
    pub peak_temp_c: f64,
    pub temp_delta_c: f64,
    pub dn_eff: f64,
    pub phase_shift_rad: f64,
    pub phase_shift_deg: f64,
    pub resonance_wavelength_shift_nm: f64,
    pub optical_tuning_power_mw: f64,
}

/// Co-Packaged Optics (CPO) & Thermo-Optic Multiphysics Engine.
pub struct CpoEngine {
    pub laser_wavelength_nm: f64, // e.g. 1550.0 nm (Telecommunication C-Band)
    pub heater_efficiency_k_per_mw: f64, // e.g. 0.12 K/mW for integrated TiN micro-heater
}

impl Default for CpoEngine {
    fn default() -> Self {
        Self {
            laser_wavelength_nm: 1550.0,
            heater_efficiency_k_per_mw: 0.12,
        }
    }
}

impl CpoEngine {
    pub fn new(wavelength_nm: f64, heater_efficiency: f64) -> Self {
        Self {
            laser_wavelength_nm: wavelength_nm,
            heater_efficiency_k_per_mw: heater_efficiency,
        }
    }

    /// Solves optical phase error and wavelength detuning induced by spatial substrate heating.
    pub fn evaluate_thermo_optic_coupling(
        &self,
        waveguides: &[PhotonicWaveguide],
        microrings: &[CpoMicroring],
        thermal_grid: &Grid2D<f64>,
    ) -> CpoReport {
        let t_min = thermal_grid.data.iter().copied().fold(100.0f64, f64::min);
        let t_max = thermal_grid.data.iter().copied().fold(25.0f64, f64::max);
        let delta_t = (t_max - t_min).max(0.0);

        // Core thermo-optic index shift: dn = (dn/dT) * Delta_T
        const DN_DT_SI: f64 = 1.86e-4; // 1/K
        let dn_eff = DN_DT_SI * delta_t;

        // Longest waveguide optical phase accumulation
        let max_len_um = waveguides.iter().map(|w| w.length_um).fold(100.0f64, f64::max);
        let lambda_um = self.laser_wavelength_nm * 1e-3;

        // Phase shift: d_phi = (2 * pi / lambda) * dn * L
        let phase_shift_rad = (2.0 * std::f64::consts::PI / lambda_um) * dn_eff * max_len_um;
        let phase_shift_deg = phase_shift_rad * (180.0 / std::f64::consts::PI);

        // Resonant wavelength drift: d_lambda = (lambda_0 / n_g) * dn
        const N_GROUP: f64 = 4.20;
        let delta_lambda_nm = (self.laser_wavelength_nm / N_GROUP) * dn_eff;

        // Micro-heater thermal tuning power required to re-align resonance: P = Delta_T / efficiency
        let tuning_power_mw = delta_t / self.heater_efficiency_k_per_mw.max(0.01);

        CpoReport {
            waveguides_count: waveguides.len(),
            microrings_count: microrings.len(),
            base_temp_c: t_min,
            peak_temp_c: t_max,
            temp_delta_c: delta_t,
            dn_eff,
            phase_shift_rad,
            phase_shift_deg,
            resonance_wavelength_shift_nm: delta_lambda_nm,
            optical_tuning_power_mw: tuning_power_mw,
        }
    }
}
