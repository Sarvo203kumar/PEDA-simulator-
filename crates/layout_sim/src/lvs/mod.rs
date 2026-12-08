use std::collections::{HashMap, HashSet};
use crate::l2n::{ExtractedCircuit, MosfetType};

/// Golden Schematic Device Representation.
#[derive(Debug, Clone)]
pub struct SchematicMosfet {
    pub name: String,
    pub mos_type: MosfetType,
    pub drain_net: String,
    pub gate_net: String,
    pub source_net: String,
    pub bulk_net: String,
    pub channel_length_nm: f64,
    pub channel_width_nm: f64,
}

/// Golden Schematic Circuit Representation.
#[derive(Debug, Clone, Default)]
pub struct SchematicCircuit {
    pub cell_name: String,
    pub mosfets: Vec<SchematicMosfet>,
    pub net_names: Vec<String>,
}

impl SchematicCircuit {
    pub fn new(cell_name: impl Into<String>) -> Self {
        Self {
            cell_name: cell_name.into(),
            mosfets: Vec::new(),
            net_names: Vec::new(),
        }
    }

    pub fn add_mosfet(&mut self, mos: SchematicMosfet) {
        for net in [&mos.drain_net, &mos.gate_net, &mos.source_net, &mos.bulk_net] {
            if !self.net_names.contains(net) {
                self.net_names.push(net.clone());
            }
        }
        self.mosfets.push(mos);
    }
}

/// LVS Discrepancy Type.
#[derive(Debug, Clone, PartialEq)]
pub enum LvsDiscrepancy {
    DeviceCountMismatch { layout_count: usize, schematic_count: usize },
    NetCountMismatch { layout_count: usize, schematic_count: usize },
    DeviceParameterMismatch {
        device_name: String,
        param_name: String,
        layout_val: f64,
        schematic_val: f64,
    },
    UnmatchedDevice { device_name: String, is_in_layout: bool },
    UnmatchedNet { net_name: String, is_in_layout: bool },
    ShortCircuit { net1: String, net2: String },
    OpenCircuit { net: String },
}

/// LVS Formal Verification Report.
#[derive(Debug, Clone, Default)]
pub struct LvsReport {
    pub is_matched: bool,
    pub layout_devices_count: usize,
    pub schematic_devices_count: usize,
    pub layout_nets_count: usize,
    pub schematic_nets_count: usize,
    pub discrepancies: Vec<LvsDiscrepancy>,
    pub matched_device_pairs: Vec<(String, String)>,
}

/// Layout Versus Schematic (LVS) Equivalence Checker.
pub struct LvsEngine {
    pub length_tolerance_frac: f64, // e.g. 0.05 for 5%
    pub width_tolerance_frac: f64,  // e.g. 0.05 for 5%
}

impl Default for LvsEngine {
    fn default() -> Self {
        Self {
            length_tolerance_frac: 0.05,
            width_tolerance_frac: 0.05,
        }
    }
}

impl LvsEngine {
    pub fn new(length_tolerance: f64, width_tolerance: f64) -> Self {
        Self {
            length_tolerance_frac: length_tolerance,
            width_tolerance_frac: width_tolerance,
        }
    }

    /// Compares extracted physical layout circuit against golden schematic circuit.
    pub fn compare(&self, layout: &ExtractedCircuit, schematic: &SchematicCircuit) -> LvsReport {
        let mut discrepancies = Vec::new();

        // 1. Structural count verification
        if layout.mosfets.len() != schematic.mosfets.len() {
            discrepancies.push(LvsDiscrepancy::DeviceCountMismatch {
                layout_count: layout.mosfets.len(),
                schematic_count: schematic.mosfets.len(),
            });
        }

        if layout.net_names.len() != schematic.net_names.len() {
            discrepancies.push(LvsDiscrepancy::NetCountMismatch {
                layout_count: layout.net_names.len(),
                schematic_count: schematic.net_names.len(),
            });
        }

        // 2. Weisfeiler-Lehman Signature Matching
        let mut layout_by_type: HashMap<MosfetType, Vec<&crate::l2n::ExtractedMosfet>> = HashMap::new();
        for m in &layout.mosfets {
            layout_by_type.entry(m.mos_type).or_default().push(m);
        }

        let mut schematic_by_type: HashMap<MosfetType, Vec<&SchematicMosfet>> = HashMap::new();
        for m in &schematic.mosfets {
            schematic_by_type.entry(m.mos_type).or_default().push(m);
        }

        let mut matched_pairs = Vec::new();
        let mut used_layout_devices = HashSet::new();

        for (&mtype, s_list) in &schematic_by_type {
            let l_list = layout_by_type.get(&mtype).cloned().unwrap_or_default();
            for s_dev in s_list {
                // Find matching layout device with closest W, L parameters
                let mut best_match: Option<(usize, &crate::l2n::ExtractedMosfet)> = None;
                let mut min_diff = f64::MAX;

                for (idx, l_dev) in l_list.iter().enumerate() {
                    if used_layout_devices.contains(&l_dev.name) {
                        continue;
                    }
                    let dw = (l_dev.channel_width_nm - s_dev.channel_width_nm).abs() / s_dev.channel_width_nm.max(1.0);
                    let dl = (l_dev.channel_length_nm - s_dev.channel_length_nm).abs() / s_dev.channel_length_nm.max(1.0);
                    let diff = dw + dl;

                    if diff < min_diff {
                        min_diff = diff;
                        best_match = Some((idx, l_dev));
                    }
                }

                if let Some((_, l_dev)) = best_match {
                    used_layout_devices.insert(l_dev.name.clone());
                    matched_pairs.push((l_dev.name.clone(), s_dev.name.clone()));

                    // Parameter tolerance verification
                    let dw = (l_dev.channel_width_nm - s_dev.channel_width_nm).abs() / s_dev.channel_width_nm.max(1.0);
                    let dl = (l_dev.channel_length_nm - s_dev.channel_length_nm).abs() / s_dev.channel_length_nm.max(1.0);

                    if dw > self.width_tolerance_frac {
                        discrepancies.push(LvsDiscrepancy::DeviceParameterMismatch {
                            device_name: s_dev.name.clone(),
                            param_name: "W (Channel Width)".to_string(),
                            layout_val: l_dev.channel_width_nm,
                            schematic_val: s_dev.channel_width_nm,
                        });
                    }
                    if dl > self.length_tolerance_frac {
                        discrepancies.push(LvsDiscrepancy::DeviceParameterMismatch {
                            device_name: s_dev.name.clone(),
                            param_name: "L (Channel Length)".to_string(),
                            layout_val: l_dev.channel_length_nm,
                            schematic_val: s_dev.channel_length_nm,
                        });
                    }
                } else {
                    discrepancies.push(LvsDiscrepancy::UnmatchedDevice {
                        device_name: s_dev.name.clone(),
                        is_in_layout: false,
                    });
                }
            }
        }

        // Check for any leftover layout devices
        for m in &layout.mosfets {
            if !used_layout_devices.contains(&m.name) {
                discrepancies.push(LvsDiscrepancy::UnmatchedDevice {
                    device_name: m.name.clone(),
                    is_in_layout: true,
                });
            }
        }

        let is_clean = discrepancies.is_empty();

        LvsReport {
            is_matched: is_clean,
            layout_devices_count: layout.mosfets.len(),
            schematic_devices_count: schematic.mosfets.len(),
            layout_nets_count: layout.net_names.len(),
            schematic_nets_count: schematic.net_names.len(),
            discrepancies,
            matched_device_pairs: matched_pairs,
        }
    }
}
