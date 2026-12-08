//! Full `layout_sim` Multiphysics Coupling (Thermal + IR-Drop + PEX + LVS + DRC)
//!
//! Bridges active heater powers and CMOS driver geometry into `layout_sim`'s physical
//! solvers (`ThermalSimulator`, `IrDropSimulator`, `ParasiticExtractor`,
//! `LayoutToNetlistExtractor`, `LvsEngine`, `DrcEngine`), feeding steady-state
//! $\Delta T(x, y)$ thermo-optic phase drift back into `ElectroPhotonicBridge`.

use layout_sim::simulator::semiconductor::Grid2D;
use layout_sim::{
    Box2D, Cell, DrcEngine, DrcRule, ExtractedCircuit, IrDropSimulator, LayerTech, Layout,
    LayoutToNetlistExtractor, LvsEngine, MosfetType, ParasiticExtractor, SchematicCircuit,
    SchematicMosfet, ThermalSimulator,
};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PhysicalMultiphysicsConfig {
    pub grid_width: usize,
    pub grid_height: usize,
    pub heater_length_m: f64,
    pub silicon_dn_dt: f64,
    pub ambient_temp_c: f64,
    pub nominal_vdd_v: f64,
}

impl Default for PhysicalMultiphysicsConfig {
    fn default() -> Self {
        Self {
            grid_width: 16,
            grid_height: 16,
            heater_length_m: 120.0e-6,
            silicon_dn_dt: 1.86e-4,
            ambient_temp_c: 25.0,
            nominal_vdd_v: 5.0,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PhysicalMultiphysicsReport {
    pub num_cells: usize,
    pub peak_temp_c: f64,
    pub mean_temp_c: f64,
    pub max_thermal_stress_mpa: f64,
    pub per_cell_temp_c: Vec<f64>,
    pub per_cell_phase_drift_rad: Vec<f64>,
    pub max_ir_drop_mv: f64,
    pub min_rail_voltage_v: f64,
    pub em_violations_count: usize,
    pub pex_total_resistance_ohms: f64,
    pub pex_total_capacitance_ff: f64,
    pub pex_elmore_delay_ps: f64,
    pub lvs_matched: bool,
    pub lvs_devices_matched: usize,
    pub lvs_discrepancy_count: usize,
    pub physical_drc_clean: bool,
    pub physical_drc_violations: usize,
}

pub struct PhysicalMultiphysicsEngine;

impl PhysicalMultiphysicsEngine {
    /// Evaluates full physical multiphysics (`Thermal`, `IR-Drop`, `PEX`, `LVS`, `DRC`) for a
    /// CMOS-driven photonic QPU die and computes per-heater thermo-optic phase drift.
    pub fn evaluate_chip(
        num_cells: usize,
        heater_powers_w: &[f64],
        wavelength_m: f64,
        cfg: &PhysicalMultiphysicsConfig,
    ) -> PhysicalMultiphysicsReport {
        let count = num_cells.max(1);
        let diff_layer = 0usize;
        let poly_layer = 1usize;
        let metal_layer = 2usize;

        let mut layout = Layout::new(1e-9);
        layout.get_or_create_layer(1, 0);
        layout.get_or_create_layer(2, 0);
        layout.get_or_create_layer(3, 0);
        let cell_idx = layout.create_cell("PHOTON_EDA_CHIP_TOP");

        let mut schematic = SchematicCircuit::new("PHOTON_EDA_CHIP_TOP");
        let pitch_nm: i64 = 6_000;

        {
            let cell: &mut Cell = layout.cell_mut(cell_idx).expect("chip cell exists");
            for i in 0..count {
                let ox = (i as i64) * pitch_nm;
                // Keep MOSFET gate bbox.min.y == 200 <= 1000 so l2n consistently extracts NMOS matching schematic.
                cell.ensure_layer(diff_layer).insert_box(Box2D::from_coords(
                    ox + 500,
                    200,
                    ox + 2_500,
                    1_200,
                ));
                cell.ensure_layer(poly_layer).insert_box(Box2D::from_coords(
                    ox + 1_300,
                    100,
                    ox + 1_700,
                    1_300,
                ));
                let my = ((i as i64 / 4) + 1) * 4_000;
                cell.ensure_layer(metal_layer).insert_box(Box2D::from_coords(
                    (i as i64 % 4) * pitch_nm + 500,
                    my,
                    (i as i64 % 4) * pitch_nm + 4_500,
                    my + 1_800,
                ));

                schematic.add_mosfet(SchematicMosfet {
                    name: format!("M{}", i + 1),
                    mos_type: MosfetType::Nmos,
                    drain_net: format!("NET_D_{i}"),
                    gate_net: format!("NET_G_{i}"),
                    source_net: "VSS".into(),
                    bulk_net: "VDD".into(),
                    channel_length_nm: 400.0,
                    channel_width_nm: 1_000.0,
                });
            }
        }

        let bbox = layout.compute_cell_bbox(cell_idx);
        let chip_cell = layout.cell(cell_idx).expect("chip cell exists");

        // 1. Steady-state 2D thermal SOR + thermal stress (with effective SOI oxide thermal thickness)
        let gw = cfg.grid_width.max(4);
        let gh = cfg.grid_height.max(4);
        let metal_density =
            ThermalSimulator::extract_metal_density(chip_cell, metal_layer, &bbox, gw, gh);
        let dx_m = if metal_density.dx > 1e-3 {
            metal_density.dx * 1e-9
        } else {
            metal_density.dx
        };
        let dy_m = if metal_density.dy > 1e-3 {
            metal_density.dy * 1e-9
        } else {
            metal_density.dy
        };
        let h2_m2 = (dx_m * dy_m).max(1e-18);

        let mut power_grid = Grid2D::new(gw, gh, metal_density.dx, metal_density.dy, 0.0);
        let mut current_grid_ma = Grid2D::new(gw, gh, metal_density.dx, metal_density.dy, 0.0);

        for i in 0..count {
            let gx = ((i % 4) * gw / 4 + 1).min(gw - 1);
            let gy = (((i / 4) % 4) * (gh - 2) / 4 + 2).min(gh - 1);
            let p_w = heater_powers_w.get(i).copied().unwrap_or(0.0);
            let p_w_clean = if p_w.is_finite() { p_w.max(0.0) } else { 0.0 };
            // Scale localized micro-heater power into effective areal heat source (Q / K_buried_oxide)
            let q_src = (p_w_clean / h2_m2) * 3.5e3;
            let cur_p = *power_grid.get(gx, gy);
            power_grid.set(gx, gy, cur_p + q_src);
            let cur_i = *current_grid_ma.get(gx, gy);
            let i_ma = (p_w_clean / cfg.nominal_vdd_v.max(0.5)) * 1000.0;
            current_grid_ma.set(gx, gy, cur_i + i_ma);
        }

        let mut thermal_sim = ThermalSimulator::default();
        thermal_sim.ambient_temp_c = cfg.ambient_temp_c;
        let temp_grid = thermal_sim.solve_temperature(&metal_density, &power_grid);
        let stress_grid = thermal_sim.compute_thermal_stress(&temp_grid);

        let mut peak_temp_c = cfg.ambient_temp_c;
        let mut sum_temp = 0.0;
        for &t in &temp_grid.data {
            if t > peak_temp_c {
                peak_temp_c = t;
            }
            sum_temp += t;
        }
        let mean_temp_c = sum_temp / (temp_grid.data.len().max(1) as f64);
        let max_thermal_stress_mpa = stress_grid
            .data
            .iter()
            .copied()
            .fold(0.0_f64, |acc, v| acc.max(v.abs()));

        let mut per_cell_temp_c = Vec::with_capacity(count);
        let mut per_cell_phase_drift_rad = Vec::with_capacity(count);
        for i in 0..count {
            let gx = ((i % 4) * gw / 4 + 1).min(gw - 1);
            let gy = (((i / 4) % 4) * (gh - 2) / 4 + 2).min(gh - 1);
            let cell_t = *temp_grid.get(gx, gy);
            let dt = (cell_t - cfg.ambient_temp_c).max(0.0);
            let dphi = (2.0 * std::f64::consts::PI * cfg.heater_length_m / wavelength_m.max(1e-9))
                * cfg.silicon_dn_dt
                * dt;
            per_cell_temp_c.push(cell_t);
            per_cell_phase_drift_rad.push(dphi);
        }

        // 2. PDN IR-Drop & Electromigration check (use dense heater current mesh grid)
        let mut ir_sim = IrDropSimulator::default();
        ir_sim.nominal_vdd = cfg.nominal_vdd_v;
        let mut pdn_rho = Grid2D::new(gw, gh, metal_density.dx, metal_density.dy, 0.25);
        for (i, &rho) in metal_density.data.iter().enumerate() {
            pdn_rho.data[i] = rho.max(0.15);
        }
        let pads = vec![(0, 0), (gw - 1, 0)];
        let ir_res = ir_sim.solve_ir_drop(&pdn_rho, &current_grid_ma, &pads);

        // 3. Parasitic Extraction (PEX)
        let pex = ParasiticExtractor::new(
            1e-9,
            vec![
                LayerTech::new(diff_layer, "DIFF", 5.0, 200.0, 300.0, 3.9),
                LayerTech::new(poly_layer, "POLY", 2.0, 180.0, 300.0, 3.9),
                LayerTech::new(metal_layer, "M1", 0.08, 350.0, 500.0, 3.9),
            ],
        );
        let pex_summary = pex.extract_cell_summary(chip_cell);

        // 4. Layout-to-Netlist (L2N) + LVS verification
        let l2n = LayoutToNetlistExtractor::new(diff_layer, poly_layer);
        let extracted: ExtractedCircuit = l2n.extract_cell(chip_cell);
        let lvs_report = LvsEngine::default().compare(&extracted, &schematic);

        // 5. Physical DRC check
        let mut drc = DrcEngine::new();
        drc.add_rule(DrcRule::MinWidth {
            layer_idx: metal_layer,
            min_width_dbu: 300,
            rule_name: "M1.W.1".into(),
        });
        drc.add_rule(DrcRule::MinSpacing {
            layer_idx: metal_layer,
            min_spacing_dbu: 300,
            rule_name: "M1.S.1".into(),
        });
        let drc_report = drc.run_drc(chip_cell);

        PhysicalMultiphysicsReport {
            num_cells: count,
            peak_temp_c,
            mean_temp_c,
            max_thermal_stress_mpa,
            per_cell_temp_c,
            per_cell_phase_drift_rad,
            max_ir_drop_mv: ir_res.max_voltage_drop_mv,
            min_rail_voltage_v: ir_res.min_rail_voltage_v,
            em_violations_count: ir_res.em_violations_count,
            pex_total_resistance_ohms: pex_summary.total_resistance_ohms,
            pex_total_capacitance_ff: pex_summary.total_capacitance_ff,
            pex_elmore_delay_ps: pex_summary.elmore_delay_ps,
            lvs_matched: lvs_report.is_matched,
            lvs_devices_matched: lvs_report.matched_device_pairs.len(),
            lvs_discrepancy_count: lvs_report.discrepancies.len(),
            physical_drc_clean: drc_report.is_clean(),
            physical_drc_violations: drc_report.violations.len(),
        }
    }
}
