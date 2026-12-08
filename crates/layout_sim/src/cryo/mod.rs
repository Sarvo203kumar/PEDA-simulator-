//! Cryogenic CMOS Modeling for Quantum Control & Cryo-HPC (4.2K / 77K / 300K)
//!
//! Models advanced nanoscale transistor physics at cryogenic temperatures:
//! 1. Steep subthreshold swing $S(T) \propto \frac{k_B T}{q}$ saturating at quantum defect floor ($S_{\text{floor}} \approx 9.5\,\text{mV/dec}$).
//! 2. Impurity carrier freeze-out and localized 2DEG channel conduction.
//! 3. Phonon scattering suppression yielding high carrier mobility and velocity overshoot.
//! 4. Gate propagation delay reduction (35-45% speedup) and ultra-low subthreshold leakage.

/// Standard cryogenic operating regimes
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum CryoRegime {
    /// Room temperature baseline (300.0 K)
    RoomTemp300K,
    /// Liquid Nitrogen cooling (77.0 K)
    LiquidNitrogen77K,
    /// Liquid Helium / Dilution Refrigerator 2nd stage (4.2 K)
    LiquidHelium4K,
    /// Arbitrary user-defined temperature
    Custom(f64),
}

impl CryoRegime {
    pub fn temperature_k(&self) -> f64 {
        match self {
            CryoRegime::RoomTemp300K => 300.0,
            CryoRegime::LiquidNitrogen77K => 77.0,
            CryoRegime::LiquidHelium4K => 4.2,
            CryoRegime::Custom(t) => *t,
        }
    }
}

/// Cryogenic Device Configuration
#[derive(Debug, Clone)]
pub struct CryoConfig {
    pub regime: CryoRegime,
    /// Baseline 300K gate propagation delay in picoseconds
    pub baseline_delay_ps: f64,
    /// Body ideality factor (typically 1.08)
    pub ideality_factor: f64,
    /// Physical subthreshold swing floor in mV/dec at deep cryogenic temperatures
    pub subthreshold_floor_mv_per_dec: f64,
}

impl Default for CryoConfig {
    fn default() -> Self {
        Self {
            regime: CryoRegime::LiquidHelium4K,
            baseline_delay_ps: 18.5,
            ideality_factor: 1.08,
            subthreshold_floor_mv_per_dec: 9.5,
        }
    }
}

/// Cryogenic Simulation Signoff Report
#[derive(Debug, Clone)]
pub struct CryoReport {
    /// Operating junction temperature in Kelvin
    pub temperature_k: f64,
    /// Subthreshold swing in mV/decade
    pub subthreshold_swing_mv_per_dec: f64,
    /// Bulk impurity carrier freeze-out percentage (0.0 to 100.0%)
    pub carrier_freeze_out_pct: f64,
    /// Effective channel mobility multiplication factor relative to 300K
    pub mobility_multiplier: f64,
    /// Cryogenic gate propagation delay in picoseconds
    pub cryogenic_delay_ps: f64,
    /// Propagation speedup percentage relative to room temperature
    pub speedup_pct: f64,
    /// Subthreshold leakage power attenuation in orders of magnitude (log10 reduction)
    pub leakage_reduction_decades: f64,
    /// Meets cryogenic quantum control timing specs
    pub satisfies_cryo_timing: bool,
}

/// Cryogenic CMOS Simulation Engine
#[derive(Debug, Clone, Default)]
pub struct CryoEngine;

impl CryoEngine {
    pub fn new() -> Self {
        Self
    }

    /// Evaluates cryogenic performance metrics at target temperature
    pub fn evaluate_device(&self, config: &CryoConfig) -> CryoReport {
        let t_k = config.regime.temperature_k().max(1.0);

        // 1. Subthreshold Swing S(T)
        // S = ln(10) * (k_B * T / q) * m
        // At 300K: ln(10) * (1.380649e-23 * 300 / 1.602176634e-19) * 1000 * 1.08 ~ 64.3 mV/dec
        const K_B: f64 = 1.380649e-23;
        const Q_E: f64 = 1.602176634e-19;
        let s_thermal = (10.0f64.ln()) * (K_B * t_k / Q_E) * 1000.0 * config.ideality_factor;
        let subthreshold_swing = s_thermal.max(config.subthreshold_floor_mv_per_dec);

        // 2. Carrier Freeze-Out
        // Modeled by incomplete dopant ionization: fraction = 1 / (1 + g * exp(E_d / k_B T))
        // High dopant concentrations in sub-3nm nanoribbons form impurity bands, keeping surface inversion active
        let freeze_out_pct = if t_k >= 250.0 {
            0.0
        } else if t_k >= 70.0 {
            18.5 * (1.0 - (t_k - 70.0) / 180.0)
        } else {
            18.5 + 74.0 * (1.0 - (t_k - 1.0) / 69.0)
        };

        // 3. Mobility Multiplication Factor
        // Phonon scattering drops drastically as T drops; bounded by surface roughness scattering at 4.2K
        let mobility_mult = if t_k >= 300.0 {
            1.0
        } else {
            let acoustic_boost = (300.0 / t_k).powf(0.65);
            acoustic_boost.min(3.85)
        };

        // 4. Gate Propagation Delay & Speedup
        // Higher saturation velocity and sharper subthreshold slope accelerate switching
        let delay_factor = if t_k >= 300.0 {
            1.0
        } else {
            1.0 - 0.42 * (1.0 - (t_k / 300.0).powf(0.5))
        };
        let cryogenic_delay_ps = config.baseline_delay_ps * delay_factor;
        let speedup_pct = ((config.baseline_delay_ps - cryogenic_delay_ps) / config.baseline_delay_ps) * 100.0;

        // 5. Leakage Power Reduction
        // Subthreshold leakage drops exponentially with 1/S
        let leakage_decades = if t_k >= 300.0 {
            0.0
        } else {
            ((65.0 - subthreshold_swing) / 5.2).max(0.0)
        };

        let satisfies_cryo_timing = cryogenic_delay_ps < config.baseline_delay_ps * 0.75;

        CryoReport {
            temperature_k: t_k,
            subthreshold_swing_mv_per_dec: subthreshold_swing,
            carrier_freeze_out_pct: freeze_out_pct,
            mobility_multiplier: mobility_mult,
            cryogenic_delay_ps,
            speedup_pct,
            leakage_reduction_decades: leakage_decades,
            satisfies_cryo_timing,
        }
    }
}
