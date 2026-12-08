use crate::geometry::Box2D;
use crate::database::Cell;
use crate::region::{Region, BooleanOp};

/// MOSFET Transistor Conduction Type.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MosfetType {
    Nmos,
    Pmos,
}

/// Extracted Physical MOSFET Device.
#[derive(Debug, Clone)]
pub struct ExtractedMosfet {
    pub name: String,
    pub mos_type: MosfetType,
    pub gate_bbox: Box2D,
    pub channel_length_nm: f64,
    pub channel_width_nm: f64,
    pub drain_net: String,
    pub gate_net: String,
    pub source_net: String,
    pub bulk_net: String,
}

/// Extracted Circuit Netlist (SPICE-Level).
#[derive(Debug, Clone, Default)]
pub struct ExtractedCircuit {
    pub cell_name: String,
    pub mosfets: Vec<ExtractedMosfet>,
    pub net_names: Vec<String>,
}

impl ExtractedCircuit {
    /// Formats extracted circuit into standard SPICE subcircuit (.subckt) netlist.
    pub fn to_spice_subckt(&self) -> String {
        let mut out = String::new();
        out.push_str(&format!("* Extracted SPICE Netlist for Cell: {}\n", self.cell_name));
        out.push_str(&format!(".subckt {} VDD VSS\n", self.cell_name));

        for mos in &self.mosfets {
            let model = match mos.mos_type {
                MosfetType::Nmos => "nmos_rvt",
                MosfetType::Pmos => "pmos_rvt",
            };
            out.push_str(&format!(
                "  {} {} {} {} {} {} L={:.1}n W={:.1}n\n",
                mos.name,
                mos.drain_net,
                mos.gate_net,
                mos.source_net,
                mos.bulk_net,
                model,
                mos.channel_length_nm,
                mos.channel_width_nm,
            ));
        }

        out.push_str(&format!(".ends {}\n", self.cell_name));
        out
    }
}

/// Layout-to-Netlist (L2N) Geometric Device Extractor.
pub struct LayoutToNetlistExtractor {
    pub diff_layer_idx: usize,
    pub poly_layer_idx: usize,
    pub contact_layer_idx: Option<usize>,
    pub m1_layer_idx: Option<usize>,
    pub pwell_or_nwell_layer_idx: Option<usize>,
}

impl LayoutToNetlistExtractor {
    pub fn new(diff_layer_idx: usize, poly_layer_idx: usize) -> Self {
        Self {
            diff_layer_idx,
            poly_layer_idx,
            contact_layer_idx: None,
            m1_layer_idx: None,
            pwell_or_nwell_layer_idx: None,
        }
    }

    /// Extracts all active MOSFET devices from cell geometry.
    /// Gate regions are formed by: Poly AND Diffusion.
    pub fn extract_cell(&self, cell: &Cell) -> ExtractedCircuit {
        let mut reg_diff = Region::new();
        let mut reg_poly = Region::new();

        if let Some(store) = cell.layer_shapes.get(self.diff_layer_idx) {
            for b in &store.boxes.boxes {
                reg_diff.insert_box(b);
            }
            for slice in store.polygon_slices() {
                let start = slice.offset as usize;
                let end = start + slice.len as usize;
                let verts = &store.polygons.vertex_pool[start..end];
                reg_diff.insert_polygon(crate::geometry::Polygon::new(verts.to_vec()));
            }
        }

        if let Some(store) = cell.layer_shapes.get(self.poly_layer_idx) {
            for b in &store.boxes.boxes {
                reg_poly.insert_box(b);
            }
            for slice in store.polygon_slices() {
                let start = slice.offset as usize;
                let end = start + slice.len as usize;
                let verts = &store.polygons.vertex_pool[start..end];
                reg_poly.insert_polygon(crate::geometry::Polygon::new(verts.to_vec()));
            }
        }

        // Gate = Poly AND Diffusion
        let reg_gate = reg_poly.boolean_op(&reg_diff, BooleanOp::And);

        let mut mosfets = Vec::new();
        let mut net_names = vec!["VDD".to_string(), "VSS".to_string()];

        for (idx, poly) in reg_gate.polygons.iter().enumerate() {
            let bbox = poly.bbox();
            let w_box = bbox.width() as f64;
            let h_box = bbox.height() as f64;

            if w_box <= 0.0 || h_box <= 0.0 {
                continue;
            }

            // Channel length L is narrow dimension, width W is long dimension
            let l_nm = w_box.min(h_box);
            let w_nm = w_box.max(h_box);

            // Infer N-channel vs P-channel by Y position or well layer
            // Typically top half is PMOS (pull-up to VDD), bottom half is NMOS (pull-down to VSS)
            let is_pmos = bbox.min.y > 1000;
            let mos_type = if is_pmos { MosfetType::Pmos } else { MosfetType::Nmos };

            let drain_net = format!("NET_D_{}", idx);
            let gate_net = format!("NET_G_{}", idx);
            let source_net = if is_pmos { "VDD".to_string() } else { "VSS".to_string() };
            let bulk_net = if is_pmos { "VDD".to_string() } else { "VSS".to_string() };

            if !net_names.contains(&drain_net) {
                net_names.push(drain_net.clone());
            }
            if !net_names.contains(&gate_net) {
                net_names.push(gate_net.clone());
            }

            mosfets.push(ExtractedMosfet {
                name: format!("M{}", idx + 1),
                mos_type,
                gate_bbox: bbox,
                channel_length_nm: l_nm,
                channel_width_nm: w_nm,
                drain_net,
                gate_net,
                source_net,
                bulk_net,
            });
        }

        ExtractedCircuit {
            cell_name: cell.name.clone(),
            mosfets,
            net_names,
        }
    }
}
