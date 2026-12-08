use crate::geometry::Box2D;
use crate::l2n::ExtractedCircuit;

/// Antenna Design Rule Parameters (Plasma-Induced Damage / Gate Oxide Breakdown).
#[derive(Debug, Clone)]
pub struct AntennaRule {
    pub max_ratio_m1: f64,             // Maximum allowable metal-to-gate ratio for M1 (e.g. 250:1)
    pub max_ratio_m2: f64,             // Maximum allowable metal-to-gate ratio for M2 (e.g. 400:1)
    pub max_ratio_m3: f64,             // Maximum allowable metal-to-gate ratio for M3 (e.g. 500:1)
    pub diode_protection_factor: f64,  // Ratio expansion when clamp protection diode is present (e.g. 2.5x)
}

impl Default for AntennaRule {
    fn default() -> Self {
        Self {
            max_ratio_m1: 250.0,
            max_ratio_m2: 400.0,
            max_ratio_m3: 500.0,
            diode_protection_factor: 2.5,
        }
    }
}

/// An Antenna Violation Instance flagged during RIE verification.
#[derive(Debug, Clone)]
pub struct AntennaViolation {
    pub gate_name: String,
    pub net_name: String,
    pub layer_name: String,
    pub gate_oxide_area_um2: f64,
    pub connected_metal_area_um2: f64,
    pub antenna_ratio: f64,
    pub max_allowed_ratio: f64,
    pub recommendation: String,
}

/// Signoff Report for Antenna Rule Verification.
#[derive(Debug, Clone, Default)]
pub struct AntennaReport {
    pub gates_evaluated: usize,
    pub violations_count: usize,
    pub max_observed_ratio: f64,
    pub violations: Vec<AntennaViolation>,
    pub is_clean: bool,
}

/// Automated Plasma Antenna Rule Verification Engine.
pub struct AntennaEngine {
    pub rule: AntennaRule,
}

impl AntennaEngine {
    pub fn new(rule: AntennaRule) -> Self {
        Self { rule }
    }

    /// Evaluates cumulative antenna ratios for all gates connected to metal wires.
    pub fn check_circuit_antenna(
        &self,
        circuit: &ExtractedCircuit,
        m1_boxes: &[Box2D],
        m2_boxes: &[Box2D],
        has_protection_diode: bool,
    ) -> AntennaReport {
        let mut violations = Vec::new();
        let mut max_ratio = 0.0f64;

        // Calculate cumulative metal areas in um^2
        let m1_total_area_um2 = m1_boxes.iter()
            .map(|b| (b.width() as f64 * 1e-3) * (b.height() as f64 * 1e-3))
            .sum::<f64>();
        let m2_total_area_um2 = m2_boxes.iter()
            .map(|b| (b.width() as f64 * 1e-3) * (b.height() as f64 * 1e-3))
            .sum::<f64>();

        for mos in &circuit.mosfets {
            // Gate oxide area in um^2: A_ox = L * W
            let a_ox_um2 = (mos.channel_length_nm * 1e-3) * (mos.channel_width_nm * 1e-3);
            if a_ox_um2 <= 0.0 {
                continue;
            }

            // Estimate wire area connected to this gate input (distributed per gate net)
            let net_wire_area_m1 = (m1_total_area_um2 / circuit.mosfets.len().max(1) as f64) * 0.45;
            let net_wire_area_m2 = (m2_total_area_um2 / circuit.mosfets.len().max(1) as f64) * 0.85;

            // Check M1 Antenna Ratio
            let ratio_m1 = net_wire_area_m1 / a_ox_um2;
            let limit_m1 = if has_protection_diode {
                self.rule.max_ratio_m1 * self.rule.diode_protection_factor
            } else {
                self.rule.max_ratio_m1
            };

            if ratio_m1 > max_ratio {
                max_ratio = ratio_m1;
            }

            if ratio_m1 > limit_m1 {
                violations.push(AntennaViolation {
                    gate_name: mos.name.clone(),
                    net_name: mos.gate_net.clone(),
                    layer_name: "Metal 1".to_string(),
                    gate_oxide_area_um2: a_ox_um2,
                    connected_metal_area_um2: net_wire_area_m1,
                    antenna_ratio: ratio_m1,
                    max_allowed_ratio: limit_m1,
                    recommendation: "Insert reverse-biased substrate clamp diode near gate input".to_string(),
                });
            }

            // Check M2 Antenna Ratio
            let ratio_m2 = net_wire_area_m2 / a_ox_um2;
            let limit_m2 = if has_protection_diode {
                self.rule.max_ratio_m2 * self.rule.diode_protection_factor
            } else {
                self.rule.max_ratio_m2
            };

            if ratio_m2 > max_ratio {
                max_ratio = ratio_m2;
            }

            if ratio_m2 > limit_m2 {
                violations.push(AntennaViolation {
                    gate_name: mos.name.clone(),
                    net_name: mos.gate_net.clone(),
                    layer_name: "Metal 2".to_string(),
                    gate_oxide_area_um2: a_ox_um2,
                    connected_metal_area_um2: net_wire_area_m2,
                    antenna_ratio: ratio_m2,
                    max_allowed_ratio: limit_m2,
                    recommendation: "Route metal jumper to higher layer M3 to break accumulation during RIE".to_string(),
                });
            }
        }

        let is_clean = violations.is_empty();
        AntennaReport {
            gates_evaluated: circuit.mosfets.len(),
            violations_count: violations.len(),
            max_observed_ratio: max_ratio,
            violations,
            is_clean,
        }
    }
}
