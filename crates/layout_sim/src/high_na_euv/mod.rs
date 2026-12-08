//! High-NA Extreme Ultraviolet (EUV) 0.55 NA Anamorphic Lithography & Stochastics Engine
//!
//! Models sub-2nm node optical patterning (A14/A10 nodes):
//! 1. High Numerical Aperture (0.55 NA) anamorphic optics ($4\times$ X, $8\times$ Y magnification).
//! 2. Asymmetric optical transfer function and resolution limit ($7.36\,\text{nm}$).
//! 3. Low-dose photon shot noise Poisson stochastics ($20\text{--}35\,\text{photons/nm}^2$).
//! 4. Line-Width Roughness (LWR) and stochastic nano-bridge/pinch-off defect probability.

/// High-NA EUV Scanner & Illumination Configuration
#[derive(Debug, Clone)]
pub struct HighNaEuvConfig {
    /// Numerical aperture (nominal 0.55)
    pub numerical_aperture: f64,
    /// EUV exposure wavelength in nanometers (13.5 nm)
    pub wavelength_nm: f64,
    /// Anamorphic magnification in X (nominal 4.0x)
    pub magnification_x: f64,
    /// Anamorphic magnification in Y (nominal 8.0x)
    pub magnification_y: f64,
    /// Exposure dose in mJ/cm^2 (nominal 35.0 mJ/cm^2)
    pub dose_mj_per_cm2: f64,
    /// Target pattern critical dimension (CD) in nanometers (e.g. 8.0 nm)
    pub target_cd_nm: f64,
    /// Scanner flare percentage (nominal 3.2%)
    pub flare_pct: f64,
}

impl Default for HighNaEuvConfig {
    fn default() -> Self {
        Self {
            numerical_aperture: 0.55,
            wavelength_nm: 13.5,
            magnification_x: 4.0,
            magnification_y: 8.0,
            dose_mj_per_cm2: 35.0,
            target_cd_nm: 8.0,
            flare_pct: 3.2,
        }
    }
}

/// High-NA EUV Optical & Stochastic Evaluation Report
#[derive(Debug, Clone)]
pub struct HighNaEuvReport {
    /// Scanner numerical aperture
    pub numerical_aperture: f64,
    /// Theoretical Rayleigh/Abbe single-exposure resolution limit in nanometers
    pub resolution_limit_nm: f64,
    /// Optical anamorphic asymmetry ratio (My / Mx)
    pub anamorphic_ratio: f64,
    /// Photon areal density in photons per square nanometer
    pub photon_density_per_nm2: f64,
    /// Relative photon shot noise fluctuation percentage (sigma_N / N)
    pub photon_shot_noise_pct: f64,
    /// 3-Sigma Line-Width Roughness (LWR) in nanometers
    pub lwr_3sigma_nm: f64,
    /// Stochastic bridging/pinch-off defect probability per feature
    pub stochastic_defect_probability: f64,
    /// Signoff status: true if stochastic defect probability is safely below 1e-9
    pub is_stochastically_clean: bool,
}

/// High-NA EUV Simulation Engine
#[derive(Debug, Clone, Default)]
pub struct HighNaEuvEngine;

impl HighNaEuvEngine {
    pub fn new() -> Self {
        Self
    }

    /// Evaluates High-NA EUV optical resolution and photon shot noise stochastics
    pub fn evaluate_optics(&self, config: &HighNaEuvConfig) -> HighNaEuvReport {
        // 1. Single-Exposure Resolution Limit: R = k1 * lambda / NA
        // For leading-edge High-NA EUV resist processes, k1 factor ~ 0.30
        let k1 = 0.30;
        let resolution_limit_nm = (k1 * config.wavelength_nm) / config.numerical_aperture;

        // 2. Anamorphic Asymmetry Ratio
        let anamorphic_ratio = config.magnification_y / config.magnification_x.max(1e-3);

        // 3. Photon Shot Noise Stochastics
        // Energy of a single 13.5 nm photon: E = h * c / lambda
        const H_PLANCK: f64 = 6.62607015e-34; // J*s
        const C_LIGHT: f64 = 2.99792458e8;    // m/s
        let lambda_m = config.wavelength_nm * 1e-9;
        let e_photon_j = (H_PLANCK * C_LIGHT) / lambda_m;

        // Dose in J/m^2: 1 mJ/cm^2 = 10 J/m^2
        let dose_j_m2 = config.dose_mj_per_cm2 * 10.0;
        // Photons per square meter:
        let photons_per_m2 = dose_j_m2 / e_photon_j;
        // Photons per square nanometer (1 m^2 = 1e18 nm^2):
        let photon_density_per_nm2 = photons_per_m2 * 1e-18;

        // Feature area for noise evaluation: CD^2
        let feature_area_nm2 = config.target_cd_nm * config.target_cd_nm;
        let photons_per_feature = (photon_density_per_nm2 * feature_area_nm2).max(1.0);

        // Relative shot noise follows Poisson statistics: sigma / N = 1 / sqrt(N)
        let shot_noise_ratio = 1.0 / photons_per_feature.sqrt();
        let photon_shot_noise_pct = shot_noise_ratio * 100.0;

        // 4. Line-Width Roughness (LWR)
        // Scaled with shot noise and chemical resist diffusion blur
        let lwr_3sigma_nm = (1.8 * shot_noise_ratio * config.target_cd_nm).max(0.85);

        // 5. Stochastic Nano-Bridge / Pinch-off Defect Probability
        // P_defect = 0.5 * erfc(Z / sqrt(2)), where Z is the distance to critical necking in sigmas
        // Critical necking occurs if stochastic excursion > 0.45 * CD
        let sigma_lwr = lwr_3sigma_nm / 3.0;
        let z_defect = (0.45 * config.target_cd_nm) / sigma_lwr.max(1e-6);
        let defect_prob = 0.5 * erfc(z_defect / std::f64::consts::SQRT_2);

        let is_stochastically_clean = defect_prob < 1e-9;

        HighNaEuvReport {
            numerical_aperture: config.numerical_aperture,
            resolution_limit_nm,
            anamorphic_ratio,
            photon_density_per_nm2,
            photon_shot_noise_pct,
            lwr_3sigma_nm,
            stochastic_defect_probability: defect_prob,
            is_stochastically_clean,
        }
    }
}

/// Complementary error function erfc(x) = 1.0 - erf(x)
fn erfc(x: f64) -> f64 {
    1.0 - approx_erf(x)
}

/// Numerical approximation of error function erf(x) (Abramowitz & Stegun formula 7.1.26)
fn approx_erf(x: f64) -> f64 {
    let sign = if x < 0.0 { -1.0 } else { 1.0 };
    let x_abs = x.abs();

    let a1 = 0.254829592;
    let a2 = -0.284496736;
    let a3 = 1.421413741;
    let a4 = -1.453152027;
    let a5 = 1.061405429;
    let p = 0.3275911;

    let t = 1.0 / (1.0 + p * x_abs);
    let poly = (((((a5 * t + a4) * t) + a3) * t + a2) * t + a1) * t;
    let y = 1.0 - poly * (-x_abs * x_abs).exp();
    sign * y
}
