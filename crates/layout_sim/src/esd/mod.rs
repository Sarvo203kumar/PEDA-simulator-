//! Transient Electrostatic Discharge (ESD) & Transmission Line Pulse (TLP) Verification
//!
//! Models fast transient ESD discharge events and layout clamp verification:
//! 1. Sub-nanosecond Charged Device Model (CDM: $1\text{--}5\,\text{A}$, $150\,\text{ps}$ rise time) and HBM.
//! 2. Fast transient inductive voltage overshoot: $V_{\text{peak}} = V_{\text{clamp}} + L_{\text{bus}} \frac{dI}{dt}$.
//! 3. Thin-oxide gate dielectric breakdown safety margin ($E_{\text{ox}} > 10\,\text{MV/cm} \implies V_{\text{breakdown}} \approx 2.1\,\text{V}$).
//! 4. Secondary thermal breakdown failure current threshold ($I_{t2}$).

/// Standardized ESD event profile
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum EsdEventModel {
    /// Charged Device Model (fast sub-nanosecond discharge)
    ChargedDeviceModel { peak_current_a: f64, rise_time_ps: f64 },
    /// Human Body Model (100 pF / 1.5 kOhm standard discharge)
    HumanBodyModel { voltage_kv: f64 },
}

impl Default for EsdEventModel {
    fn default() -> Self {
        Self::ChargedDeviceModel {
            peak_current_a: 3.5,
            rise_time_ps: 150.0,
        }
    }
}

/// Active ESD Clamp Device Specification
#[derive(Debug, Clone)]
pub struct EsdClampSpec {
    pub clamp_name: String,
    /// Trigger voltage in Volts (Vt1, nominal 1.25 V)
    pub trigger_voltage_v: f64,
    /// Dynamic on-resistance in Ohms (nominal 0.40 Ohm)
    pub dynamic_on_resistance_ohms: f64,
    /// Holding voltage in Volts (Vh, nominal 0.95 V)
    pub holding_voltage_v: f64,
    /// Secondary thermal breakdown current threshold in Amperes (It2, nominal 5.0 A)
    pub second_breakdown_it2_a: f64,
    /// Clamp trigger turn-on latency in picoseconds (nominal 60.0 ps)
    pub turn_on_delay_ps: f64,
}

impl Default for EsdClampSpec {
    fn default() -> Self {
        Self {
            clamp_name: "GGNMOS_ACTIVE_RAIL_CLAMP".to_string(),
            trigger_voltage_v: 1.15,
            dynamic_on_resistance_ohms: 0.15,
            holding_voltage_v: 0.85,
            second_breakdown_it2_a: 5.0,
            turn_on_delay_ps: 30.0,
        }
    }
}

/// Layout ESD Bus and Discharge Path Parasitics
#[derive(Debug, Clone)]
pub struct EsdLayoutPath {
    /// Parasitic loop inductance of the discharge rail in nanohenries (nominal 0.03 nH)
    pub loop_inductance_nh: f64,
    /// Series resistance of the metal discharge trace in Ohms (nominal 0.03 Ohm)
    pub bus_resistance_ohms: f64,
    /// Maximum allowable gate dielectric rupture breakdown voltage in Volts (nominal 2.10 V)
    pub gate_breakdown_voltage_v: f64,
}

impl Default for EsdLayoutPath {
    fn default() -> Self {
        Self {
            loop_inductance_nh: 0.03,
            bus_resistance_ohms: 0.03,
            gate_breakdown_voltage_v: 2.10,
        }
    }
}

/// ESD Transient Verification Report
#[derive(Debug, Clone)]
pub struct EsdReport {
    /// Peak transient discharge current in Amperes
    pub peak_current_a: f64,
    /// Current slew rate dI/dt in Amperes per nanosecond
    pub current_slew_rate_a_per_ns: f64,
    /// Dynamic resistive voltage drop across clamp and bus in Volts
    pub resistive_drop_v: f64,
    /// Fast transient inductive voltage overshoot L * (dI/dt) in Volts
    pub inductive_overshoot_v: f64,
    /// Total peak transient voltage seen by the protected gate in Volts
    pub peak_transient_voltage_v: f64,
    /// Protected gate dielectric breakdown limit in Volts
    pub gate_breakdown_voltage_v: f64,
    /// Dielectric safety margin in Volts (V_breakdown - V_peak)
    pub dielectric_safety_margin_v: f64,
    /// Thermal current headroom before clamp burnout in Amperes (It2 - I_peak)
    pub thermal_current_margin_a: f64,
    /// Overall ESD signoff status
    pub is_esd_safe: bool,
}

/// ESD Layout Verification Engine
#[derive(Debug, Clone, Default)]
pub struct EsdEngine;

impl EsdEngine {
    pub fn new() -> Self {
        Self
    }

    /// Evaluates transient ESD discharge waveform against layout clamp and gate oxide breakdown limits
    pub fn evaluate_transient(
        &self,
        event: &EsdEventModel,
        clamp: &EsdClampSpec,
        path: &EsdLayoutPath,
    ) -> EsdReport {
        // 1. Determine Event Current and Slew Rate
        let (i_peak, rise_time_ps) = match event {
            EsdEventModel::ChargedDeviceModel { peak_current_a, rise_time_ps } => {
                (*peak_current_a, *rise_time_ps)
            }
            EsdEventModel::HumanBodyModel { voltage_kv } => {
                // HBM standard: I_peak = V / 1500 Ohm (e.g. 2000V / 1500 ~ 1.33 A), rise time ~ 10 ns
                let i_hbm = (voltage_kv * 1000.0) / 1500.0;
                (i_hbm, 10_000.0)
            }
        };

        // Slew rate: dI/dt in A/ns
        let rise_time_ns = rise_time_ps * 1e-3;
        let di_dt_a_per_ns = i_peak / rise_time_ns.max(1e-3);

        // 2. Inductive Voltage Overshoot: V_L = L * (dI/dt)
        // L in nH, dI/dt in A/ns -> V_L in Volts
        // Turn-on delay dampens initial inductive peak
        let turn_on_fraction = (clamp.turn_on_delay_ps / rise_time_ps.max(1.0)).min(1.0);
        let inductive_overshoot_v = path.loop_inductance_nh * di_dt_a_per_ns * turn_on_fraction;

        // 3. Dynamic Resistive Clamping Voltage: V_R = V_h + I * (R_on + R_bus)
        let total_r = clamp.dynamic_on_resistance_ohms + path.bus_resistance_ohms;
        let resistive_drop_v = clamp.holding_voltage_v + i_peak * total_r;

        // 4. Total Peak Transient Voltage
        let peak_transient_voltage_v = resistive_drop_v + inductive_overshoot_v;

        // 5. Gate Dielectric Safety Margin and Thermal Failure Check
        let dielectric_safety_margin_v = path.gate_breakdown_voltage_v - peak_transient_voltage_v;
        let thermal_current_margin_a = clamp.second_breakdown_it2_a - i_peak;

        let is_esd_safe = dielectric_safety_margin_v > 0.25 && thermal_current_margin_a > 0.5;

        EsdReport {
            peak_current_a: i_peak,
            current_slew_rate_a_per_ns: di_dt_a_per_ns,
            resistive_drop_v,
            inductive_overshoot_v,
            peak_transient_voltage_v,
            gate_breakdown_voltage_v: path.gate_breakdown_voltage_v,
            dielectric_safety_margin_v,
            thermal_current_margin_a,
            is_esd_safe,
        }
    }
}
