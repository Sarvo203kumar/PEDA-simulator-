//! Piezoresistive Stress-Mobility Modulation Engine (Anisotropic Silicon Tensor)
//!
//! Models full tensor coupling between mechanical stress fields and carrier mobility in silicon:
//! 1. Silicon [110] channel orientation anisotropic piezoresistive tensor ($\pi_{11}', \pi_{12}'$).
//! 2. Uniaxial and biaxial stress effects on NMOS electron and PMOS hole mobility.
//! 3. Proximity-induced stress fields from TSV thermal expansion mismatch.
//! 4. Dynamic drive current ($I_{\text{on}}$) and cell propagation delay modulation.

/// 2D In-Plane Mechanical Stress State (in Megapascals MPa)
#[derive(Debug, Clone, Copy)]
pub struct StressState2D {
    /// Normal stress in X direction (MPa), positive = tensile, negative = compressive
    pub sigma_xx_mpa: f64,
    /// Normal stress in Y direction (MPa)
    pub sigma_yy_mpa: f64,
    /// In-plane shear stress (MPa)
    pub tau_xy_mpa: f64,
}

impl StressState2D {
    pub fn new(sigma_xx_mpa: f64, sigma_yy_mpa: f64, tau_xy_mpa: f64) -> Self {
        Self {
            sigma_xx_mpa,
            sigma_yy_mpa,
            tau_xy_mpa,
        }
    }

    pub fn equibiaxial(stress_mpa: f64) -> Self {
        Self {
            sigma_xx_mpa: stress_mpa,
            sigma_yy_mpa: stress_mpa,
            tau_xy_mpa: 0.0,
        }
    }
}

/// Transistor channel carrier type
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChannelType {
    Nmos,
    Pmos,
}

/// Channel layout direction on (001) silicon wafer
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChannelOrientation {
    /// Standard industry orientation along [110] crystal axis
    Along110,
    /// Alternative orientation along [100] crystal axis
    Along100,
}

/// Piezoresistive Evaluation Report
#[derive(Debug, Clone)]
pub struct PiezoReport {
    pub channel_type: ChannelType,
    pub orientation: ChannelOrientation,
    pub longitudinal_stress_mpa: f64,
    pub transverse_stress_mpa: f64,
    /// Percentage change in effective carrier mobility (e.g. +12.5%)
    pub mobility_change_pct: f64,
    /// Percentage change in drive current I_on
    pub drive_current_change_pct: f64,
    /// Percentage change in gate propagation delay (negative = speedup)
    pub delay_change_pct: f64,
    /// Absolute delay shift in picoseconds from baseline
    pub delay_shift_ps: f64,
    /// True if stress induced skew remains within acceptable cell library limits (+-25%)
    pub is_within_safe_margin: bool,
}

/// Piezoresistive Stress-Mobility Engine
#[derive(Debug, Clone, Default)]
pub struct PiezoEngine;

impl PiezoEngine {
    pub fn new() -> Self {
        Self
    }

    /// Evaluates carrier mobility and timing modulation for a standard cell under stress
    pub fn evaluate_stress(
        &self,
        channel: ChannelType,
        orientation: ChannelOrientation,
        stress: &StressState2D,
        baseline_delay_ps: f64,
    ) -> PiezoReport {
        // Assume channel is aligned along X-axis: sigma_longitudinal = sigma_xx, sigma_transverse = sigma_yy
        let s_long = stress.sigma_xx_mpa;
        let s_trans = stress.sigma_yy_mpa;

        // Piezoresistive coefficients for Silicon (in units of 1e-4 / MPa = 1e-10 / Pa):
        // Delta rho / rho = pi_long * sigma_long + pi_trans * sigma_trans
        // Delta mu / mu ~ - Delta rho / rho
        //
        // For [110] orientation on (001) wafer:
        // NMOS: pi_long = -3.16e-4 / MPa, pi_trans = -1.76e-4 / MPa
        //       -> tensile stress (s > 0) INCREASES mobility (d_mu / mu > 0)
        // PMOS: pi_long = +7.18e-4 / MPa, pi_trans = -6.63e-4 / MPa
        //       -> compressive stress (s < 0) INCREASES mobility (d_mu / mu > 0)
        let (pi_long_inv, pi_trans_inv) = match (channel, orientation) {
            (ChannelType::Nmos, ChannelOrientation::Along110) => (3.16e-4, 1.76e-4),
            (ChannelType::Nmos, ChannelOrientation::Along100) => (1.02e-4, 5.34e-4),
            (ChannelType::Pmos, ChannelOrientation::Along110) => (-7.18e-4, 6.63e-4),
            (ChannelType::Pmos, ChannelOrientation::Along100) => (-3.50e-4, -3.50e-4),
        };

        // Relative mobility shift: Delta mu / mu
        let delta_mu_ratio = pi_long_inv * s_long + pi_trans_inv * s_trans;
        let mobility_change_pct = delta_mu_ratio * 100.0;

        // First-order saturation current modulation
        let drive_current_change_pct = mobility_change_pct;

        // Delay inversely scales with drive current: t_delay = t_0 / (1 + delta_mu) ~ t_0 * (1 - delta_mu)
        let delay_change_pct = -mobility_change_pct;
        let delay_shift_ps = baseline_delay_ps * (delay_change_pct / 100.0);

        let is_within_safe_margin = mobility_change_pct.abs() <= 25.0;

        PiezoReport {
            channel_type: channel,
            orientation,
            longitudinal_stress_mpa: s_long,
            transverse_stress_mpa: s_trans,
            mobility_change_pct,
            drive_current_change_pct,
            delay_change_pct,
            delay_shift_ps,
            is_within_safe_margin,
        }
    }

    /// Evaluates TSV thermo-mechanical hoop stress at radial distance r from TSV center
    /// sigma_rr = -0.5 * Delta_alpha * Delta_T * E * (R_tsv / r)^2
    pub fn compute_tsv_thermal_stress(
        &self,
        r_um: f64,
        tsv_radius_um: f64,
        delta_temp_c: f64,
    ) -> StressState2D {
        if r_um <= tsv_radius_um {
            // Inside or at the edge of the TSV
            return StressState2D::equibiaxial(250.0);
        }

        // CTE mismatch between Copper (16.5 ppm/K) and Silicon (2.6 ppm/K) -> Delta_alpha = 13.9 ppm/K
        // Young's modulus of Silicon E = 130 GPa = 130,000 MPa
        const DELTA_ALPHA: f64 = 13.9e-6;
        const YOUNG_E_MPA: f64 = 130_000.0;

        let ratio = (tsv_radius_um / r_um).powi(2);
        let peak_stress = 0.5 * DELTA_ALPHA * delta_temp_c * YOUNG_E_MPA * ratio;

        // In polar coordinates around TSV: radial is compressive (-), tangential is tensile (+)
        StressState2D::new(-peak_stress, peak_stress, 0.0)
    }
}
