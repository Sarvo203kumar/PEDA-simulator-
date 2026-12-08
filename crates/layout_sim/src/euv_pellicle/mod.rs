//! EUV Scanner Pellicle Membrane Multiphysics Engine
//!
//! Models thermo-mechanical behavior of freestanding EUV pellicle membranes:
//! 1. Multi-hundred-watt (500W - 1000W) EUV scanner source beam absorption.
//! 2. Vacuum Stefan-Boltzmann two-sided radiative thermal equilibrium.
//! 3. Non-linear membrane thermal expansion sag (w_0 < 400 um standoff clearance).
//! 4. In-plane thermo-mechanical Von Mises stress and fracture yield margin.

/// EUV Pellicle Membrane Core Material
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PellicleMaterial {
    /// Carbon Nanotube (CNT) Network - High emissivity and fracture toughness
    CarbonNanotube,
    /// Polycrystalline Silicon Core with Metal Silicide Passivation
    PolysiliconCore,
}

impl PellicleMaterial {
    pub fn name(&self) -> &'static str {
        match self {
            PellicleMaterial::CarbonNanotube => "Carbon Nanotube (CNT) Free-standing Membrane",
            PellicleMaterial::PolysiliconCore => "Polycrystalline Silicon Core (Poly-Si)",
        }
    }

    /// Hemispherical total thermal emissivity epsilon (two-sided radiation)
    pub fn emissivity(&self) -> f64 {
        match self {
            PellicleMaterial::CarbonNanotube => 0.65,
            PellicleMaterial::PolysiliconCore => 0.35,
        }
    }

    /// Coefficient of Thermal Expansion (CTE) in 1/K
    pub fn cte_per_k(&self) -> f64 {
        match self {
            PellicleMaterial::CarbonNanotube => 2.2e-6,
            PellicleMaterial::PolysiliconCore => 3.8e-6,
        }
    }

    /// Young's modulus of elasticity in GPa
    pub fn youngs_modulus_gpa(&self) -> f64 {
        match self {
            PellicleMaterial::CarbonNanotube => 180.0,
            PellicleMaterial::PolysiliconCore => 160.0,
        }
    }

    /// Mechanical fracture yield strength in Mega-Pascals (MPa)
    pub fn yield_strength_mpa(&self) -> f64 {
        match self {
            PellicleMaterial::CarbonNanotube => 2200.0,
            PellicleMaterial::PolysiliconCore => 1200.0,
        }
    }
}

/// EUV Pellicle Operating Configuration
#[derive(Debug, Clone)]
pub struct EuvPellicleConfig {
    pub material: PellicleMaterial,
    /// Membrane physical thickness in nanometers (nominal 25.0 nm)
    pub membrane_thickness_nm: f64,
    /// Reticle field span width in millimeters (nominal 110.0 mm)
    pub membrane_width_mm: f64,
    /// Reticle field span length in millimeters (nominal 140.0 mm)
    pub membrane_length_mm: f64,
    /// Total EUV scanner source beam power in Watts (nominal 600.0 W)
    pub euv_source_power_w: f64,
    /// Single-pass EUV optical transmission in percent (nominal 90.0% -> 10% absorbed)
    pub euv_transmission_pct: f64,
    /// Scanner exposure vacuum chamber wall temperature in Celsius (nominal 22.0 °C)
    pub ambient_temp_c: f64,
    /// Maximum allowable central out-of-plane sag clearance in micrometers (nominal 400.0 um)
    pub max_allowed_sag_um: f64,
}

impl Default for EuvPellicleConfig {
    fn default() -> Self {
        Self {
            material: PellicleMaterial::CarbonNanotube,
            membrane_thickness_nm: 25.0,
            membrane_width_mm: 110.0,
            membrane_length_mm: 140.0,
            euv_source_power_w: 600.0,
            euv_transmission_pct: 90.0,
            ambient_temp_c: 22.0,
            max_allowed_sag_um: 400.0,
        }
    }
}

/// EUV Pellicle Multiphysics Evaluation Report
#[derive(Debug, Clone)]
pub struct EuvPellicleReport {
    pub material_name: String,
    pub euv_source_power_w: f64,
    /// Absorbed thermal power in Watts
    pub absorbed_power_w: f64,
    /// Radiative equilibrium temperature in Celsius
    pub equilibrium_temp_c: f64,
    /// Temperature delta above ambient in Celsius
    pub temperature_rise_c: f64,
    /// Maximum central out-of-plane thermal expansion sag in micrometers
    pub central_sag_um: f64,
    /// In-plane thermo-mechanical Von Mises stress in MPa
    pub von_mises_stress_mpa: f64,
    /// Mechanical safety factor relative to fracture yield limit
    pub fracture_safety_factor: f64,
    /// True if membrane sag remains safely within standoff clearance (< 400 um)
    pub is_sag_compliant: bool,
    /// True if thermal stress remains below yield limit
    pub is_thermal_stress_safe: bool,
    /// Overall signoff status: clean if temperature < 500 °C, sag compliant, and stress safe
    pub is_pellicle_signoff_clean: bool,
}

/// EUV Pellicle Membrane Simulation Engine
#[derive(Debug, Clone, Default)]
pub struct EuvPellicleEngine;

impl EuvPellicleEngine {
    pub fn new() -> Self {
        Self
    }

    /// Evaluates vacuum Stefan-Boltzmann radiation, non-linear thermal sag, and mechanical stress
    pub fn evaluate_pellicle(&self, config: &EuvPellicleConfig) -> EuvPellicleReport {
        const STEFAN_BOLTZMANN: f64 = 5.670374e-8; // W/(m^2 * K^4)

        // 1. Absorbed EUV Beam Power: P_abs = P_source * (1 - Transmission)
        let absorption_fraction = (100.0 - config.euv_transmission_pct).max(0.0) / 100.0;
        let absorbed_power_w = config.euv_source_power_w * absorption_fraction;

        // 2. Membrane Radiative Area (Two-sided emission in vacuum: top + bottom)
        let area_single_m2 = (config.membrane_width_mm * 1e-3) * (config.membrane_length_mm * 1e-3);
        let area_radiative_m2 = 2.0 * area_single_m2;

        // 3. Stefan-Boltzmann Radiative Equilibrium:
        // P_abs = 2 * A * epsilon * sigma * (T_eq^4 - T_amb^4)
        // T_eq = [ (P_abs / (2 * A * epsilon * sigma)) + T_amb^4 ]^(1/4)
        let t_amb_k = config.ambient_temp_c + 273.15;
        let emiss = config.material.emissivity();
        let denom = area_radiative_m2 * emiss * STEFAN_BOLTZMANN;
        let t_eq_k = ((absorbed_power_w / denom.max(1e-12)) + t_amb_k.powi(4)).powf(0.25);
        let equilibrium_temp_c = t_eq_k - 273.15;
        let temperature_rise_c = equilibrium_temp_c - config.ambient_temp_c;

        // 4. Non-Linear Out-of-Plane Membrane Thermal Sag:
        // Thermal expansion strain: epsilon_th = alpha_CTE * Delta_T
        // Clamped mounting on rigid reticle frame with initial mechanical pre-tension (sigma_0 ~ 50 MPa)
        // suppresses unconstrained buckled sag by a pre-tension attenuation factor (eta_pre ~ 0.10):
        // w_0 = L * sqrt( (3/8) * epsilon_th ) * eta_pre
        let cte = config.material.cte_per_k();
        let thermal_strain = cte * temperature_rise_c.max(0.0);
        let span_m = config.membrane_width_mm * 1e-3;
        let pretension_factor = 0.10;
        let sag_m = span_m * (0.375 * thermal_strain).sqrt() * pretension_factor;
        let central_sag_um = sag_m * 1e6;

        // 5. In-Plane Thermo-Mechanical Von Mises Stress:
        // sigma_VM = E * epsilon_th
        let youngs_mpa = config.material.youngs_modulus_gpa() * 1e3;
        let von_mises_stress_mpa = youngs_mpa * thermal_strain;
        let yield_strength_mpa = config.material.yield_strength_mpa();
        let fracture_safety_factor = yield_strength_mpa / von_mises_stress_mpa.max(0.1);

        let is_sag_compliant = central_sag_um < config.max_allowed_sag_um;
        let is_thermal_stress_safe = fracture_safety_factor > 2.0;
        let is_pellicle_signoff_clean = equilibrium_temp_c < 500.0 && is_sag_compliant && is_thermal_stress_safe;

        EuvPellicleReport {
            material_name: config.material.name().to_string(),
            euv_source_power_w: config.euv_source_power_w,
            absorbed_power_w,
            equilibrium_temp_c,
            temperature_rise_c,
            central_sag_um,
            von_mises_stress_mpa,
            fracture_safety_factor,
            is_sag_compliant,
            is_thermal_stress_safe,
            is_pellicle_signoff_clean,
        }
    }
}
