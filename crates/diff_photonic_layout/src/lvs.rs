//! Optical Layout-Versus-Schematic (LVS) Engine and Pin Snapping.

use diff_photonic_core::{Coordinate2D, Result};
use serde::{Deserialize, Serialize};

/// Optical pin placed in physical layout space.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LayoutOpticalPin {
    pub component_id: String,
    pub port_name: String,
    pub position: Coordinate2D,
    pub angle_deg: f64,
    pub width_um: f64,
}

impl LayoutOpticalPin {
    pub fn new(
        component_id: impl Into<String>,
        port_name: impl Into<String>,
        x_um: f64,
        y_um: f64,
        angle_deg: f64,
        width_um: f64,
    ) -> Self {
        Self {
            component_id: component_id.into(),
            port_name: port_name.into(),
            position: Coordinate2D::new(x_um, y_um),
            angle_deg,
            width_um,
        }
    }

    pub fn canonical_id(&self) -> String {
        format!("{}.{}", self.component_id, self.port_name)
    }
}

/// Extracted optical link connecting two component pins.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct OpticalLink {
    pub pin_a: String,
    pub pin_b: String,
}

/// Optical LVS verification and topological extraction report.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct LvsReport {
    pub matched_connections: Vec<OpticalLink>,
    pub dangling_pins: Vec<String>,
    pub short_circuits: Vec<String>,
    pub width_mismatches: Vec<String>,
}

impl LvsReport {
    pub fn is_drc_clean(&self) -> bool {
        self.short_circuits.is_empty() && self.width_mismatches.is_empty()
    }
}

/// Optical LVS snapping and connectivity extractor.
pub struct OpticalLvsEngine {
    pub dist_tol_um: f64,    // Default 1.5 nm = 0.0015 um
    pub angle_tol_deg: f64,  // Default 0.01 degrees
    pub width_tol_um: f64,   // Default 10 nm = 0.01 um
}

impl Default for OpticalLvsEngine {
    fn default() -> Self {
        Self {
            dist_tol_um: 0.0015,
            angle_tol_deg: 0.01,
            width_tol_um: 0.01,
        }
    }
}

impl OpticalLvsEngine {
    pub fn new() -> Self {
        Self::default()
    }

    /// Snaps all placed pins and extracts optical connectivity graph.
    pub fn extract_connectivity(
        &self,
        pins: &[LayoutOpticalPin],
        declared_external: &[String],
    ) -> Result<LvsReport> {
        let mut report = LvsReport::default();
        let n = pins.len();

        let mut pin_connection_count = vec![0; n];
        let mut matched_pairs = Vec::new();

        for i in 0..n {
            let p1 = &pins[i];
            for j in (i + 1)..n {
                let p2 = &pins[j];

                // Do not connect pins on the exact same component
                if p1.component_id == p2.component_id {
                    continue;
                }

                // Distance check
                let dist = p1.position.distance_to(&p2.position);
                if dist > self.dist_tol_um {
                    continue;
                }

                // Anti-parallel angle check: |(angle1 - angle2) % 360 - 180| <= tol
                let diff = (p1.angle_deg - p2.angle_deg).abs() % 360.0;
                let angle_diff = if diff > 180.0 { 360.0 - diff } else { diff };
                if (angle_diff - 180.0).abs() > self.angle_tol_deg {
                    continue;
                }

                // Check waveguide width matching
                if (p1.width_um - p2.width_um).abs() > self.width_tol_um {
                    report.width_mismatches.push(format!(
                        "Width mismatch between '{}' ({:.3} um) and '{}' ({:.3} um)",
                        p1.canonical_id(),
                        p1.width_um,
                        p2.canonical_id(),
                        p2.width_um
                    ));
                }

                pin_connection_count[i] += 1;
                pin_connection_count[j] += 1;

                matched_pairs.push(OpticalLink {
                    pin_a: p1.canonical_id(),
                    pin_b: p2.canonical_id(),
                });
            }
        }

        report.matched_connections = matched_pairs;

        // Check for optical shorts and dangling pins
        for (i, p) in pins.iter().enumerate() {
            let canon = p.canonical_id();
            let count = pin_connection_count[i];

            if count > 1 {
                report.short_circuits.push(format!(
                    "Optical short circuit: Pin '{canon}' is connected to {count} separate optical ports!"
                ));
            } else if count == 0 && !declared_external.iter().any(|ext| ext == &canon) {
                report.dangling_pins.push(canon);
            }
        }

        Ok(report)
    }
}
