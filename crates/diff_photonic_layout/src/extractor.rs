//! Layout-to-Netlist Circuit Extractor.

use crate::lvs::{LayoutOpticalPin, OpticalLvsEngine};
use diff_photonic_circuit::{CircuitNetlist, ComponentInstance};
use diff_photonic_core::{PhotonicError, Result};
use std::collections::HashMap;

/// Placed optical cell definition in a physical GDSII/OASIS layout.
#[derive(Clone, Debug)]
pub struct PlacedCell {
    pub instance_id: String,
    pub cell_type: String,
    pub parameters: HashMap<String, f64>,
    pub pins: Vec<LayoutOpticalPin>,
}

impl PlacedCell {
    pub fn new(instance_id: impl Into<String>, cell_type: impl Into<String>) -> Self {
        Self {
            instance_id: instance_id.into(),
            cell_type: cell_type.into(),
            parameters: HashMap::new(),
            pins: Vec::new(),
        }
    }

    pub fn with_param(mut self, key: impl Into<String>, val: f64) -> Self {
        self.parameters.insert(key.into(), val);
        self
    }

    pub fn add_pin(&mut self, port_name: impl Into<String>, x_um: f64, y_um: f64, angle_deg: f64, width_um: f64) {
        let pin = LayoutOpticalPin::new(
            self.instance_id.clone(),
            port_name,
            x_um,
            y_um,
            angle_deg,
            width_um,
        );
        self.pins.push(pin);
    }
}

/// Extractor converting placed layout cells and optical routing into a CircuitNetlist.
pub struct LayoutExtractor {
    pub lvs_engine: OpticalLvsEngine,
}

impl Default for LayoutExtractor {
    fn default() -> Self {
        Self {
            lvs_engine: OpticalLvsEngine::new(),
        }
    }
}

impl LayoutExtractor {
    pub fn new() -> Self {
        Self::default()
    }

    /// Extracts a fully connected CircuitNetlist from placed cells and declared external pins.
    pub fn extract_circuit(
        &self,
        circuit_name: impl Into<String>,
        cells: &[PlacedCell],
        external_pins: &[(&str, &str)], // (circuit_pin_name, component_pin_canonical_name)
    ) -> Result<CircuitNetlist> {
        let mut all_pins = Vec::new();
        for c in cells {
            all_pins.extend(c.pins.clone());
        }

        let declared_ext: Vec<String> = external_pins.iter().map(|(_, canon)| canon.to_string()).collect();
        let lvs_report = self.lvs_engine.extract_connectivity(&all_pins, &declared_ext)?;

        if !lvs_report.is_drc_clean() {
            let msg = format!(
                "Optical LVS DRC failed with {} shorts and {} width mismatches: {:?}",
                lvs_report.short_circuits.len(),
                lvs_report.width_mismatches.len(),
                lvs_report.short_circuits
            );
            return Err(PhotonicError::IllegalConnection(msg));
        }

        let mut netlist = CircuitNetlist::new(circuit_name);

        // Add components
        for c in cells {
            let port_names = c.pins.iter().map(|p| p.port_name.clone()).collect();
            let mut comp = ComponentInstance::new(c.instance_id.clone(), c.cell_type.clone(), port_names);
            for (k, &v) in &c.parameters {
                comp = comp.with_param(k.clone(), v);
            }
            netlist.add_component(comp)?;
        }

        // Add snapped connections
        for link in lvs_report.matched_connections {
            netlist.connect(link.pin_a, link.pin_b)?;
        }

        // Expose external ports
        for (ext_name, maps_to) in external_pins {
            netlist.expose_port(*ext_name, *maps_to)?;
        }

        Ok(netlist)
    }
}
