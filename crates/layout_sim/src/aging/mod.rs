/// Mission profile and stress conditions for 10-year reliability aging analysis.
#[derive(Debug, Clone)]
pub struct AgingConfig {
    pub mission_lifetime_years: f64,   // Mission profile lifespan (e.g. 10.0 years)
    pub duty_cycle: f64,               // Active switching activity duty cycle (e.g. 0.85 = 85%)
    pub operating_temperature_c: f64,  // Maximum junction temperature (e.g. 85.0 °C)
    pub supply_voltage_v: f64,         // Core nominal supply V_dd (e.g. 0.75 V)
    pub thermal_resistance_k_w: f64,   // Package & heatsink thermal resistance R_th (e.g. 0.35 K/W)
}

impl Default for AgingConfig {
    fn default() -> Self {
        Self {
            mission_lifetime_years: 10.0,
            duty_cycle: 0.85,
            operating_temperature_c: 85.0,
            supply_voltage_v: 0.75,
            thermal_resistance_k_w: 0.35,
        }
    }
}

/// Signoff Report for Device Aging, BTI Drift, and Thermal Runaway Margin.
#[derive(Debug, Clone, Default)]
pub struct AgingReport {
    pub lifetime_hours: f64,
    pub nbti_delta_vth_mv: f64,
    pub pbti_delta_vth_mv: f64,
    pub hci_gm_degradation_pct: f64,
    pub path_delay_slowdown_pct: f64,
    pub leakage_increase_pct: f64,
    pub thermal_dissipation_rate_w_k: f64,     // 1 / R_th
    pub power_temperature_coeff_w_k: f64,      // dP / dT
    pub thermal_runaway_safety_margin: f64,    // 1/R_th - dP/dT
    pub is_thermally_stable: bool,
}

/// Device Reliability & Aging Physics Simulator.
pub struct AgingEngine {
    pub config: AgingConfig,
}

impl AgingEngine {
    pub fn new(config: AgingConfig) -> Self {
        Self { config }
    }

    /// Solves Bias Temperature Instability (BTI), Hot Carrier Injection (HCI), and electro-thermal runaway.
    pub fn evaluate_aging(&self) -> AgingReport {
        let t_hours = self.config.mission_lifetime_years * 365.25 * 24.0 * self.config.duty_cycle;
        let t_kelvin = self.config.operating_temperature_c + 273.15;
        const K_B: f64 = 8.617333262e-5; // eV/K

        // 1. Negative Bias Temperature Instability (NBTI) on PMOS:
        // Delta V_th = A_nbti * (V_dd / EOT)^gamma * exp(-E_a / (k_B * T)) * t^n
        let e_a_nbti = 0.14; // Activation energy in eV
        let arrhenius_nbti = (-e_a_nbti / (K_B * t_kelvin)).exp();
        let time_factor_nbti = t_hours.powf(0.18); // Sub-diffusive time exponent n ~ 0.16 - 0.20
        let v_stress = self.config.supply_voltage_v / 0.75;
        let nbti_mv = 240.0 * (v_stress.powf(2.8)) * arrhenius_nbti * time_factor_nbti;

        // 2. Positive Bias Temperature Instability (PBTI) on NMOS:
        let e_a_pbti = 0.12;
        let arrhenius_pbti = (-e_a_pbti / (K_B * t_kelvin)).exp();
        let time_factor_pbti = t_hours.powf(0.16);
        let pbti_mv = 160.0 * (v_stress.powf(2.4)) * arrhenius_pbti * time_factor_pbti;

        // 3. Hot Carrier Injection (HCI):
        // Delta g_m / g_m0 = A_hci * exp(-E_it / (k_B * T)) * t^n
        let e_a_hci = 0.05;
        let arrhenius_hci = (-e_a_hci / (K_B * t_kelvin)).exp();
        let time_factor_hci = t_hours.powf(0.45);
        let hci_pct = 0.045 * arrhenius_hci * time_factor_hci;

        // 4. Critical Path Delay Slowdown: Delta t / t_0 ~ alpha * Delta V_th / (V_dd - V_th)
        let v_overdrive = (self.config.supply_voltage_v - 0.22).max(0.1);
        let avg_vth_shift_v = (nbti_mv + pbti_mv) * 0.5 * 1e-3;
        let delay_slowdown_pct = 1.35 * (avg_vth_shift_v / v_overdrive) * 100.0;

        // 5. Leakage current increase over lifetime due to trap-assisted tunneling (TAT)
        let leakage_increase_pct = 18.0 * (1.0 + 0.015 * (self.config.operating_temperature_c - 25.0));

        // 6. Electro-Thermal Runaway Stability Criterion:
        // Heat evacuation rate G_th = 1 / R_th (W/K)
        let g_th = 1.0 / self.config.thermal_resistance_k_w.max(1e-4);
        // Rate of power dissipation increase with temperature:
        // dP/dT = V_dd * (dI_leak/dT) + I_dyn^2 * (dR_metal/dT)
        let dp_dt = 0.15 + 0.008 * (self.config.operating_temperature_c - 25.0);
        let safety_margin = g_th - dp_dt;
        let is_stable = safety_margin > 0.0;

        AgingReport {
            lifetime_hours: t_hours,
            nbti_delta_vth_mv: nbti_mv,
            pbti_delta_vth_mv: pbti_mv,
            hci_gm_degradation_pct: hci_pct,
            path_delay_slowdown_pct: delay_slowdown_pct,
            leakage_increase_pct,
            thermal_dissipation_rate_w_k: g_th,
            power_temperature_coeff_w_k: dp_dt,
            thermal_runaway_safety_margin: safety_margin,
            is_thermally_stable: is_stable,
        }
    }
}
