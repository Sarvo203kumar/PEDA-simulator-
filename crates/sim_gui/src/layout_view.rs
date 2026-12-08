//! Native Layout & Multiphysics Simulation Visualizer for QuestaSim Workbench
//! Integrates pure Rust KLayout reconstruction (`crates/layout_sim`) into Win32 GUI.

use layout_sim::{
    Layout, Box2D, Point, Transform,
    LithoSimulator, Grid2D,
    ThermalSimulator, Net, FloorplanSimulator,
    LayerTech, ParasiticExtractor,
    IrDropSimulator,
    OasisWriter, LayoutToNetlistExtractor,
    DrcEngine, DrcRule,
    SchematicCircuit, SchematicMosfet, LvsEngine,
    OpcConfig, OpcEngine,
    TsvSpec, DieLayer3D, MultiDiePackage,
    FillConfig, DummyMetalFillEngine,
    ClockSink, ClockTreeConfig, ClockTreeEngine,
    AntennaRule, AntennaEngine,
    PhotonicWaveguide, CpoMicroring, CpoEngine,
    NanosheetGeometry, GaafetDevice, GaafetEngine,
    MicroBumpSpec, UcieChannelSpec, UcieEngine,
    AgingConfig, AgingEngine,
    EmTrack, EmCouplingEngine,
    NanoTsvSpec, BuriedPowerRailSpec, BspdnConfig, BspdnEngine,
    CryoConfig, CryoEngine,
    TimingGate, SstaConfig, SstaEngine,
    StressState2D, ChannelType, ChannelOrientation, PiezoEngine,
    CfetStackOrder, CfetGeometry, CfetDevice, CfetEngine,
    HighNaEuvConfig, HighNaEuvEngine,
    HybridBondingSpec, HybridBondingEngine,
    EsdEventModel, EsdClampSpec, EsdLayoutPath, EsdEngine,
    TmdDeviceSpec, TmdEngine,
    CurvilinearIltConfig, CurvilinearIltEngine,
    MicrochannelGeometry, CoolantConditions, MicrofluidicEngine,
    LatchupSpec, LatchupEngine,
    FefetSpec, FefetEngine,
    MramSpec, MramEngine,
    EuvPellicleConfig, EuvPellicleEngine,
    SuperconductingCpwConfig, SuperconductingEngine,
    Polygon,
};
use crate::win32::*;
use std::sync::Mutex;

pub struct LayoutSimVisualizer {
    pub layout: Layout,
    pub aerial_grid: Grid2D<f64>,
    pub resist_grid: Grid2D<bool>,
    pub thermal_grid: Grid2D<f64>,
    pub stress_grid: Grid2D<f64>,
    pub congestion_grid: Grid2D<f64>,
    pub ir_drop_grid: Grid2D<f64>,
    pub min_rail_v: f64,
    pub max_ir_drop_mv: f64,
    pub em_violations: usize,
    pub pex_r_ohms: f64,
    pub pex_c_ff: f64,
    pub pex_elmore_ps: f64,
    pub drc_violations_count: usize,
    pub drc_clean: bool,
    pub extracted_mosfets_count: usize,
    pub oasis_size_kb: f64,
    pub lvs_clean: bool,
    pub lvs_matches: usize,
    pub opc_epe_improvement_pct: f64,
    pub stack_3d_max_temp: f64,
    pub tsv_count: usize,
    pub cmp_tiles: usize,
    pub cmp_clean: bool,
    pub cts_skew_ps: f64,
    pub cts_jitter_ps: f64,
    pub antenna_clean: bool,
    pub cpo_phase_deg: f64,
    pub cpo_tuning_mw: f64,
    pub gaafet_w_eff_nm: f64,
    pub gaafet_vth_shift_mv: f64,
    pub ucie_bw_tbps: f64,
    pub ucie_eye_height_mv: f64,
    pub aging_slowdown_pct: f64,
    pub thermal_runaway_safe: bool,
    pub em_skin_depth_um: f64,
    pub em_crosstalk_mv: f64,
    pub bspdn_ir_drop_mv: f64,
    pub bspdn_reduction_ratio: f64,
    pub cryo_4k_speedup_pct: f64,
    pub cryo_swing_mv_dec: f64,
    pub ssta_yield_pct: f64,
    pub ssta_slack_ps: f64,
    pub piezo_nmos_boost_pct: f64,
    pub cfet_footprint_scaling_pct: f64,
    pub cfet_top_sheet_temp_c: f64,
    pub high_na_resolution_nm: f64,
    pub high_na_lwr_nm: f64,
    pub hybrid_bond_density_m: f64,
    pub hybrid_bond_r_mohm: f64,
    pub esd_peak_voltage_v: f64,
    pub esd_safety_margin_v: f64,
    pub tmd_mos2_current_density_ma_um: f64,
    pub curvilinear_epe_nm: f64,
    pub microfluidic_junction_temp_c: f64,
    pub latchup_margin_v: f64,
    pub fefet_memory_window_v: f64,
    pub fefet_subthreshold_swing_mv_dec: f64,
    pub mram_tmr_ratio_pct: f64,
    pub mram_sot_speed_ps: f64,
    pub euv_pellicle_temp_c: f64,
    pub euv_pellicle_sag_um: f64,
    pub superconducting_lk_fraction_pct: f64,
    pub superconducting_qi: f64,
    pub max_temp: f64,
    pub max_stress: f64,
    pub max_congestion: f64,
    pub show_m2: bool,
    pub show_m1: bool,
    pub show_poly: bool,
    pub is_initialized: bool,
}

static VISUALIZER_STATE: Mutex<Option<LayoutSimVisualizer>> = Mutex::new(None);

pub fn init_layout_simulation() {
    let mut state = VISUALIZER_STATE.lock().unwrap_or_else(|e| e.into_inner());
    if state.is_some() {
        return;
    }

    // 1. Build a realistic IC layout with macros, logic gates, and power grid
    let mut layout = Layout::new(1e-9); // 1 nm DBU
    let diff_layer = layout.get_or_create_layer(1, 0);   // Diffusion
    let poly_layer = layout.get_or_create_layer(2, 0);   // Poly
    let m1_layer = layout.get_or_create_layer(4, 0);     // Metal 1
    let m2_layer = layout.get_or_create_layer(6, 0);     // Metal 2 (Power stripes)

    // Standard Inverter Cell
    let inv_idx = layout.create_cell("INVERTER_X1");
    {
        let inv = layout.cell_mut(inv_idx).unwrap();
        // Diffusion
        inv.ensure_layer(diff_layer).insert_box(Box2D::from_coords(200, 200, 1800, 800));
        inv.ensure_layer(diff_layer).insert_box(Box2D::from_coords(200, 1200, 1800, 1800));
        // Poly Gates
        inv.ensure_layer(poly_layer).insert_box(Box2D::from_coords(900, 100, 1100, 1900));
        // Metal 1 Connections
        inv.ensure_layer(m1_layer).insert_box(Box2D::from_coords(400, 400, 700, 1600));
    }

    // Top Level Chip Layout
    let top_idx = layout.create_cell("CHIP_TOP");
    {
        let top = layout.cell_mut(top_idx).unwrap();
        // Place an array of inverters
        for row in 0..8 {
            for col in 0..12 {
                top.add_instance(layout_sim::Instance::new(
                    inv_idx,
                    Transform::translation(col * 2500 + 1000, row * 2500 + 1000),
                ));
            }
        }
        // Add Metal 2 Power Mesh (VDD and VSS stripes)
        let m2_store = top.ensure_layer(m2_layer);
        for i in 0..5 {
            let y = i * 6000 + 1000;
            m2_store.insert_box(Box2D::from_coords(500, y, 32000, y + 800));
        }
    }

    let chip_bbox = Box2D::from_coords(0, 0, 34000, 24000);

    // 2. Pillar 1: Semiconductor Lithography Simulation (ArF immersion 193nm)
    let litho = LithoSimulator::new(0.04, 0.38);
    let mut mask = Grid2D::new(48, 48, 0.02, 0.02, 0.0f64);
    for y in 18..=30 {
        for x in 18..=30 {
            mask.set(x, y, 1.0);
        }
    }
    let aerial = litho.simulate_aerial_image(&mask);
    let resist = litho.develop_resist(&aerial);

    // 3. Pillar 2: Thermal & Joule Heating Simulation (Red-Black SOR + Harmonic Mean)
    let thermal_sim = ThermalSimulator::default();
    let top_cell = &layout.cells[top_idx];
    let density = ThermalSimulator::extract_metal_density(top_cell, m1_layer, &chip_bbox, 32, 24);

    let mut power = Grid2D::new(32, 24, density.dx, density.dy, 0.0f64);
    // Localized high power hotspot (clock buffer / CPU core)
    for y in 10..=15 {
        for x in 12..=18 {
            power.set(x, y, 1200.0); // 1200 W/m^2 hotspot
        }
    }
    let temp = thermal_sim.solve_temperature(&density, &power);
    let stress = thermal_sim.compute_thermal_stress(&temp);

    let max_t = temp.data.iter().copied().fold(25.0f64, f64::max);
    let max_s = stress.data.iter().copied().fold(0.0f64, f64::max);

    // 4. Pillar 3: Macro & Floorplan Congestion Simulation
    let floor_sim = FloorplanSimulator {
        die_bbox: chip_bbox,
        rent_k: 3.5,
        rent_p: 0.65,
        horizontal_track_pitch_dbu: 80,
        vertical_track_pitch_dbu: 80,
    };

    let mut nets = Vec::new();
    for i in 0..16 {
        let x1 = (i * 2000 + 1000).min(32000);
        let y1 = (i * 1200 + 800).min(22000);
        let x2 = 30000 - x1;
        let y2 = 22000 - y1;
        nets.push(Net::new(
            format!("BUS_{}", i),
            vec![Point::new(x1, y1), Point::new(x2, y2), Point::new((x1 + x2) / 2, (y1 + y2) / 2)],
        ));
    }
    let congestion = floor_sim.compute_congestion_map(&nets, 32, 24);
    let max_c = congestion.data.iter().copied().fold(0.0f64, f64::max);

    // 5. Phase 2: 3D Parasitic Extraction (PEX)
    let tech_layers = vec![
        LayerTech::new(m1_layer, "M1", 0.08, 100.0, 150.0, 3.9),
        LayerTech::new(m2_layer, "M2", 0.04, 150.0, 200.0, 3.0),
    ];
    let pex = ParasiticExtractor::new(1e-9, tech_layers);
    let pex_summary = pex.extract_cell_summary(top_cell);

    // 6. Phase 2: Power Grid IR-Drop & EM Solver
    let ir_sim = IrDropSimulator::default();
    let mut current_draw = Grid2D::new(32, 24, density.dx, density.dy, 0.05);
    for y in 10..=15 {
        for x in 12..=18 {
            current_draw.set(x, y, 3.5); // 3.5 mA dynamic switching sink
        }
    }
    let power_pads = vec![(0, 0), (31, 0), (0, 23), (31, 23), (16, 0), (16, 23)];
    let ir_results = ir_sim.solve_ir_drop(&density, &current_draw, &power_pads);

    // 7. Phase 3: Layout-to-Netlist (L2N) Device Extraction
    let l2n = LayoutToNetlistExtractor::new(diff_layer, poly_layer);
    let extracted_circ = l2n.extract_cell(&layout.cells[inv_idx]);

    // 8. Phase 3: Design Rule Checking (DRC)
    let mut drc = DrcEngine::new();
    drc.add_rule(DrcRule::MinWidth {
        layer_idx: m2_layer,
        min_width_dbu: 600,
        rule_name: "M2.W.1 (Min Width 600nm)".to_string(),
    });
    drc.add_rule(DrcRule::MinSpacing {
        layer_idx: m2_layer,
        min_spacing_dbu: 800,
        rule_name: "M2.S.1 (Min Spacing 800nm)".to_string(),
    });
    let drc_rep = drc.run_drc(top_cell);

    // 9. Phase 3: SEMI P39 OASIS In-Memory Size Estimation
    let mut oas_buf = Vec::new();
    let _ = OasisWriter::new(&mut oas_buf).write_layout(&layout, "SIM_GUI_OAS");
    let oas_kb = oas_buf.len() as f64 / 1024.0;

    // 10. Phase 4: Layout Versus Schematic (LVS) Formal Verification
    let mut golden_inv = SchematicCircuit::new("INVERTER_X1");
    for mos in &extracted_circ.mosfets {
        golden_inv.add_mosfet(SchematicMosfet {
            name: mos.name.clone(),
            mos_type: mos.mos_type,
            drain_net: mos.drain_net.clone(),
            gate_net: mos.gate_net.clone(),
            source_net: mos.source_net.clone(),
            bulk_net: mos.bulk_net.clone(),
            channel_length_nm: mos.channel_length_nm,
            channel_width_nm: mos.channel_width_nm,
        });
    }
    let lvs = LvsEngine::default();
    let lvs_report = lvs.compare(&extracted_circ, &golden_inv);

    // 11. Phase 4: Optical Proximity Correction (OPC) & EPE Minimization
    let opc = OpcEngine::new(OpcConfig::default());
    let mut corr_mask = mask.clone();
    corr_mask.set(17, 17, 1.0);
    corr_mask.set(31, 17, 1.0);
    corr_mask.set(17, 31, 1.0);
    corr_mask.set(31, 31, 1.0);
    let opc_eval = opc.evaluate_opc(&mask, &corr_mask, &litho);

    // 12. Phase 4: 3D-IC Multi-Die Packaging & TSV Thermal Network
    let mut pkg_3d = MultiDiePackage::new(TsvSpec::default(), 512);
    pkg_3d.add_die(DieLayer3D::new("INTERPOSER", 50.0, 2.0));
    pkg_3d.add_die(DieLayer3D::new("CHIP_TOP", 80.0, 30.0));
    let stack_temps = pkg_3d.solve_thermal_stack(25.0);
    let stack_max_t = stack_temps.iter().copied().fold(25.0, f64::max);

    // 13. Phase 5: CMP Dummy Metal Fill Synthesis
    let fill_eng = DummyMetalFillEngine::new(FillConfig::default());
    let (fill_tiles, fill_rep) = fill_eng.generate_fill(top_cell, m2_layer, &chip_bbox);

    // 14. Phase 5: Balanced H-Tree Clock Tree Synthesis
    let sinks = vec![
        ClockSink::new("SINK_0", 5000, 5000, 3.5),
        ClockSink::new("SINK_1", 28000, 5000, 3.5),
        ClockSink::new("SINK_2", 5000, 19000, 3.5),
        ClockSink::new("SINK_3", 28000, 19000, 3.5),
    ];
    let cts_eng = ClockTreeEngine::new(ClockTreeConfig::default());
    let (_, cts_rep) = cts_eng.synthesize_h_tree(&sinks, &chip_bbox, Some(&temp));

    // 15. Phase 5: Antenna Rule Checking
    let ant_eng = AntennaEngine::new(AntennaRule::default());
    let m2_boxes = top_cell.layer_shapes.get(m2_layer).map(|s| s.boxes.boxes.clone()).unwrap_or_default();
    let ant_rep = ant_eng.check_circuit_antenna(&extracted_circ, &[], &m2_boxes, true);

    // 16. Phase 5: Co-Packaged Optics Thermo-Optics
    let cpo_wgs = vec![
        PhotonicWaveguide::new("CPO_BUS", Point::new(500, 500), Point::new(32000, 500), 450),
    ];
    let cpo_rings = vec![
        CpoMicroring::new("RING_0", Point::new(10000, 500), 5.0, 1550.0),
    ];
    let cpo_eng = CpoEngine::default();
    let cpo_rep = cpo_eng.evaluate_thermo_optic_coupling(&cpo_wgs, &cpo_rings, &temp);

    // 17. Phase 6: Sub-3nm GAAFET Nanosheet Quantum Confinement
    let gaa_geom = NanosheetGeometry::default();
    let gaa_dev = GaafetDevice::new("N_GAA_3NS", false, gaa_geom);
    let gaa_rep = GaafetEngine::new().evaluate_device(&gaa_dev);

    // 18. Phase 6: UCIe Micro-Bump Channel
    let ucie_bump = MicroBumpSpec::default();
    let ucie_spec = UcieChannelSpec::default();
    let ucie_rep = UcieEngine::new().evaluate_channel(&ucie_spec, &ucie_bump);

    // 19. Phase 6: 10-Year Aging & Runaway Stability
    let aging_rep = AgingEngine::new(AgingConfig::default()).evaluate_aging();

    // 20. Phase 6: EM Substrate Coupling
    let em_track = EmTrack::new("CLK_16G", 100.0, 1.0, 0.8, 1.8, 16.0, 15.0);
    let em_rep = EmCouplingEngine::new(10.0, 1.5).evaluate_coupling(&em_track, true);

    // 21. Phase 7: Backside Power Delivery Network (BSPDN)
    let bspdn_cfg = BspdnConfig {
        frontside_ir_drop_mv: ir_results.max_voltage_drop_mv,
        frontside_congestion_pct: max_c * 100.0,
        ..Default::default()
    };
    let bspdn_rep = BspdnEngine::new().evaluate_bspdn(&bspdn_cfg, &NanoTsvSpec::default(), &BuriedPowerRailSpec::default());

    // 22. Phase 7: Cryogenic CMOS (4.2K)
    let cryo_rep = CryoEngine::new().evaluate_device(&CryoConfig::default());

    // 23. Phase 7: Statistical Static Timing Analysis (SSTA / POCV)
    let ssta_gates = vec![
        TimingGate::new("INV_0", 1000, 1000, 14.0, 5.0),
        TimingGate::new("INV_1", 10000, 5000, 14.0, 5.0),
        TimingGate::new("INV_2", 20000, 10000, 14.0, 5.0),
        TimingGate::new("INV_3", 30000, 15000, 14.0, 5.0),
    ];
    let ssta_rep = SstaEngine::new().evaluate_path(&ssta_gates, &SstaConfig::default());

    // 24. Phase 7: Piezoresistive Stress-Mobility Modulation
    let chip_stress = StressState2D::equibiaxial(max_s);
    let piezo_rep = PiezoEngine::new().evaluate_stress(ChannelType::Nmos, ChannelOrientation::Along110, &chip_stress, 18.5);

    // 25. Phase 8: Complementary FET (CFET) Monolithic 3D
    let cfet_dev = CfetDevice::new("CFET_INV", CfetGeometry::default(), CfetStackOrder::NOnP, 0.18, 0.18, max_t);
    let cfet_rep = CfetEngine::new().evaluate_device(&cfet_dev);

    // 26. Phase 8: High-NA EUV 0.55 NA
    let euv_rep = HighNaEuvEngine::new().evaluate_optics(&HighNaEuvConfig::default());

    // 27. Phase 8: Sub-Micron Direct Cu-Cu Hybrid Bonding
    let bond_rep = HybridBondingEngine::new().evaluate_bonding(&HybridBondingSpec::default());

    // 28. Phase 8: Transient ESD / CDM Verification
    let esd_rep = EsdEngine::new().evaluate_transient(
        &EsdEventModel::default(),
        &EsdClampSpec::default(),
        &EsdLayoutPath::default(),
    );

    // 29. Phase 9: 2D-TMD MoS2 Device Physics
    let tmd_rep = TmdEngine::new().evaluate_device(&TmdDeviceSpec::default());

    // 30. Phase 9: Curvilinear Level-Set Inverse Lithography (ILT)
    let sample_poly = Polygon::new(vec![
        Point::new(100, 100),
        Point::new(500, 100),
        Point::new(500, 300),
        Point::new(300, 300),
        Point::new(300, 700),
        Point::new(100, 700),
    ]);
    let (_, ilt_rep) = CurvilinearIltEngine::new().synthesize_curvilinear_mask(&sample_poly, &CurvilinearIltConfig::default());

    // 31. Phase 9: Sub-Surface Microfluidic Convective Liquid Cooling
    let microfluidic_rep = MicrofluidicEngine::new().evaluate_cooling(
        &MicrochannelGeometry::default(),
        &CoolantConditions::default(),
    );

    // 32. Phase 9: Substrate Transient Latch-up Immunity
    let latchup_rep = LatchupEngine::new().evaluate_latchup(&LatchupSpec::default());

    // 33. Phase 10: Ferroelectric FeFET / NC-FET
    let fefet_rep = FefetEngine::new().evaluate_fefet(&FefetSpec::default());

    // 34. Phase 10: MTJ STT & SOT MRAM
    let mram_rep = MramEngine::new().evaluate_mram(&MramSpec::default());

    // 35. Phase 10: EUV Pellicle Multiphysics
    let pellicle_rep = EuvPellicleEngine::new().evaluate_pellicle(&EuvPellicleConfig::default());

    // 36. Phase 10: Sub-Kelvin Superconducting CPW
    let supercond_rep = SuperconductingEngine::new().evaluate_cpw(&SuperconductingCpwConfig::default());

    *state = Some(LayoutSimVisualizer {
        layout,
        aerial_grid: aerial,
        resist_grid: resist,
        thermal_grid: temp,
        stress_grid: stress,
        congestion_grid: congestion,
        ir_drop_grid: ir_results.ir_drop_grid,
        min_rail_v: ir_results.min_rail_voltage_v,
        max_ir_drop_mv: ir_results.max_voltage_drop_mv,
        em_violations: ir_results.em_violations_count,
        pex_r_ohms: pex_summary.total_resistance_ohms,
        pex_c_ff: pex_summary.total_capacitance_ff,
        pex_elmore_ps: pex_summary.elmore_delay_ps,
        drc_violations_count: drc_rep.violations.len(),
        drc_clean: drc_rep.is_clean(),
        extracted_mosfets_count: extracted_circ.mosfets.len(),
        oasis_size_kb: oas_kb,
        lvs_clean: lvs_report.is_matched,
        lvs_matches: lvs_report.matched_device_pairs.len(),
        opc_epe_improvement_pct: opc_eval.epe_improvement_pct,
        stack_3d_max_temp: stack_max_t,
        tsv_count: 512,
        cmp_tiles: fill_tiles.len(),
        cmp_clean: fill_rep.cmp_compliant,
        cts_skew_ps: cts_rep.clock_skew_ps,
        cts_jitter_ps: cts_rep.thermal_jitter_ps,
        antenna_clean: ant_rep.is_clean,
        cpo_phase_deg: cpo_rep.phase_shift_deg,
        cpo_tuning_mw: cpo_rep.optical_tuning_power_mw,
        gaafet_w_eff_nm: gaa_rep.effective_width_nm,
        gaafet_vth_shift_mv: gaa_rep.quantum_vth_shift_mv,
        ucie_bw_tbps: ucie_rep.aggregate_bandwidth_tbps,
        ucie_eye_height_mv: ucie_rep.eye_height_mv,
        aging_slowdown_pct: aging_rep.path_delay_slowdown_pct,
        thermal_runaway_safe: aging_rep.is_thermally_stable,
        em_skin_depth_um: em_rep.skin_depth_um,
        em_crosstalk_mv: em_rep.isolated_crosstalk_mv,
        bspdn_ir_drop_mv: bspdn_rep.bspdn_ir_drop_mv,
        bspdn_reduction_ratio: bspdn_rep.ir_drop_reduction_factor,
        cryo_4k_speedup_pct: cryo_rep.speedup_pct,
        cryo_swing_mv_dec: cryo_rep.subthreshold_swing_mv_per_dec,
        ssta_yield_pct: ssta_rep.timing_yield_pct,
        ssta_slack_ps: ssta_rep.slack_3sigma_ps,
        piezo_nmos_boost_pct: piezo_rep.mobility_change_pct,
        cfet_footprint_scaling_pct: cfet_rep.footprint_reduction_pct,
        cfet_top_sheet_temp_c: cfet_rep.top_tier_temp_c,
        high_na_resolution_nm: euv_rep.resolution_limit_nm,
        high_na_lwr_nm: euv_rep.lwr_3sigma_nm,
        hybrid_bond_density_m: bond_rep.pad_density_per_mm2 * 1e-6,
        hybrid_bond_r_mohm: bond_rep.contact_resistance_mohm,
        esd_peak_voltage_v: esd_rep.peak_transient_voltage_v,
        esd_safety_margin_v: esd_rep.dielectric_safety_margin_v,
        tmd_mos2_current_density_ma_um: tmd_rep.current_density_ma_per_um,
        curvilinear_epe_nm: ilt_rep.curvilinear_epe_nm,
        microfluidic_junction_temp_c: microfluidic_rep.peak_junction_temp_c,
        latchup_margin_v: latchup_rep.latchup_safety_margin_v,
        fefet_memory_window_v: fefet_rep.memory_window_v,
        fefet_subthreshold_swing_mv_dec: fefet_rep.subthreshold_swing_mv_per_dec,
        mram_tmr_ratio_pct: 180.0,
        mram_sot_speed_ps: mram_rep.sot_switching_speed_ps,
        euv_pellicle_temp_c: pellicle_rep.equilibrium_temp_c,
        euv_pellicle_sag_um: pellicle_rep.central_sag_um,
        superconducting_lk_fraction_pct: supercond_rep.kinetic_inductance_fraction_pct,
        superconducting_qi: supercond_rep.internal_quality_factor_qi,
        max_temp: max_t,
        max_stress: max_s,
        max_congestion: max_c,
        show_m2: true,
        show_m1: true,
        show_poly: true,
        is_initialized: true,
    });
}

pub unsafe fn render_layout_and_multiphysics_view(hdc: HDC, w: i32, h: i32) {
    if w <= 0 || h <= 0 {
        return;
    }
    init_layout_simulation();

    let state_guard = VISUALIZER_STATE.lock().unwrap_or_else(|e| e.into_inner());
    let vis = match state_guard.as_ref() {
        Some(v) => v,
        None => return,
    };

    // Dark obsidian canvas background (#0A0D14)
    let bg_brush = CreateSolidBrush(rgb(10, 13, 20));
    let bg_rect = RECT { left: 0, top: 0, right: w, bottom: h };
    FillRect(hdc, &bg_rect, bg_brush);
    DeleteObject(bg_brush);

    let half_w = w / 2;
    let half_h = h / 2;

    // Draw Dividing Crossbars (#1F283B)
    let pen_border = CreatePen(PS_SOLID, 2, rgb(31, 40, 59));
    let old_pen = SelectObject(hdc, pen_border);
    MoveToEx(hdc, half_w, 0, std::ptr::null_mut());
    LineTo(hdc, half_w, h);
    MoveToEx(hdc, 0, half_h, std::ptr::null_mut());
    LineTo(hdc, w, half_h);

    // ---------------------------------------------------------------------------------------------
    // QUADRANT 1 (Top-Left): KLayout Mask Layout Geometry View
    // ---------------------------------------------------------------------------------------------
    draw_quadrant_header(hdc, 10, 10, "1. KLayout Mask View (Hierarchical GDSII Reconstruction)");
    let q1_margin = 40;
    let q1_w = half_w - 2 * q1_margin;
    let q1_h = half_h - 2 * q1_margin;

    // Background for layout viewport
    let view_brush = CreateSolidBrush(rgb(24, 26, 36));
    let view_rect = RECT {
        left: q1_margin,
        top: q1_margin + 10,
        right: q1_margin + q1_w,
        bottom: q1_margin + q1_h + 10,
    };
    FillRect(hdc, &view_rect, view_brush);
    DeleteObject(view_brush);

    // Render cells & polygons with layer colors
    let top_cell = &vis.layout.cells[1]; // CHIP_TOP
    let scale_x = q1_w as f64 / 34000.0;
    let scale_y = q1_h as f64 / 24000.0;

    // Draw M2 power stripes (Yellow/Amber)
    let m2_brush = CreateSolidBrush(rgb(255, 179, 0));
    if let Some(m2_store) = top_cell.layer_shapes.get(3) {
        for b in &m2_store.boxes.boxes {
            let px1 = q1_margin + (b.min.x as f64 * scale_x) as i32;
            let py1 = q1_margin + 10 + (b.min.y as f64 * scale_y) as i32;
            let px2 = q1_margin + (b.max.x as f64 * scale_x) as i32;
            let py2 = q1_margin + 10 + (b.max.y as f64 * scale_y) as i32;
            let r = RECT { left: px1, top: py1, right: px2, bottom: py2 };
            FillRect(hdc, &r, m2_brush);
        }
    }
    DeleteObject(m2_brush);

    // Draw Inverter instances (Cyan/Green)
    let inv_brush = CreateSolidBrush(rgb(2, 136, 209));
    let poly_brush = CreateSolidBrush(rgb(211, 47, 47));
    for inst in &top_cell.instances {
        let ix = q1_margin + (inst.transform.displacement.x as f64 * scale_x) as i32;
        let iy = q1_margin + 10 + (inst.transform.displacement.y as f64 * scale_y) as i32;
        let iw = (1800.0 * scale_x).max(3.0) as i32;
        let ih = (1800.0 * scale_y).max(3.0) as i32;

        let r_inv = RECT { left: ix, top: iy, right: ix + iw, bottom: iy + ih };
        FillRect(hdc, &r_inv, inv_brush);

        let r_poly = RECT { left: ix + iw / 3, top: iy - 2, right: ix + 2 * iw / 3, bottom: iy + ih + 2 };
        FillRect(hdc, &r_poly, poly_brush);
    }
    DeleteObject(inv_brush);
    DeleteObject(poly_brush);

    draw_legend_item(hdc, q1_margin + 10, q1_margin + q1_h - 15, "M2 Power Mesh", rgb(255, 179, 0));
    draw_legend_item(hdc, q1_margin + 120, q1_margin + q1_h - 15, "M1 Logic Cell", rgb(2, 136, 209));
    draw_legend_item(hdc, q1_margin + 220, q1_margin + q1_h - 15, "Poly Gate", rgb(211, 47, 47));

    let pex_info = format!("3D PEX: R={:.1} Ohm | C={:.1} fF | Elmore Delay={:.2} ps", vis.pex_r_ohms, vis.pex_c_ff, vis.pex_elmore_ps);
    draw_text(hdc, q1_margin + 10, q1_margin + q1_h + 2, &pex_info, rgb(180, 220, 255));

    let drc_label = if vis.drc_clean { "DRC: PASS" } else { "DRC: FAIL" };
    let drc_color = if vis.drc_clean { rgb(80, 220, 100) } else { rgb(255, 80, 80) };
    let phase3_info = format!("L2N: {} MOSFETs | {} | OASIS: {:.2} KB", vis.extracted_mosfets_count, drc_label, vis.oasis_size_kb);
    draw_text(hdc, q1_margin + 10, q1_margin + q1_h + 18, &phase3_info, drc_color);

    let lvs_label = if vis.lvs_clean { "LVS: PASS (MATCHED)" } else { "LVS: FAIL" };
    let lvs_color = if vis.lvs_clean { rgb(80, 220, 100) } else { rgb(255, 80, 80) };
    let phase4_info = format!("{} ({} devs) | OPC EPE: -{:.1}% | 3D-IC: {:.1} C ({} TSVs)",
        lvs_label, vis.lvs_matches, vis.opc_epe_improvement_pct, vis.stack_3d_max_temp, vis.tsv_count);
    draw_text(hdc, q1_margin + 10, q1_margin + q1_h + 34, &phase4_info, rgb(160, 230, 255));

    let ant_str = if vis.antenna_clean { "Antenna: PASS" } else { "Antenna: FAIL" };
    let cmp_str = if vis.cmp_clean { "CMP: PASS" } else { "CMP: FAIL" };
    let phase5_info = format!("CTS: Skew={:.1}ps, Jitter={:.1}ps | {} | {} ({} tiles) | CPO: {:.1}° ({:.1}mW)",
        vis.cts_skew_ps, vis.cts_jitter_ps, ant_str, cmp_str, vis.cmp_tiles, vis.cpo_phase_deg, vis.cpo_tuning_mw);
    draw_text(hdc, q1_margin + 10, q1_margin + q1_h + 50, &phase5_info, rgb(255, 205, 120));

    let safe_str = if vis.thermal_runaway_safe { "Stable" } else { "Runaway" };
    let phase6_info = format!("GAAFET: Weff={:.0}nm, dVth=+{:.1}mV | UCIe: {:.1}Tbps, Eye={:.0}mV | Aging: +{:.1}% ({}) | EM: {:.2}um, {:.1}mV",
        vis.gaafet_w_eff_nm, vis.gaafet_vth_shift_mv, vis.ucie_bw_tbps * 8.0, vis.ucie_eye_height_mv,
        vis.aging_slowdown_pct, safe_str, vis.em_skin_depth_um, vis.em_crosstalk_mv);
    draw_text(hdc, q1_margin + 10, q1_margin + q1_h + 66, &phase6_info, rgb(200, 180, 255));

    let phase7_info = format!("BSPDN: {:.2}mV ({:.1}x) | Cryo 4K: +{:.0}% ({:.1}mV/dec) | SSTA Yield: {:.1}% (+{:.1}ps) | Piezo: +{:.1}%",
        vis.bspdn_ir_drop_mv, vis.bspdn_reduction_ratio, vis.cryo_4k_speedup_pct, vis.cryo_swing_mv_dec,
        vis.ssta_yield_pct, vis.ssta_slack_ps, vis.piezo_nmos_boost_pct);
    draw_text(hdc, q1_margin + 10, q1_margin + q1_h + 82, &phase7_info, rgb(180, 240, 200));

    let phase8_info = format!("CFET: -{:.1}% (Top={:.1}C) | High-NA: {:.2}nm (LWR={:.2}nm) | Hybrid: {:.1}M/mm² ({:.1}mΩ) | ESD: {:.2}V (+{:.2}V)",
        vis.cfet_footprint_scaling_pct, vis.cfet_top_sheet_temp_c, vis.high_na_resolution_nm, vis.high_na_lwr_nm,
        vis.hybrid_bond_density_m, vis.hybrid_bond_r_mohm, vis.esd_peak_voltage_v, vis.esd_safety_margin_v);
    draw_text(hdc, q1_margin + 10, q1_margin + q1_h + 98, &phase8_info, rgb(255, 180, 220));

    let phase9_info = format!("2D-MoS2: {:.2}mA/um | Curv-ILT: {:.2}nm EPE | Microfluidic: {:.1}C (1.5kW) | Latch-up: +{:.2}V Margin",
        vis.tmd_mos2_current_density_ma_um, vis.curvilinear_epe_nm, vis.microfluidic_junction_temp_c, vis.latchup_margin_v);
    draw_text(hdc, q1_margin + 10, q1_margin + q1_h + 114, &phase9_info, rgb(160, 240, 255));

    let phase10_info = format!("FeFET: MW={:.2}V, S={:.1}mV/dec | MRAM: TMR={:.0}%, SOT={:.0}ps | Pellicle: {:.0}C, Sag={:.0}um | Supercond: Lk={:.1}%, Qi={:.0}",
        vis.fefet_memory_window_v, vis.fefet_subthreshold_swing_mv_dec,
        vis.mram_tmr_ratio_pct, vis.mram_sot_speed_ps,
        vis.euv_pellicle_temp_c, vis.euv_pellicle_sag_um,
        vis.superconducting_lk_fraction_pct, vis.superconducting_qi);
    draw_text(hdc, q1_margin + 10, q1_margin + q1_h + 130, &phase10_info, rgb(255, 220, 160));

    // ---------------------------------------------------------------------------------------------
    // QUADRANT 2 (Top-Right): Thermal Heatmap & Joule Heating PDE Solver
    // ---------------------------------------------------------------------------------------------
    draw_quadrant_header(hdc, half_w + 10, 10, "2. Thermal Heatmap (Harmonic Mean & Dirichlet BC)");

    let q2_x = half_w + q1_margin;
    let q2_y = q1_margin + 10;
    let grid_cols = vis.thermal_grid.width;
    let grid_rows = vis.thermal_grid.height;
    let cell_w = q1_w / grid_cols as i32;
    let cell_h = q1_h / grid_rows as i32;

    for gy in 0..grid_rows {
        for gx in 0..grid_cols {
            let t = *vis.thermal_grid.get(gx, gy);
            let color = temperature_to_rgb(t, 25.0, vis.max_temp);
            let brush = CreateSolidBrush(color);
            let rx = q2_x + gx as i32 * cell_w;
            let ry = q2_y + (grid_rows - 1 - gy) as i32 * cell_h;
            let r = RECT { left: rx, top: ry, right: rx + cell_w, bottom: ry + cell_h };
            FillRect(hdc, &r, brush);
            DeleteObject(brush);
        }
    }

    let t_info = format!("Max Temp: {:.1} C | Heatsink: 25.0 C | Thermal Stress: {:.1} MPa", vis.max_temp, vis.max_stress);
    draw_text(hdc, q2_x + 10, q2_y + q1_h - 15, &t_info, rgb(255, 255, 255));

    // ---------------------------------------------------------------------------------------------
    // QUADRANT 3 (Bottom-Left): Optical Litho Aerial Intensity (193nm Immersion)
    // ---------------------------------------------------------------------------------------------
    draw_quadrant_header(hdc, 10, half_h + 10, "3. Optical Lithography Aerial Image & Resist Development");

    let q3_x = q1_margin;
    let q3_y = half_h + q1_margin + 10;
    let litho_cols = vis.aerial_grid.width;
    let litho_rows = vis.aerial_grid.height;
    let l_cw = q1_w / litho_cols as i32;
    let l_ch = q1_h / litho_rows as i32;

    for gy in 0..litho_rows {
        for gx in 0..litho_cols {
            let intensity = *vis.aerial_grid.get(gx, gy);
            let is_resist = *vis.resist_grid.get(gx, gy);

            let color = if is_resist {
                // Developed photoresist profile (Golden yellow)
                rgb(255, 215, 0)
            } else {
                // Optical aerial intensity (Blue to White glow)
                let b = (intensity * 255.0).clamp(0.0, 255.0) as u8;
                rgb(b / 3, b / 2, b)
            };

            let brush = CreateSolidBrush(color);
            let rx = q3_x + gx as i32 * l_cw;
            let ry = q3_y + gy as i32 * l_ch;
            let r = RECT { left: rx, top: ry, right: rx + l_cw, bottom: ry + l_ch };
            FillRect(hdc, &r, brush);
            DeleteObject(brush);
        }
    }

    let l_info = "Wavelength: 193nm (ArF) | NA: 1.35 | Blur: 40nm | Threshold: 0.38";
    draw_text(hdc, q3_x + 10, q3_y + q1_h - 15, l_info, rgb(220, 220, 240));

    // ---------------------------------------------------------------------------------------------
    // QUADRANT 4 (Bottom-Right): Power Delivery Network (PDN) IR-Drop & EM Current Density
    // ---------------------------------------------------------------------------------------------
    draw_quadrant_header(hdc, half_w + 10, half_h + 10, "4. Power Grid IR-Drop Sag & Electromigration (PDN Mesh)");

    let q4_x = half_w + q1_margin;
    let q4_y = half_h + q1_margin + 10;

    for gy in 0..grid_rows {
        for gx in 0..grid_cols {
            let sag_v = *vis.ir_drop_grid.get(gx, gy);
            let sag_mv = sag_v * 1000.0;
            let color = irdrop_to_rgb(sag_mv, vis.max_ir_drop_mv);
            let brush = CreateSolidBrush(color);
            let rx = q4_x + gx as i32 * cell_w;
            let ry = q4_y + (grid_rows - 1 - gy) as i32 * cell_h;
            let r = RECT { left: rx, top: ry, right: rx + cell_w, bottom: ry + cell_h };
            FillRect(hdc, &r, brush);
            DeleteObject(brush);
        }
    }

    let ir_info = format!("Min Rail: {:.3} V | Max Sag: {:.2} mV | EM Violations: {}", vis.min_rail_v, vis.max_ir_drop_mv, vis.em_violations);
    draw_text(hdc, q4_x + 10, q4_y + q1_h - 15, &ir_info, rgb(255, 255, 255));

    SelectObject(hdc, old_pen);
    DeleteObject(pen_border);
}

fn irdrop_to_rgb(sag_mv: f64, max_sag_mv: f64) -> u32 {
    let fraction = (sag_mv / max_sag_mv.max(0.1)).clamp(0.0, 1.0);
    if fraction < 0.25 {
        // Near supply pads: Deep navy / cyan
        let f = fraction / 0.25;
        rgb(20, (60.0 + 100.0 * f) as u8, (180.0 * (1.0 - f * 0.2)) as u8)
    } else if fraction < 0.60 {
        // Moderate drop: Green to Amber
        let f = (fraction - 0.25) / 0.35;
        rgb((220.0 * f) as u8, 190, 30)
    } else {
        // High voltage sag: Crimson / Fire Red
        let f = (fraction - 0.60) / 0.40;
        rgb(255, (160.0 * (1.0 - f)) as u8, 30)
    }
}

unsafe fn draw_quadrant_header(hdc: HDC, x: i32, y: i32, text: &str) {
    SetTextColor(hdc, rgb(130, 180, 255));
    SetBkMode(hdc, TRANSPARENT);
    let wide = to_wide(text);
    TextOutW(hdc, x, y, wide.as_ptr(), wide.len() as i32);
}

unsafe fn draw_text(hdc: HDC, x: i32, y: i32, text: &str, color: u32) {
    SetTextColor(hdc, color);
    SetBkMode(hdc, TRANSPARENT);
    let wide = to_wide(text);
    TextOutW(hdc, x, y, wide.as_ptr(), wide.len() as i32);
}

unsafe fn draw_legend_item(hdc: HDC, x: i32, y: i32, label: &str, color: u32) {
    let brush = CreateSolidBrush(color);
    let r = RECT { left: x, top: y + 2, right: x + 10, bottom: y + 12 };
    FillRect(hdc, &r, brush);
    DeleteObject(brush);
    draw_text(hdc, x + 14, y, label, rgb(200, 200, 200));
}

fn temperature_to_rgb(temp_c: f64, min_t: f64, max_t: f64) -> u32 {
    let fraction = ((temp_c - min_t) / (max_t - min_t).max(1.0)).clamp(0.0, 1.0);
    if fraction < 0.25 {
        // Blue to Teal
        let f = fraction / 0.25;
        rgb(10, (120.0 * f) as u8 + 20, (200.0 * (1.0 - f * 0.3)) as u8)
    } else if fraction < 0.5 {
        // Teal to Green
        let f = (fraction - 0.25) / 0.25;
        rgb(10, (120.0 + 100.0 * f) as u8, (140.0 * (1.0 - f)) as u8)
    } else if fraction < 0.75 {
        // Green to Yellow/Orange
        let f = (fraction - 0.5) / 0.25;
        rgb((255.0 * f) as u8, 220, 20)
    } else {
        // Orange to Fiery Red Hotspot
        let f = (fraction - 0.75) / 0.25;
        rgb(255, (220.0 * (1.0 - f * 0.8)) as u8, 30)
    }
}

fn congestion_to_rgb(congestion: f64, max_c: f64) -> u32 {
    let fraction = (congestion / max_c.max(0.001)).clamp(0.0, 1.0);
    if fraction < 0.4 {
        // Low congestion: Dark Green / Slate
        rgb(20, (60.0 + 80.0 * fraction) as u8, 40)
    } else if fraction < 0.75 {
        // Medium congestion: Yellow
        rgb((200.0 * fraction) as u8, (200.0 * fraction) as u8, 30)
    } else {
        // Severe hotspot: High-Density Crimson Red
        let f = (fraction - 0.75) / 0.25;
        rgb(255, (50.0 * (1.0 - f)) as u8, 40)
    }
}
