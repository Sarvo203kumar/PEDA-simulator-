//! 4-Mode Clements QPU Physical Layout Synthesizer.
//!
//! Synthesizes the physical GDSII mask layout of the 4-mode reconfigurable
//! Clements unitary quantum processor (6 MZI cells, 12 thermo-optic phase shifters,
//! 24 wirebonding pads, and routing inter-layer waveguides).

use crate::cells::MziClementsCell;
use crate::gds_stream::GdsStreamWriter;
use crate::pdk_spec::PhotonicPdk;
use diff_photonic_layout::PlacedCell;
use diff_photonic_quantum::clements::ClementsMesh;

pub struct QpuMeshLayoutSynthesizer {
    pub pdk: PhotonicPdk,
    pub mode_pitch_um: f64,
    pub layer_spacing_um: f64,
}

impl QpuMeshLayoutSynthesizer {
    pub fn new(pdk: PhotonicPdk) -> Self {
        Self {
            pdk,
            mode_pitch_um: 30.0,       // 30 um mode pitch
            layer_spacing_um: 20.0,    // 20 um between consecutive Clements layers
        }
    }

    /// Synthesizes the complete physical GDSII mask and placed layout cells for the QPU mesh.
    pub fn synthesize(
        &self,
        mesh: &ClementsMesh,
        struct_name: &str,
    ) -> (GdsStreamWriter, Vec<PlacedCell>, Vec<(&'static str, String)>) {
        let mut gds = GdsStreamWriter::new("CLEMENTS_QPU_LIB");
        gds.start_structure(struct_name);

        let mzi = MziClementsCell::default();
        let mzi_len = mzi.total_length_um();

        let mut placed_cells = Vec::new();
        let mut ext_pins = Vec::new();

        // Standard 4-mode Clements rectangular placement schedule:
        // - Layer 0 at X = 0: Cell 0 on modes (0,1), Cell 1 on modes (2,3)
        // - Layer 1 at X = mzi_len + spacing: Cell 2 on modes (1,2)
        // - Layer 2 at X = 2*(mzi_len + spacing): Cell 3 on modes (0,1), Cell 4 on modes (2,3)
        // - Layer 3 at X = 3*(mzi_len + spacing): Cell 5 on modes (1,2)
        let schedule: [(usize, usize, usize); 6] = [
            (0, 0, 1), // Cell 0: Layer 0, modes (0,1)
            (0, 2, 3), // Cell 1: Layer 0, modes (2,3)
            (1, 1, 2), // Cell 2: Layer 1, modes (1,2)
            (2, 0, 1), // Cell 3: Layer 2, modes (0,1)
            (2, 2, 3), // Cell 4: Layer 2, modes (2,3)
            (3, 1, 2), // Cell 5: Layer 3, modes (1,2)
        ];

        for (idx, &(layer_idx, mode_a, mode_b)) in schedule.iter().enumerate() {
            if idx >= mesh.cells.len() {
                break;
            }

            let origin_x = layer_idx as f64 * (mzi_len + self.layer_spacing_um);
            let y_center = (mode_a as f64 + mode_b as f64) * 0.5 * self.mode_pitch_um;

            // Draw physical GDSII layout
            mzi.draw(&mut gds, &self.pdk, origin_x, y_center);

            // Construct PlacedCell for LVS extraction
            let inst_id = format!("mzi_{idx}");
            let placed = mzi.to_placed_cell(&inst_id, origin_x, y_center);
            placed_cells.push(placed);
        }

        // Declare external chip input/output pins
        ext_pins.push(("opt_in_0", "mzi_0.in0".to_string()));
        ext_pins.push(("opt_in_1", "mzi_0.in1".to_string()));
        ext_pins.push(("opt_in_2", "mzi_1.in0".to_string()));
        ext_pins.push(("opt_in_3", "mzi_1.in1".to_string()));

        ext_pins.push(("opt_out_0", "mzi_3.out0".to_string()));
        ext_pins.push(("opt_out_1", "mzi_5.out0".to_string()));
        ext_pins.push(("opt_out_2", "mzi_5.out1".to_string()));
        ext_pins.push(("opt_out_3", "mzi_4.out1".to_string()));

        gds.end_structure();
        (gds, placed_cells, ext_pins)
    }
}
