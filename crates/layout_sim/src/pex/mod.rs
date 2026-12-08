use crate::geometry::Box2D;
use crate::database::Cell;

/// Physical technology layer parasitic parameters.
#[derive(Debug, Clone)]
pub struct LayerTech {
    pub layer_idx: usize,
    pub name: String,
    pub sheet_resistance_ohms_per_sq: f64, // e.g. 0.08 Ohm/sq for M1, 0.03 for M3
    pub thickness_nm: f64,                 // Metal thickness in nm
    pub ild_thickness_nm: f64,             // Interlayer dielectric thickness in nm
    pub relative_permittivity: f64,        // e.g. 3.9 for SiO2, 2.5 for low-k
}

impl LayerTech {
    pub fn new(
        layer_idx: usize,
        name: impl Into<String>,
        sheet_resistance: f64,
        thickness_nm: f64,
        ild_thickness_nm: f64,
        permittivity: f64,
    ) -> Self {
        Self {
            layer_idx,
            name: name.into(),
            sheet_resistance_ohms_per_sq: sheet_resistance,
            thickness_nm,
            ild_thickness_nm,
            relative_permittivity: permittivity,
        }
    }
}

/// Extracted lumped and distributed RC parasitics for a wire or polygon.
#[derive(Debug, Clone, Default)]
pub struct ExtractedWire {
    pub bbox: Box2D,
    pub resistance_ohms: f64,
    pub area_capacitance_ff: f64,
    pub fringe_capacitance_ff: f64,
    pub total_capacitance_ff: f64,
    pub rc_delay_ps: f64,
}

/// Extracted net-level parasitic profile.
#[derive(Debug, Clone, Default)]
pub struct ExtractedNetParasitics {
    pub net_name: String,
    pub total_resistance_ohms: f64,
    pub total_capacitance_ff: f64,
    pub elmore_delay_ps: f64,
    pub segments: Vec<ExtractedWire>,
}

/// Parasitic Extraction (PEX) Engine
pub struct ParasiticExtractor {
    pub dbu: f64, // e.g. 1e-9 for 1 nm
    pub tech_layers: Vec<LayerTech>,
}

impl ParasiticExtractor {
    pub fn new(dbu: f64, tech_layers: Vec<LayerTech>) -> Self {
        Self { dbu, tech_layers }
    }

    /// Extracts 3D parasitics (R, C_area, C_fringe, RC) for all wires in a cell on a target layer.
    pub fn extract_layer_parasitics(&self, cell: &Cell, tech: &LayerTech) -> Vec<ExtractedWire> {
        let mut wires = Vec::new();
        let store = match cell.layer_shapes.get(tech.layer_idx) {
            Some(s) => s,
            None => return wires,
        };

        const EPSILON_0: f64 = 8.8541878128e-12; // Vacuum permittivity (F/m)
        let eps_ox = tech.relative_permittivity * EPSILON_0;

        for b in &store.boxes.boxes {
            let width_nm = b.width().min(b.height()) as f64;
            let length_nm = b.width().max(b.height()) as f64;

            if width_nm <= 0.0 || length_nm <= 0.0 {
                continue;
            }

            // Resistance: R = R_sheet * (L / W)
            let squares = length_nm / width_nm;
            let r_ohms = tech.sheet_resistance_ohms_per_sq * squares;

            // Area Capacitance: C_area = (eps_ox / t_ox) * Area
            let area_m2 = (width_nm * self.dbu) * (length_nm * self.dbu);
            let t_ox_m = tech.ild_thickness_nm * 1e-9;
            let c_area_farads = if t_ox_m > 0.0 {
                (eps_ox / t_ox_m) * area_m2
            } else {
                0.0
            };
            let c_area_ff = c_area_farads * 1e15; // Convert to Femtofarads

            // Fringe Capacitance: C_fringe = 2 * eps_ox * (t / s + 2*pi / ln(1 + pi*s/t)) * L
            // Using standard IEEE/Berkeley empirical fringe approximation: ~0.08 fF / um per edge
            let length_um = length_nm * 1e-3;
            let c_fringe_ff = 2.0 * 0.085 * length_um;

            let total_c_ff = c_area_ff + c_fringe_ff;
            // Lumped RC Delay: 0.5 * R * C (in picoseconds)
            let rc_delay_ps = 0.5 * r_ohms * (total_c_ff * 1e-15) * 1e12;

            wires.push(ExtractedWire {
                bbox: *b,
                resistance_ohms: r_ohms,
                area_capacitance_ff: c_area_ff,
                fringe_capacitance_ff: c_fringe_ff,
                total_capacitance_ff: total_c_ff,
                rc_delay_ps,
            });
        }

        wires
    }

    /// Extracts total parasitic summary across all technology layers for a cell.
    pub fn extract_cell_summary(&self, cell: &Cell) -> ExtractedNetParasitics {
        let mut total_r = 0.0;
        let mut total_c = 0.0;
        let mut all_segments = Vec::new();

        for tech in &self.tech_layers {
            let wires = self.extract_layer_parasitics(cell, tech);
            for w in wires {
                total_r += w.resistance_ohms;
                total_c += w.total_capacitance_ff;
                all_segments.push(w);
            }
        }

        // Elmore Delay approximation across the distributed network
        let elmore_delay_ps = 0.5 * total_r * (total_c * 1e-15) * 1e12;

        ExtractedNetParasitics {
            net_name: cell.name.clone(),
            total_resistance_ohms: total_r,
            total_capacitance_ff: total_c,
            elmore_delay_ps,
            segments: all_segments,
        }
    }
}
