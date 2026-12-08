//! # Silicon Photonic Foundry PDK & PVT Monte Carlo Yield Engine
//!
//! Models physical silicon photonic foundry process design kit (PDK) variations:
//! - Waveguide dimensional tolerances ($\Delta w, \Delta h$) and dispersion sensitivities
//! - Process-Voltage-Temperature (PVT) corners (Typical TT, Fast-Fast FF, Slow-Slow SS, FS, SF)
//! - Directional coupler splitting ratio sensitivity ($K = \sin^2(\theta_{\text{coup}})$)
//! - MZI intrinsic phase bias imbalance and thermo-optic trim margins
//! - Hong-Ou-Mandel visibility degradation under fabrication non-uniformities
//! - Wafer-scale Monte Carlo yield statistical extraction

/// Silicon-on-Insulator (SOI) 220 nm strip waveguide physical parameters.
#[derive(Debug, Clone)]
pub struct PdkWaveguideConfig {
    /// Nominal core width in nanometers (default 500.0 nm).
    pub nominal_width_nm: f64,
    /// Nominal core height/thickness in nanometers (default 220.0 nm).
    pub nominal_height_nm: f64,
    /// Nominal operational wavelength in nanometers (default 1550.0 nm).
    pub nominal_wavelength_nm: f64,
    /// Nominal effective index $n_{\text{eff}, 0}$ at nominal geometry and 300 K.
    pub nominal_n_eff: f64,
    /// Group index $n_g$.
    pub nominal_n_group: f64,
    /// Sensitivity to core width $\partial n_{\text{eff}} / \partial w$ in $\text{nm}^{-1}$.
    pub dn_eff_dw: f64,
    /// Sensitivity to core height $\partial n_{\text{eff}} / \partial h$ in $\text{nm}^{-1}$.
    pub dn_eff_dh: f64,
    /// Sensitivity to ambient temperature $\partial n_{\text{eff}} / \partial T$ in $\text{K}^{-1}$.
    pub dn_eff_dt: f64,
    /// Sensitivity to wavelength dispersion $\partial n_{\text{eff}} / \partial \lambda$ in $\text{nm}^{-1}$.
    pub dn_eff_dlambda: f64,
}

impl Default for PdkWaveguideConfig {
    fn default() -> Self {
        Self {
            nominal_width_nm: 500.0,
            nominal_height_nm: 220.0,
            nominal_wavelength_nm: 1550.0,
            nominal_n_eff: 2.4450,
            nominal_n_group: 4.180,
            dn_eff_dw: 1.15e-3,       // +0.00115 per nm width
            dn_eff_dh: 1.85e-3,       // +0.00185 per nm height
            dn_eff_dt: 1.80e-4,       // thermo-optic coefficient of Si
            dn_eff_dlambda: -1.12e-3, // normal chromatic dispersion
        }
    }
}

impl PdkWaveguideConfig {
    /// Calculate perturbed effective index $n_{\text{eff}}$ under dimensional and thermal deviations.
    pub fn calculate_n_eff(&self, delta_w_nm: f64, delta_h_nm: f64, temp_c: f64, wl_nm: f64) -> f64 {
        let delta_t_k = temp_c - 25.0; // deviation from nominal 25 C
        let delta_wl_nm = wl_nm - self.nominal_wavelength_nm;

        self.nominal_n_eff
            + self.dn_eff_dw * delta_w_nm
            + self.dn_eff_dh * delta_h_nm
            + self.dn_eff_dt * delta_t_k
            + self.dn_eff_dlambda * delta_wl_nm
    }
}

/// Standard Process-Voltage-Temperature (PVT) fabrication corners.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PvtCorner {
    /// Typical-Typical: Nominal geometry, 25 C.
    Typical,
    /// Fast-Fast: $+3\sigma$ width, $+3\sigma$ height, colder (-40 C).
    FastFast,
    /// Slow-Slow: $-3\sigma$ width, $-3\sigma$ height, hotter (+85 C).
    SlowSlow,
    /// Fast-Slow: $+3\sigma$ width, $-3\sigma$ height, 25 C.
    FastSlow,
    /// Slow-Fast: $-3\sigma$ width, $+3\sigma$ height, 25 C.
    SlowFast,
}

impl PvtCorner {
    /// Return (delta_w_nm, delta_h_nm, temperature_c) for this corner.
    pub fn corner_parameters(&self, sigma_w: f64, sigma_h: f64) -> (f64, f64, f64) {
        match self {
            Self::Typical => (0.0, 0.0, 25.0),
            Self::FastFast => (3.0 * sigma_w, 3.0 * sigma_h, -40.0),
            Self::SlowSlow => (-3.0 * sigma_w, -3.0 * sigma_h, 85.0),
            Self::FastSlow => (3.0 * sigma_w, -3.0 * sigma_h, 25.0),
            Self::SlowFast => (-3.0 * sigma_w, 3.0 * sigma_h, 25.0),
        }
    }
}

/// Directional coupler fabrication sensitivity model.
#[derive(Debug, Clone)]
pub struct DirectionalCouplerPdkModel {
    /// Nominal coupling angle (nominal $\pi/4$ for balanced 50:50 splitting).
    pub nominal_coupling_angle_rad: f64,
    /// Sensitivity to waveguide width in rad/nm (gap narrows as width expands).
    pub dtheta_dw_rad_per_nm: f64,
    /// Sensitivity to waveguide thickness in rad/nm.
    pub dtheta_dh_rad_per_nm: f64,
    /// Sensitivity to temperature in rad/K.
    pub dtheta_dt_rad_per_k: f64,
}

impl Default for DirectionalCouplerPdkModel {
    fn default() -> Self {
        Self {
            nominal_coupling_angle_rad: std::f64::consts::FRAC_PI_4,
            dtheta_dw_rad_per_nm: 0.0075, // +0.0075 rad/nm
            dtheta_dh_rad_per_nm: 0.0025,
            dtheta_dt_rad_per_k: 0.0003,
        }
    }
}

impl DirectionalCouplerPdkModel {
    /// Evaluate power coupling ratio $K = \sin^2(\theta)$ and Hong-Ou-Mandel visibility $V_{\text{HOM}}$.
    pub fn evaluate_coupler(&self, delta_w_nm: f64, delta_h_nm: f64, temp_c: f64) -> (f64, f64) {
        let delta_t_k = temp_c - 25.0;
        let theta = self.nominal_coupling_angle_rad
            + self.dtheta_dw_rad_per_nm * delta_w_nm
            + self.dtheta_dh_rad_per_nm * delta_h_nm
            + self.dtheta_dt_rad_per_k * delta_t_k;

        let k_power = theta.sin().powi(2).clamp(0.0, 1.0);

        // Theoretical Hong-Ou-Mandel dip visibility:
        // V_HOM = 2*K*(1-K) / [K^2 + (1-K)^2] = 2*K*(1-K) / [1 - 2*K*(1-K)]
        let numer = 2.0 * k_power * (1.0 - k_power);
        let denom = 1.0 - numer;
        let v_hom = if denom > 1e-12 {
            (numer / denom).clamp(0.0, 1.0)
        } else {
            1.0
        };

        (k_power, v_hom)
    }
}

/// Die-level simulation measurement result.
#[derive(Debug, Clone)]
pub struct DieSimulationResult {
    pub die_id: usize,
    pub delta_w_nm: f64,
    pub delta_h_nm: f64,
    pub n_eff: f64,
    pub coupler_ratio_k: f64,
    pub hom_visibility: f64,
    pub mzi_phase_offset_rad: f64,
    pub is_passed: bool,
}

/// Statistical Monte Carlo yield analysis report.
#[derive(Debug, Clone)]
pub struct WaferYieldReport {
    pub total_dies_simulated: usize,
    pub passed_dies: usize,
    pub functional_yield_pct: f64,
    pub mean_coupler_ratio: f64,
    pub std_dev_coupler_ratio: f64,
    pub min_coupler_ratio: f64,
    pub max_coupler_ratio: f64,
    pub mean_hom_visibility: f64,
    pub min_hom_visibility: f64,
    pub corner_results: Vec<(PvtCorner, f64, f64)>, // (Corner, K, V_HOM)
}

/// Silicon Photonic Foundry PDK Monte Carlo Yield Simulator.
#[derive(Debug, Clone)]
pub struct PhotonicFoundrySimulator {
    pub waveguide_cfg: PdkWaveguideConfig,
    pub coupler_model: DirectionalCouplerPdkModel,
    /// Wafer-level 1-sigma width standard deviation in nm (nominal 4.0 nm).
    pub sigma_w_nm: f64,
    /// Wafer-level 1-sigma height standard deviation in nm (nominal 2.0 nm).
    pub sigma_h_nm: f64,
    /// Die-level local line-edge roughness standard deviation in nm (nominal 0.8 nm).
    pub sigma_local_nm: f64,
}

impl Default for PhotonicFoundrySimulator {
    fn default() -> Self {
        Self {
            waveguide_cfg: PdkWaveguideConfig::default(),
            coupler_model: DirectionalCouplerPdkModel::default(),
            sigma_w_nm: 4.0,
            sigma_h_nm: 2.0,
            sigma_local_nm: 0.8,
        }
    }
}

impl PhotonicFoundrySimulator {
    /// Evaluate all 5 standard PVT corners.
    pub fn evaluate_corners(&self) -> Vec<(PvtCorner, f64, f64)> {
        let corners = [
            PvtCorner::Typical,
            PvtCorner::FastFast,
            PvtCorner::SlowSlow,
            PvtCorner::FastSlow,
            PvtCorner::SlowFast,
        ];

        corners
            .iter()
            .map(|&c| {
                let (dw, dh, temp) = c.corner_parameters(self.sigma_w_nm, self.sigma_h_nm);
                let (k, v_hom) = self.coupler_model.evaluate_coupler(dw, dh, temp);
                (c, k, v_hom)
            })
            .collect()
    }

    /// Run full Monte Carlo yield simulation over $N$ fabricated dies.
    ///
    /// Specifications for pass:
    /// - Coupler power ratio $K \in [0.46, 0.54]$
    /// - MZI phase offset $|\Delta\phi| \le 0.15\ \text{rad}$ ($8.59^\circ$)
    /// - HOM Visibility $V_{\text{HOM}} \ge 95.0\%$
    pub fn run_monte_carlo_simulation(&self, num_dies: usize) -> WaferYieldReport {
        let mut results = Vec::with_capacity(num_dies);
        let mut passed_count = 0;

        let mut sum_k = 0.0;
        let mut sum_k_sqr = 0.0;
        let mut min_k = f64::MAX;
        let mut max_k = f64::MIN;

        let mut sum_v = 0.0;
        let mut min_v = f64::MAX;

        // Deterministic pseudo-random Gaussian generator (Box-Muller transform)
        let mut seed: u64 = 0xCAFEBABEDEADBEEF;
        let mut next_uniform = || {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            ((seed >> 11) as f64) / ((1u64 << 53) as f64)
        };

        let mut next_gaussian = |mean: f64, sigma: f64| -> f64 {
            let u1 = next_uniform().max(1e-12);
            let u2 = next_uniform();
            let z0 = (-2.0 * u1.ln()).sqrt() * (2.0 * std::f64::consts::PI * u2).cos();
            mean + sigma * z0
        };

        for die_id in 0..num_dies {
            let dw = next_gaussian(0.0, self.sigma_w_nm);
            let dh = next_gaussian(0.0, self.sigma_h_nm);
            let temp = 25.0; // nominal room temperature testing

            let n_eff = self.waveguide_cfg.calculate_n_eff(dw, dh, temp, 1550.0);
            let (k_power, v_hom) = self.coupler_model.evaluate_coupler(dw, dh, temp);

            // Local MZI arm mismatch
            let local_dw = next_gaussian(0.0, self.sigma_local_nm);
            const ARM_LENGTH_UM: f64 = 200.0;
            let delta_phi = (2.0 * std::f64::consts::PI / 1.550) * (self.waveguide_cfg.dn_eff_dw * local_dw) * ARM_LENGTH_UM * 1e-3;

            // Pass criteria
            let k_pass = (0.46..=0.54).contains(&k_power);
            let phi_pass = delta_phi.abs() <= 0.15;
            let v_pass = v_hom >= 0.95;
            let is_passed = k_pass && phi_pass && v_pass;

            if is_passed {
                passed_count += 1;
            }

            sum_k += k_power;
            sum_k_sqr += k_power * k_power;
            if k_power < min_k { min_k = k_power; }
            if k_power > max_k { max_k = k_power; }

            sum_v += v_hom;
            if v_hom < min_v { min_v = v_hom; }

            results.push(DieSimulationResult {
                die_id,
                delta_w_nm: dw,
                delta_h_nm: dh,
                n_eff,
                coupler_ratio_k: k_power,
                hom_visibility: v_hom,
                mzi_phase_offset_rad: delta_phi,
                is_passed,
            });
        }

        let n_f = num_dies as f64;
        let mean_k = sum_k / n_f;
        let variance_k = (sum_k_sqr / n_f) - (mean_k * mean_k);
        let std_dev_k = variance_k.max(0.0).sqrt();

        let mean_v = sum_v / n_f;
        let yield_pct = (passed_count as f64 / n_f) * 100.0;
        let corner_results = self.evaluate_corners();

        WaferYieldReport {
            total_dies_simulated: num_dies,
            passed_dies: passed_count,
            functional_yield_pct: yield_pct,
            mean_coupler_ratio: mean_k,
            std_dev_coupler_ratio: std_dev_k,
            min_coupler_ratio: min_k,
            max_coupler_ratio: max_k,
            mean_hom_visibility: mean_v,
            min_hom_visibility: min_v,
            corner_results,
        }
    }
}
