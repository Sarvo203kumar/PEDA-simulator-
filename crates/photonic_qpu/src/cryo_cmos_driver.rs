//! # Cryogenic CMOS Control ASIC & Electro-Optic Driver Engine
//!
//! Models integrated Cryo-CMOS mixed-signal driver circuits operating at 4.2 Kelvin:
//! - Temperature-dependent semiconductor physics ($300\ \text{K} \to 4.2\ \text{K}$):
//!   * Carrier mobility boost ($\mu_{\text{cryo}} \approx 2.5 \times \mu_{300\text{K}}$)
//!   * Threshold voltage shift ($\Delta V_{\text{th}} \approx +150\ \text{mV}$)
//!   * Steep subthreshold slope ($S_{\text{cryo}} \approx 20\ \text{mV/decade}$)
//! - High-speed pulse drivers delivering $V_\pi$ switching pulses to on-chip phase shifters
//! - Multi-channel thermal dissipation budget against 4.2 K cryocooler cooling capacity

/// Cryogenic CMOS transistor physical parameters.
#[derive(Debug, Clone)]
pub struct CryoTransistorModel {
    /// Operating temperature in Kelvin (nominal 4.2 K).
    pub temperature_k: f64,
    /// 300 K room-temperature threshold voltage in Volts (nominal 0.35 V).
    pub vth_300k_v: f64,
    /// Threshold voltage temperature coefficient in mV/K (nominal -0.50 mV/K).
    pub temp_coeff_vth_mv_per_k: f64,
    /// Room-temperature carrier mobility in $\text{cm}^2/(\text{V}\cdot\text{s})$ (nominal 350.0).
    pub mobility_300k: f64,
    /// Subthreshold swing at 4.2 K in mV/decade (nominal 20.0).
    pub subthreshold_swing_cryo_mv_per_dec: f64,
}

impl Default for CryoTransistorModel {
    fn default() -> Self {
        Self {
            temperature_k: 4.2,
            vth_300k_v: 0.350,
            temp_coeff_vth_mv_per_k: -0.52,
            mobility_300k: 350.0,
            subthreshold_swing_cryo_mv_per_dec: 20.0,
        }
    }
}

impl CryoTransistorModel {
    /// Threshold voltage at cryogenic operating temperature in Volts:
    /// $$V_{\text{th}}(T) = V_{\text{th}}(300\text{K}) + \frac{dV_{\text{th}}}{dT} (T - 300\text{K})$$
    pub fn threshold_voltage_v(&self) -> f64 {
        let delta_t = self.temperature_k - 300.0;
        self.vth_300k_v + (self.temp_coeff_vth_mv_per_k * 1e-3) * delta_t
    }

    /// Enhanced carrier mobility at cryogenic temperature in $\text{cm}^2/(\text{V}\cdot\text{s})$:
    /// Phonon freeze-out yields a $\sim 2.5\times$ mobility enhancement in 28 nm / 14 nm nodes.
    pub fn cryogenic_mobility(&self) -> f64 {
        let mobility_gain = (300.0 / self.temperature_k).powf(0.35).min(2.6);
        self.mobility_300k * mobility_gain
    }
}

/// Multi-channel Cryo-CMOS electro-optic driver ASIC configuration.
#[derive(Debug, Clone)]
pub struct CryoCmosAsicConfig {
    pub transistor: CryoTransistorModel,
    /// Number of integrated driver channels (nominal 16).
    pub num_channels: usize,
    /// Target output pulse voltage matching modulator $V_\pi$ (nominal 1.80 V).
    pub v_pi_output_v: f64,
    /// Output load impedance per channel in Ohms (nominal 50.0).
    pub load_impedance_ohms: f64,
    /// Output capacitance per channel in femtofarads (nominal 80.0 fF).
    pub load_capacitance_ff: f64,
    /// Static quiescent leakage power of entire ASIC in milliwatts (nominal 12.5 mW).
    pub static_power_mw: f64,
    /// Cryocooler 4.2 K stage available cooling power in milliwatts (nominal 1000.0 mW = 1.0 W).
    pub cryocooler_cooling_capacity_mw: f64,
}

impl Default for CryoCmosAsicConfig {
    fn default() -> Self {
        Self {
            transistor: CryoTransistorModel::default(),
            num_channels: 16,
            v_pi_output_v: 1.80,
            load_impedance_ohms: 50.0,
            load_capacitance_ff: 80.0,
            static_power_mw: 12.5,
            cryocooler_cooling_capacity_mw: 1000.0,
        }
    }
}

/// Cryogenic ASIC power dissipation and thermal margin report.
#[derive(Debug, Clone)]
pub struct CryoThermalBudgetReport {
    pub temperature_k: f64,
    pub vth_shift_mv: f64,
    pub mobility_enhancement_ratio: f64,
    pub energy_per_pulse_pj: f64,
    pub total_dynamic_power_mw: f64,
    pub total_static_power_mw: f64,
    pub total_dissipated_power_mw: f64,
    pub cooling_capacity_mw: f64,
    pub cooling_power_margin_mw: f64,
    pub thermal_budget_passed: bool,
}

impl CryoCmosAsicConfig {
    /// Calculate energy consumed per switching pulse in picojoules:
    /// $$E_{\text{pulse}} = C_{\text{load}} V_\pi^2 + \frac{V_\pi^2}{R_{\text{load}}} \tau_{\text{pulse}}$$
    pub fn energy_per_pulse_pj(&self, pulse_duration_ps: f64) -> f64 {
        let cap_energy_j = (self.load_capacitance_ff * 1e-15) * self.v_pi_output_v.powi(2);
        let res_energy_j = (self.v_pi_output_v.powi(2) / self.load_impedance_ohms) * (pulse_duration_ps * 1e-12);
        (cap_energy_j + res_energy_j) * 1e12
    }

    /// Evaluate total ASIC power dissipation and check against the 4.2 K cryocooler thermal budget.
    pub fn evaluate_thermal_budget(
        &self,
        repetition_rate_mhz: f64,
        pulse_duration_ps: f64,
        activity_factor: f64,
    ) -> CryoThermalBudgetReport {
        let e_pulse_pj = self.energy_per_pulse_pj(pulse_duration_ps);
        let e_pulse_j = e_pulse_pj * 1e-12;

        let total_pulse_rate_hz = (self.num_channels as f64) * activity_factor * (repetition_rate_mhz * 1e6);
        let dynamic_power_w = total_pulse_rate_hz * e_pulse_j;
        let dynamic_power_mw = dynamic_power_w * 1e3;

        let total_dissipated_mw = self.static_power_mw + dynamic_power_mw;
        let margin_mw = self.cryocooler_cooling_capacity_mw - total_dissipated_mw;
        let passed = margin_mw > 0.0;

        let vth_shift = (self.transistor.threshold_voltage_v() - self.transistor.vth_300k_v) * 1e3;
        let mobility_ratio = self.transistor.cryogenic_mobility() / self.transistor.mobility_300k;

        CryoThermalBudgetReport {
            temperature_k: self.transistor.temperature_k,
            vth_shift_mv: vth_shift,
            mobility_enhancement_ratio: mobility_ratio,
            energy_per_pulse_pj: e_pulse_pj,
            total_dynamic_power_mw: dynamic_power_mw,
            total_static_power_mw: self.static_power_mw,
            total_dissipated_power_mw: total_dissipated_mw,
            cooling_capacity_mw: self.cryocooler_cooling_capacity_mw,
            cooling_power_margin_mw: margin_mw,
            thermal_budget_passed: passed,
        }
    }
}
