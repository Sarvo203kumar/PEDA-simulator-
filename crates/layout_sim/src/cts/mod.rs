use crate::geometry::{Point, Box2D};
use crate::simulator::semiconductor::Grid2D;

/// A Synchronous Clock Sink (Flip-Flop or Register Clock Pin).
#[derive(Debug, Clone)]
pub struct ClockSink {
    pub name: String,
    pub coord: Point,
    pub load_capacitance_ff: f64, // Input gate pin capacitance in femto-Farads
}

impl ClockSink {
    pub fn new(name: impl Into<String>, x: i64, y: i64, load_ff: f64) -> Self {
        Self {
            name: name.into(),
            coord: Point::new(x, y),
            load_capacitance_ff: load_ff,
        }
    }
}

/// Clock Tree Configuration & Technology Parameters.
#[derive(Debug, Clone)]
pub struct ClockTreeConfig {
    pub wire_width_dbu: i64,                    // Clock trunk wire width in DBU (e.g. 400 nm)
    pub buffer_intrinsic_delay_ps: f64,         // Inverter buffer base delay (e.g. 12.0 ps)
    pub buffer_output_resistance_ohms: f64,     // Driver drive resistance (e.g. 75.0 Ohms)
    pub wire_sheet_resistance_ohms: f64,        // Sheet resistance per square (e.g. 0.045 Ohms/sq)
    pub wire_unit_capacitance_ff_um: f64,       // Interconnect capacitance per um (e.g. 0.22 fF/um)
    pub thermal_jitter_coeff_ps_per_deg: f64,   // Thermal skew sensitivity (e.g. 0.08 ps/°C)
}

impl Default for ClockTreeConfig {
    fn default() -> Self {
        Self {
            wire_width_dbu: 400,
            buffer_intrinsic_delay_ps: 12.0,
            buffer_output_resistance_ohms: 75.0,
            wire_sheet_resistance_ohms: 0.045,
            wire_unit_capacitance_ff_um: 0.22,
            thermal_jitter_coeff_ps_per_deg: 0.08,
        }
    }
}

/// Signoff Report for Synthesized Clock Distribution Tree.
#[derive(Debug, Clone, Default)]
pub struct ClockTreeReport {
    pub total_sinks: usize,
    pub tree_levels: usize,
    pub total_wire_length_um: f64,
    pub min_latency_ps: f64,
    pub max_latency_ps: f64,
    pub clock_skew_ps: f64,
    pub thermal_jitter_ps: f64,
    pub sink_delays_ps: Vec<(String, f64)>,
}

/// Balanced H-Tree Clock Tree Synthesis (CTS) Engine.
pub struct ClockTreeEngine {
    pub config: ClockTreeConfig,
}

impl ClockTreeEngine {
    pub fn new(config: ClockTreeConfig) -> Self {
        Self { config }
    }

    /// Recursively generates an H-Tree topology covering all sink coordinates and computes delays.
    pub fn synthesize_h_tree(
        &self,
        sinks: &[ClockSink],
        die_bbox: &Box2D,
        thermal_grid: Option<&Grid2D<f64>>,
    ) -> (Vec<Box2D>, ClockTreeReport) {
        if sinks.is_empty() {
            return (Vec::new(), ClockTreeReport::default());
        }

        let mut wires = Vec::new();
        let root = Point::new(
            (die_bbox.min.x + die_bbox.max.x) / 2,
            (die_bbox.min.y + die_bbox.max.y) / 2,
        );

        let mut total_wire_length_dbu = 0i64;
        let mut sink_delays = Vec::new();

        // 1. Build H-Tree spine segments
        let w_half = die_bbox.width() / 4;
        let h_half = die_bbox.height() / 4;
        let half_wire = self.config.wire_width_dbu / 2;

        // Level 1: Central Horizontal Trunk
        let trunk_x1 = root.x - w_half;
        let trunk_x2 = root.x + w_half;
        wires.push(Box2D::from_coords(trunk_x1, root.y - half_wire, trunk_x2, root.y + half_wire));
        total_wire_length_dbu += trunk_x2 - trunk_x1;

        // Level 2: Left and Right Vertical Trunks
        for &cx in &[trunk_x1, trunk_x2] {
            let ty1 = root.y - h_half;
            let ty2 = root.y + h_half;
            wires.push(Box2D::from_coords(cx - half_wire, ty1, cx + half_wire, ty2));
            total_wire_length_dbu += ty2 - ty1;

            // Level 3: Leaf horizontal branches
            let w_quarter = w_half / 2;
            for &cy in &[ty1, ty2] {
                wires.push(Box2D::from_coords(cx - w_quarter, cy - half_wire, cx + w_quarter, cy + half_wire));
                total_wire_length_dbu += 2 * w_quarter;
            }
        }

        // 2. Evaluate Propagation Delay and Thermal Jitter to Each Sink
        let mut min_delay = f64::MAX;
        let mut max_delay = f64::MIN;

        let wire_w_um = self.config.wire_width_dbu as f64 * 1e-3;
        let r_per_um = self.config.wire_sheet_resistance_ohms / wire_w_um.max(0.1);
        let c_per_um = self.config.wire_unit_capacitance_ff_um;

        let delta_t_max = if let Some(tg) = thermal_grid {
            let t_min = tg.data.iter().copied().fold(100.0f64, f64::min);
            let t_max = tg.data.iter().copied().fold(25.0f64, f64::max);
            (t_max - t_min).max(0.0)
        } else {
            0.0
        };

        for sink in sinks {
            // Manhattan wire distance from clock root
            let dist_dbu = (sink.coord.x - root.x).abs() + (sink.coord.y - root.y).abs();
            let dist_um = dist_dbu as f64 * 1e-3;

            // Distributed RC Elmore Delay: t = R_buf * C_total + 0.5 * R_wire * C_wire
            let r_wire = r_per_um * dist_um;
            let c_wire = c_per_um * dist_um;
            let c_load = sink.load_capacitance_ff;
            let elmore_delay_ps = self.config.buffer_intrinsic_delay_ps * 3.0 // 3 buffer stages in H-Tree
                + (self.config.buffer_output_resistance_ohms * (c_wire + c_load)) * 1e-3
                + (0.5 * r_wire * c_wire) * 1e-3;

            // Thermal skew perturbation depending on sink spatial position
            let local_thermal_penalty = if let Some(tg) = thermal_grid {
                let gx = ((sink.coord.x - die_bbox.min.x) as f64 / die_bbox.width() as f64 * tg.width as f64) as usize;
                let gy = ((sink.coord.y - die_bbox.min.y) as f64 / die_bbox.height() as f64 * tg.height as f64) as usize;
                let t_local = *tg.get(gx.min(tg.width - 1), gy.min(tg.height - 1));
                (t_local - 25.0).max(0.0) * self.config.thermal_jitter_coeff_ps_per_deg
            } else {
                0.0
            };

            let total_sink_delay = elmore_delay_ps + local_thermal_penalty;

            if total_sink_delay < min_delay {
                min_delay = total_sink_delay;
            }
            if total_sink_delay > max_delay {
                max_delay = total_sink_delay;
            }

            sink_delays.push((sink.name.clone(), total_sink_delay));
        }

        let total_wire_length_um = total_wire_length_dbu as f64 * 1e-3;
        let clock_skew_ps = (max_delay - min_delay).max(0.0);
        let thermal_jitter_ps = delta_t_max * self.config.thermal_jitter_coeff_ps_per_deg;

        let report = ClockTreeReport {
            total_sinks: sinks.len(),
            tree_levels: 3,
            total_wire_length_um,
            min_latency_ps: min_delay,
            max_latency_ps: max_delay,
            clock_skew_ps,
            thermal_jitter_ps,
            sink_delays_ps: sink_delays,
        };

        (wires, report)
    }
}
