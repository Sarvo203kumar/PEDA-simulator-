//! Cross-Domain Signal Registry binding HDL nets to Photonic heaters & detectors.

use diff_photonic_circuit::CircuitNetlist;
use frontend::RustIrNetlist;
use photon_eda_project::{BindingDirection, PhotonEdaProject};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Physical conversion law mapping between digital 4-state registers and optical parameters.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum ConversionModel {
    /// Thermo-optic micro-heater driven by an N-bit DAC:
    /// $V = \frac{\text{code}}{2^B - 1} V_{\text{ref}}$, $P = \frac{V^2}{R}$, $\Delta\phi = \pi \frac{P}{P_\pi}$
    ThermoOpticDac {
        dac_bits: u8,
        v_ref: f64,
        resistance_ohm: f64,
        p_pi_watts: f64,
    },
    /// Linear high-speed EO phase modulator (e.g. TFLN / Soref-Bennett):
    /// $\Delta\phi = \pi \frac{V}{V_\pi}$
    ElectroOpticModulator {
        dac_bits: u8,
        v_ref: f64,
        v_pi_v: f64,
    },
}

/// Typed binding between an electrical HDL net and a photonic/quantum port.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum SignalBinding {
    HdlToPhotonic {
        hdl_net: String,
        photonic_heater: usize,
        conversion: ConversionModel,
    },
    PhotonicToHdl {
        detector_idx: usize,
        hdl_net: String,
    },
}

/// Registry of cross-domain bindings resolved at elaboration time.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CrossDomainSignalRegistry {
    pub bindings: HashMap<String, SignalBinding>,
    pub ordered_keys: Vec<String>,
}

impl CrossDomainSignalRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn bind_hdl_to_photonic(
        &mut self,
        hdl_net: impl Into<String>,
        photonic_heater: usize,
        conversion: ConversionModel,
    ) {
        let key = hdl_net.into();
        if !self.bindings.contains_key(&key) {
            self.ordered_keys.push(key.clone());
        }
        self.bindings.insert(
            key.clone(),
            SignalBinding::HdlToPhotonic {
                hdl_net: key,
                photonic_heater,
                conversion,
            },
        );
    }

    pub fn bind_photonic_to_hdl(
        &mut self,
        detector_idx: usize,
        hdl_net: impl Into<String>,
    ) {
        let key = hdl_net.into();
        if !self.bindings.contains_key(&key) {
            self.ordered_keys.push(key.clone());
        }
        self.bindings.insert(
            key.clone(),
            SignalBinding::PhotonicToHdl {
                detector_idx,
                hdl_net: key,
            },
        );
    }

    /// Construct registry directly from a `PhotonEdaProject` manifest.
    pub fn from_project(proj: &PhotonEdaProject) -> Result<Self, String> {
        proj.validate()?;
        let mut reg = Self::new();
        for b in &proj.bridge.bindings {
            match b.direction {
                BindingDirection::HdlToPhotonic => {
                    let heater_idx = b.photonic_heater.ok_or_else(|| {
                        format!("Binding '{}' missing photonic_heater index", b.hdl_net)
                    })?;
                    let model = ConversionModel::ThermoOpticDac {
                        dac_bits: b.dac_bits.unwrap_or(proj.photonic.dac_bits),
                        v_ref: b.v_ref.unwrap_or(proj.photonic.dac_vref_v),
                        resistance_ohm: proj.photonic.heater_resistance_ohm,
                        p_pi_watts: proj.photonic.heater_p_pi_w,
                    };
                    reg.bind_hdl_to_photonic(&b.hdl_net, heater_idx, model);
                }
                BindingDirection::PhotonicToHdl => {
                    let det_idx = b.photonic_detector.ok_or_else(|| {
                        format!("Binding '{}' missing photonic_detector index", b.hdl_net)
                    })?;
                    reg.bind_photonic_to_hdl(det_idx, &b.hdl_net);
                }
            }
        }
        Ok(reg)
    }

    /// Elaboration-time check verifying that bound HDL nets exist in `RustIrNetlist` (if provided)
    /// and that heater indices fall within `num_heaters`.
    pub fn validate_elaboration(
        &self,
        hdl_netlist: Option<&RustIrNetlist>,
        photonic_circuit: Option<&CircuitNetlist>,
        max_heaters: usize,
        max_detectors: usize,
    ) -> Result<Vec<String>, String> {
        let mut resolved = Vec::new();
        for key in &self.ordered_keys {
            let binding = &self.bindings[key];
            match binding {
                SignalBinding::HdlToPhotonic {
                    hdl_net,
                    photonic_heater,
                    ..
                } => {
                    if *photonic_heater >= max_heaters {
                        return Err(format!(
                            "Photonic heater index {photonic_heater} for '{hdl_net}' exceeds max_heaters={max_heaters}"
                        ));
                    }
                    if let Some(ir) = hdl_netlist {
                        let exists = ir.nets.iter().any(|n| &n.name == hdl_net);
                        if !exists {
                            return Err(format!(
                                "HDL net '{hdl_net}' not found in elaborated netlist '{}'",
                                ir.top_name
                            ));
                        }
                    }
                    resolved.push(format!("{hdl_net} -> heater[{photonic_heater}]"));
                }
                SignalBinding::PhotonicToHdl {
                    detector_idx,
                    hdl_net,
                } => {
                    if *detector_idx >= max_detectors {
                        return Err(format!(
                            "Photonic detector index {detector_idx} for '{hdl_net}' exceeds max_detectors={max_detectors}"
                        ));
                    }
                    if let Some(ir) = hdl_netlist {
                        let exists = ir.nets.iter().any(|n| &n.name == hdl_net);
                        if !exists {
                            return Err(format!(
                                "HDL detector net '{hdl_net}' not found in elaborated netlist '{}'",
                                ir.top_name
                            ));
                        }
                    }
                    if let Some(circ) = photonic_circuit {
                        if *detector_idx >= circ.external_ports.len().max(max_detectors) {
                            return Err(format!(
                                "Detector index {detector_idx} out of bounds for circuit '{}'",
                                circ.name
                            ));
                        }
                    }
                    resolved.push(format!("detector[{detector_idx}] -> {hdl_net}"));
                }
            }
        }
        Ok(resolved)
    }

    pub fn num_heaters(&self) -> usize {
        self.bindings
            .values()
            .filter_map(|b| match b {
                SignalBinding::HdlToPhotonic { photonic_heater, .. } => Some(*photonic_heater + 1),
                _ => None,
            })
            .max()
            .unwrap_or(0)
    }

    pub fn num_detectors(&self) -> usize {
        self.bindings
            .values()
            .filter_map(|b| match b {
                SignalBinding::PhotonicToHdl { detector_idx, .. } => Some(*detector_idx + 1),
                _ => None,
            })
            .max()
            .unwrap_or(0)
    }
}
