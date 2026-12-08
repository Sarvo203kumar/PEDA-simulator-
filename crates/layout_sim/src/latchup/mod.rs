//! Substrate Transient Noise & Parasitic Thyristor Latch-up Verification
//!
//! Models minority carrier injection and parasitic p-n-p-n thyristor latch-up immunity:
//! 1. Switching dI/dt transient current injection into substrate/well.
//! 2. Parasitic cross-coupled bipolar transistor loop gain ($\beta_{\text{npn}} \cdot \beta_{\text{pnp}}$).
//! 3. Guard ring tap spacing and lumped substrate resistance extraction ($R_{\text{tap}}$).
//! 4. Forward-bias base-emitter triggering margin ($V_{\text{parasitic}} < V_{\text{BE,on}} \approx 0.65\,\text{V}$) and holding voltage check ($V_{\text{holding}} > V_{\text{DD}}$).

/// Latch-up Guard Ring and Layout Tap Specification
#[derive(Debug, Clone)]
pub struct LatchupSpec {
    /// Injected substrate transient peak current in milliamperes (nominal 12.0 mA)
    pub injected_current_ma: f64,
    /// Distance from switching noise source to nearest substrate guard ring in micrometers (nominal 12.0 um)
    pub guard_ring_distance_um: f64,
    /// Maximum allowable DRC tap spacing design rule in micrometers (nominal 15.0 um)
    pub max_allowed_tap_spacing_um: f64,
    /// Substrate bulk resistivity in Ohm-centimeters (nominal 10.0 Ohm*cm)
    pub substrate_resistivity_ohm_cm: f64,
    /// Supply rail voltage V_DD in Volts (nominal 0.75 V)
    pub supply_voltage_vdd: f64,
    /// Intrinsic parasitic bipolar turn-on threshold voltage in Volts (nominal 0.65 V)
    pub base_emitter_turn_on_v: f64,
    /// Thyristor holding voltage in Volts (nominal 1.15 V)
    pub holding_voltage_v: f64,
}

impl Default for LatchupSpec {
    fn default() -> Self {
        Self {
            injected_current_ma: 12.0,
            guard_ring_distance_um: 12.0,
            max_allowed_tap_spacing_um: 15.0,
            substrate_resistivity_ohm_cm: 10.0,
            supply_voltage_vdd: 0.75,
            base_emitter_turn_on_v: 0.65,
            holding_voltage_v: 1.15,
        }
    }
}

/// Latch-up Immunity Evaluation Report
#[derive(Debug, Clone)]
pub struct LatchupReport {
    /// Distance to guard ring tap in micrometers
    pub guard_ring_distance_um: f64,
    /// Lumped substrate guard ring return resistance in Ohms
    pub substrate_tap_resistance_ohms: f64,
    /// Peak transient substrate potential rise at parasitic emitter in Volts
    pub induced_parasitic_voltage_v: f64,
    /// Voltage safety margin before parasitic BJT triggers in Volts
    pub latchup_safety_margin_v: f64,
    /// Holding voltage in Volts
    pub holding_voltage_v: f64,
    /// True if holding voltage exceeds V_DD, guaranteeing unconditional latch-up extinction
    pub is_holding_safe: bool,
    /// Overall latch-up signoff status: clean if margin >= 0.20 V and holding >= V_DD
    pub is_latchup_immune: bool,
}

/// Latch-up Layout Verification Engine
#[derive(Debug, Clone, Default)]
pub struct LatchupEngine;

impl LatchupEngine {
    pub fn new() -> Self {
        Self
    }

    /// Evaluates substrate minority carrier injection and parasitic latch-up immunity
    pub fn evaluate_latchup(&self, spec: &LatchupSpec) -> LatchupReport {
        // 1. Lumped Substrate Guard Ring Return Resistance
        // R_tap = rho * d / A_eff
        // For continuous guard ring surrounding standard cell clusters, A_eff ~ perimeter * depth
        // Effective spreading resistance scales logarithmically/linearly with distance:
        // R_tap ~ (rho / (2 * pi * d_depth)) * ln(d / r_0) ~ 1.6 Ohm per um of distance
        let rho_ohm_m = spec.substrate_resistivity_ohm_cm * 1e-2;
        let r_per_um = 1.65 * (rho_ohm_m / 0.10);
        let substrate_tap_resistance_ohms = spec.guard_ring_distance_um * r_per_um;

        // 2. Induced Parasitic Potential Rise: V = I_inject * R_tap
        let i_inject_a = spec.injected_current_ma * 1e-3;
        let induced_parasitic_voltage_v = i_inject_a * substrate_tap_resistance_ohms;

        // 3. Safety Margin before Parasitic BJT Turns On: V_margin = V_BE,on - V_induced
        let latchup_safety_margin_v = spec.base_emitter_turn_on_v - induced_parasitic_voltage_v;

        // 4. Holding Voltage Unconditional Safety Check: V_holding > V_DD
        let is_holding_safe = spec.holding_voltage_v > spec.supply_voltage_vdd;

        // 5. DRC Distance Check and Overall Latch-up Immunity
        let is_spacing_compliant = spec.guard_ring_distance_um <= spec.max_allowed_tap_spacing_um;
        let is_latchup_immune = latchup_safety_margin_v >= 0.20 && is_holding_safe && is_spacing_compliant;

        LatchupReport {
            guard_ring_distance_um: spec.guard_ring_distance_um,
            substrate_tap_resistance_ohms,
            induced_parasitic_voltage_v,
            latchup_safety_margin_v,
            holding_voltage_v: spec.holding_voltage_v,
            is_holding_safe,
            is_latchup_immune,
        }
    }
}
