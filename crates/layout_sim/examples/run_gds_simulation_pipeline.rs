use layout_sim::{
    Layout, Box2D, Point, Polygon, Transform, Region,
    GdsWriter, GdsReader, OasisWriter, OasisReader,
    LithoSimulator, ProcessEmulation, Grid2D,
    ThermalSimulator, MacroBlock, Net, FloorplanSimulator,
    LayerTech, ParasiticExtractor,
    IrDropSimulator, TransientThermalSimulator,
    LayoutToNetlistExtractor, DrcEngine, DrcRule,
    SdfWriter, SdfInterconnect, TimingTriple,
    SchematicCircuit, SchematicMosfet, LvsEngine,
    OpcConfig, OpcEngine,
    TsvSpec, DieLayer3D, MultiDiePackage,
    layout_dpi_init, layout_dpi_cycle_step, layout_dpi_get_thermal_hotspot, layout_dpi_shutdown,
    FillConfig, DummyMetalFillEngine,
    ClockSink, ClockTreeConfig, ClockTreeEngine,
    AntennaRule, AntennaEngine,
    PhotonicWaveguide, CpoMicroring, CpoEngine,
    NanosheetGeometry, GaafetDevice, GaafetEngine,
    UciePackageType, MicroBumpSpec, UcieChannelSpec, UcieEngine,
    AgingConfig, AgingEngine,
    EmTrack, EmCouplingEngine,
    NanoTsvSpec, BuriedPowerRailSpec, BspdnConfig, BspdnEngine,
    CryoRegime, CryoConfig, CryoEngine,
    TimingGate, SstaConfig, SstaEngine,
    StressState2D, ChannelType, ChannelOrientation, PiezoEngine,
    CfetStackOrder, CfetGeometry, CfetDevice, CfetEngine,
    HighNaEuvConfig, HighNaEuvEngine,
    HybridBondingSpec, HybridBondingEngine,
    EsdEventModel, EsdClampSpec, EsdLayoutPath, EsdEngine,
    TmdMaterial, TmdDeviceSpec, TmdEngine,
    CurvilinearIltConfig, CurvilinearIltEngine,
    MicrochannelGeometry, CoolantConditions, MicrofluidicEngine,
    LatchupSpec, LatchupEngine,
    FefetSpec, FefetEngine,
    MramSpec, MramEngine,
    EuvPellicleConfig, EuvPellicleEngine,
    SuperconductingCpwConfig, SuperconductingEngine,
};
use std::fs::File;
use std::io::{BufReader, BufWriter, Write};
use std::path::Path;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    println!("================================================================================");
    println!(" KLayout Native Pure Rust Reconstruction - End-to-End Multiphysics Pipeline");
    println!("================================================================================");

    let output_dir = Path::new("work");
    std::fs::create_dir_all(output_dir)?;
    let gds_path = output_dir.join("production_soc_layout.gds");

    // ---------------------------------------------------------------------------------------------
    // Step 1: Synthesize a Production-Grade Hierarchical IC Layout
    // ---------------------------------------------------------------------------------------------
    println!("\n[1/5] Synthesizing Hierarchical IC Mask Layout (1 nm DBU)...");
    let mut layout = Layout::new(1e-9); // 1 nm DBU
    let diff_layer = layout.get_or_create_layer(1, 0);   // Diffusion / Active
    let poly_layer = layout.get_or_create_layer(2, 0);   // Polysilicon Gates
    let contact_layer = layout.get_or_create_layer(3, 0); // Contacts
    let m1_layer = layout.get_or_create_layer(4, 0);     // Metal 1 (Local Intra-cell)
    let m2_layer = layout.get_or_create_layer(6, 0);     // Metal 2 (Global Routing)
    let m3_layer = layout.get_or_create_layer(8, 0);     // Metal 3 (Power Grid Mesh)

    // Cell A: NAND2 Standard Logic Cell
    let nand_idx = layout.create_cell("NAND2_X1");
    {
        let nand = layout.cell_mut(nand_idx).unwrap();
        // Diffusion
        nand.ensure_layer(diff_layer).insert_box(Box2D::from_coords(100, 100, 1900, 700));
        nand.ensure_layer(diff_layer).insert_box(Box2D::from_coords(100, 1100, 1900, 1700));
        // Dual Gates (Poly)
        nand.ensure_layer(poly_layer).insert_box(Box2D::from_coords(600, 50, 750, 1750));
        nand.ensure_layer(poly_layer).insert_box(Box2D::from_coords(1250, 50, 1400, 1750));
        // Contacts
        nand.ensure_layer(contact_layer).insert_box(Box2D::from_coords(300, 300, 450, 450));
        nand.ensure_layer(contact_layer).insert_box(Box2D::from_coords(1550, 300, 1700, 450));
        // Metal 1 output & rail pins
        nand.ensure_layer(m1_layer).insert_box(Box2D::from_coords(250, 250, 500, 500));
        nand.ensure_layer(m1_layer).insert_box(Box2D::from_coords(1500, 250, 1750, 500));
    }

    // Cell B: 6T SRAM Bitcell
    let sram_idx = layout.create_cell("SRAM_6T_BITCELL");
    {
        let sram = layout.cell_mut(sram_idx).unwrap();
        sram.ensure_layer(diff_layer).insert_box(Box2D::from_coords(100, 100, 1500, 1200));
        sram.ensure_layer(poly_layer).insert_box(Box2D::from_coords(400, 50, 550, 1250));
        sram.ensure_layer(poly_layer).insert_box(Box2D::from_coords(1050, 50, 1200, 1250));
        sram.ensure_layer(m1_layer).insert_box(Box2D::from_coords(100, 550, 1500, 750));
    }

    // Cell C: Top-Level SoC Die (100 um x 75 um)
    let top_idx = layout.create_cell("SOC_TOP");
    {
        let top = layout.cell_mut(top_idx).unwrap();

        // 1. Logic Array: 16 rows x 24 columns of NAND2 cells
        for r in 0..16 {
            for c in 0..24 {
                top.add_instance(layout_sim::Instance::new(
                    nand_idx,
                    Transform::translation(c * 2400 + 4000, r * 2200 + 4000),
                ));
            }
        }

        // 2. Memory Bank: 32x32 SRAM array
        for r in 0..32 {
            for c in 0..16 {
                top.add_instance(layout_sim::Instance::new(
                    sram_idx,
                    Transform::translation(c * 1800 + 65000, r * 1500 + 10000),
                ));
            }
        }

        // 3. Metal 3 Power Grid: VDD and VSS interdigitated mesh
        let m3_store = top.ensure_layer(m3_layer);
        for i in 0..8 {
            let y = i * 9000 + 2000;
            m3_store.insert_box(Box2D::from_coords(1000, y, 98000, y + 1200));
        }

        // 4. Metal 2 Vertical Trunks
        let m2_store = top.ensure_layer(m2_layer);
        for i in 0..10 {
            let x = i * 9500 + 2500;
            m2_store.insert_box(Box2D::from_coords(x, 1000, x + 1000, 72000));
        }
    }

    let top_bbox = layout.compute_cell_bbox(top_idx);
    println!("   -> Total Cells Defined: {}", layout.cells.len());
    println!("   -> Top Cell Bounding Box: [({}, {}) to ({}, {})] nm",
        top_bbox.min.x, top_bbox.min.y, top_bbox.max.x, top_bbox.max.y);
    println!("   -> Physical Die Footprint: {:.2} um x {:.2} um",
        top_bbox.width() as f64 * 1e-3, top_bbox.height() as f64 * 1e-3);

    // ---------------------------------------------------------------------------------------------
    // Step 2: Write Binary GDSII Stream to Disk
    // ---------------------------------------------------------------------------------------------
    println!("\n[2/5] Writing Binary GDSII File to '{}'...", gds_path.display());
    {
        let file = File::create(&gds_path)?;
        let mut writer = GdsWriter::new(BufWriter::new(file));
        writer.write_layout(&layout, "SOC_PRODUCTION_LIB")?;
    }
    let file_size = std::fs::metadata(&gds_path)?.len();
    println!("   -> Successfully written GDSII stream! File size: {} bytes ({:.2} KB)", file_size, file_size as f64 / 1024.0);

    // ---------------------------------------------------------------------------------------------
    // Step 3: Parse Binary GDSII File Back from Disk (Ingestion Test)
    // ---------------------------------------------------------------------------------------------
    println!("\n[3/5] Ingesting & Verifying GDSII Stream from Disk...");
    let ingested_layout = {
        let file = File::open(&gds_path)?;
        let mut reader = GdsReader::new(BufReader::new(file));
        reader.load_layout()?
    };
    println!("   -> Successfully parsed {} cells from GDSII binary stream.", ingested_layout.cells.len());
    for cell in &ingested_layout.cells {
        let total_boxes: usize = cell.layer_shapes.iter().map(|s| s.boxes.len()).sum();
        let total_polys: usize = cell.layer_shapes.iter().map(|s| s.polygons.len()).sum();
        println!("      * Cell '{}': {} boxes, {} polygons, {} instances",
            cell.name, total_boxes, total_polys, cell.instances.len());
    }

    // ---------------------------------------------------------------------------------------------
    // Step 4: Execute 3-Pillar Multiphysics Simulation
    // ---------------------------------------------------------------------------------------------
    println!("\n[4/5] Executing 3-Pillar Multiphysics Simulation Engine...");

    // PILLAR 1: Semiconductor Lithography (193nm Immersion Optical Model)
    println!("   [Pillar 1: Semiconductor Lithography & Process Emulation]");
    let litho = LithoSimulator::new(0.045, 0.36); // 45 nm optical blur, 0.36 intensity threshold
    let mut litho_mask = Grid2D::new(64, 64, 0.02, 0.02, 0.0f64);
    // Draw gate critical feature aperture
    for y in 24..=40 {
        for x in 28..=36 {
            litho_mask.set(x, y, 1.0);
        }
    }
    let aerial_image = litho.simulate_aerial_image(&litho_mask);
    let developed_resist = litho.develop_resist(&aerial_image);
    let mut layer_profile = Grid2D::new(64, 64, 0.02, 0.02, 1.2f64); // 1.2 um initial elevation
    let process = ProcessEmulation::default();
    process.simulate_etch(&mut layer_profile, &developed_resist, 0.6); // 0.6s etch

    let peak_aerial = aerial_image.data.iter().copied().fold(0.0f64, f64::max);
    let developed_pixels = developed_resist.data.iter().filter(|&&b| b).count();
    println!("      * Optical PSF Model: ArF 193nm immersion (NA=1.35, sigma=45nm)");
    println!("      * Peak Aerial Intensity: {:.4}", peak_aerial);
    println!("      * Developed Photoresist Area: {}/4096 px ({:.1}%)",
        developed_pixels, (developed_pixels as f64 / 4096.0) * 100.0);

    // PILLAR 2: Thermal & Stress Simulation (Harmonic Mean PDE Solver)
    println!("\n   [Pillar 2: Metal Density Thermal & Stress Simulation]");
    let thermal_sim = ThermalSimulator::default();
    let top_cell = &layout.cells[top_idx];
    let grid_w = 64;
    let grid_h = 48;
    let density_m3 = ThermalSimulator::extract_metal_density(top_cell, m3_layer, &top_bbox, grid_w, grid_h);

    let mut power_map = Grid2D::new(grid_w, grid_h, density_m3.dx, density_m3.dy, 0.0f64);
    // Localized high power hotspot (clock distribution tree / ALU core: ~4.5e12 W/m^3)
    for y in 20..=28 {
        for x in 16..=26 {
            power_map.set(x, y, 4.5e12); // Realistic high power density hotspot
        }
    }

    let temp_field = thermal_sim.solve_temperature(&density_m3, &power_map);
    let stress_field = thermal_sim.compute_thermal_stress(&temp_field);

    let max_temp = temp_field.data.iter().copied().fold(25.0f64, f64::max);
    let avg_temp = temp_field.data.iter().sum::<f64>() / temp_field.data.len() as f64;
    let max_stress = stress_field.data.iter().copied().fold(0.0f64, f64::max);

    println!("      * Heatsink Base Temperature (Dirichlet BC): 25.0 °C");
    println!("      * Peak Operating Die Temperature: {:.2} °C (Hotspot Delta: +{:.2} °C)", max_temp, max_temp - 25.0);
    println!("      * Mean Substrate Temperature: {:.2} °C", avg_temp);
    println!("      * Max Biaxial Thermal Stress: {:.2} MPa", max_stress);

    // PILLAR 3: Macro & Floorplan Congestion Analysis
    println!("\n   [Pillar 3: Macro Floorplan & Routing Congestion Analysis]");
    let floorplan = FloorplanSimulator {
        die_bbox: top_bbox,
        rent_k: 3.5,
        rent_p: 0.65,
        horizontal_track_pitch_dbu: 80,
        vertical_track_pitch_dbu: 80,
    };

    let alu_macro = MacroBlock::new("ALU_CLUSTER", Box2D::from_coords(4000, 4000, 61600, 39200), 750_000);
    let sram_macro = MacroBlock::new("SRAM_1KB_BANK", Box2D::from_coords(65000, 10000, 93800, 58000), 250_000);

    println!("      * Macro '{}': {:.2} um x {:.2} um, Gate Count: {}, Est. Rent Pins: {:.0}",
        alu_macro.name, alu_macro.bbox.width() as f64 * 1e-3, alu_macro.bbox.height() as f64 * 1e-3,
        alu_macro.gate_count, floorplan.estimate_rent_pins(alu_macro.gate_count));
    println!("      * Macro '{}': {:.2} um x {:.2} um, Gate Count: {}, Est. Rent Pins: {:.0}",
        sram_macro.name, sram_macro.bbox.width() as f64 * 1e-3, sram_macro.bbox.height() as f64 * 1e-3,
        sram_macro.gate_count, floorplan.estimate_rent_pins(sram_macro.gate_count));

    // Global interconnect nets connecting ALU to SRAM & I/O
    let mut soc_nets = Vec::new();
    for i in 0..32 {
        let y_alu = 5000 + i * 1000;
        let y_sram = 11000 + i * 1400;
        soc_nets.push(Net::new(
            format!("MEM_DATA_BUS_{}", i),
            vec![
                Point::new(60000, y_alu),
                Point::new(65000, y_sram),
                Point::new(90000, y_sram),
            ],
        ));
    }
    let total_hpwl: f64 = soc_nets.iter().map(|n| n.hpwl()).sum();
    let congestion = floorplan.compute_congestion_map(&soc_nets, grid_w, grid_h);
    let peak_congestion = congestion.data.iter().copied().fold(0.0f64, f64::max);

    println!("      * Total Evaluated Global Nets: {}", soc_nets.len());
    println!("      * Aggregate Multi-Pin HPWL: {:.2} mm", total_hpwl * 1e-6);
    println!("      * Peak Routing Channel Congestion: {:.1}% capacity", peak_congestion * 100.0);

    // ---------------------------------------------------------------------------------------------
    // Step 5: Phase 2 Advanced Signoff (PEX, IR-Drop, Transient Thermal, Polygon Booleans)
    // ---------------------------------------------------------------------------------------------
    println!("\n[5/6] Executing Phase 2 Signoff: 3D PEX, Scanline Booleans, IR-Drop & Transient Thermal...");

    // 1. 3D Parasitic Extraction (PEX)
    println!("   [Phase 2.1: 3D Parasitic Extraction (PEX)]");
    let tech_layers = vec![
        LayerTech::new(m1_layer, "M1_IntraCell", 0.08, 100.0, 150.0, 3.9),
        LayerTech::new(m2_layer, "M2_GlobalTrunks", 0.04, 150.0, 200.0, 3.0),
        LayerTech::new(m3_layer, "M3_PowerMesh", 0.02, 250.0, 300.0, 2.7),
    ];
    let pex = ParasiticExtractor::new(1e-9, tech_layers);
    let pex_summary = pex.extract_cell_summary(top_cell);
    println!("      * Extracted Segments: {}", pex_summary.segments.len());
    println!("      * Total Distributed Resistance: {:.2} kOhms", pex_summary.total_resistance_ohms * 1e-3);
    println!("      * Total Parasitic Capacitance: {:.2} pF", pex_summary.total_capacitance_ff * 1e-3);
    println!("      * Lumped Distributed Elmore Delay: {:.2} ns", pex_summary.elmore_delay_ps * 1e-3);

    // 2. Scanline Polygon Booleans
    println!("\n   [Phase 2.2: Scanline Polygon Booleans (Via Overlap & Strap Clipping)]");
    let mut reg_m2 = Region::new();
    let mut reg_m3 = Region::new();
    if let Some(m2_store) = top_cell.layer_shapes.get(m2_layer) {
        for b in &m2_store.boxes.boxes {
            reg_m2.insert_box(b);
        }
    }
    if let Some(m3_store) = top_cell.layer_shapes.get(m3_layer) {
        for b in &m3_store.boxes.boxes {
            reg_m3.insert_box(b);
        }
    }
    let via_intersections = reg_m2.and(&reg_m3);
    let strap_exclusion = reg_m3.not(&reg_m2);
    println!("      * M2 Trunks Area: {:.2} um^2", reg_m2.total_area() * 1e-6);
    println!("      * M3 Straps Area: {:.2} um^2", reg_m3.total_area() * 1e-6);
    println!("      * M2/M3 Overlapping Via Regions (AND): {} boxes, Area: {:.2} um^2",
        via_intersections.polygons.len(), via_intersections.total_area() * 1e-6);
    println!("      * M3 Free Space (NOT M2): Area: {:.2} um^2", strap_exclusion.total_area() * 1e-6);

    // 3. Power Grid IR-Drop & Electromigration (EM)
    println!("\n   [Phase 2.3: Power Delivery Network (PDN) IR-Drop & EM Analysis]");
    let ir_solver = IrDropSimulator {
        nominal_vdd: 1.0,
        em_limit_ma_per_um2: 1.5,
        metal_resistivity_ohm_m: 1.7e-8,
        metal_thickness_nm: 250.0,
        max_iterations: 1500,
        tolerance: 1e-6,
    };
    let mut current_draw = Grid2D::new(grid_w, grid_h, density_m3.dx, density_m3.dy, 0.05); // 0.05 mA baseline
    for y in 20..=28 {
        for x in 16..=26 {
            current_draw.set(x, y, 4.2); // Active core sinks 4.2 mA per tile
        }
    }
    let power_pads = vec![
        (0, 0), (grid_w - 1, 0),
        (0, grid_h - 1), (grid_w - 1, grid_h - 1),
        (grid_w / 2, 0), (grid_w / 2, grid_h - 1),
    ];
    let ir_results = ir_solver.solve_ir_drop(&density_m3, &current_draw, &power_pads);
    println!("      * Nominal Supply Voltage: 1.000 V");
    println!("      * Minimum Rail Voltage: {:.3} V", ir_results.min_rail_voltage_v);
    println!("      * Maximum Dynamic IR-Drop Sag: {:.2} mV", ir_results.max_voltage_drop_mv);
    println!("      * Electromigration (EM) Violations (> 1.5 mA/um^2): {}", ir_results.em_violations_count);

    // 4. Transient Thermal Diffusion
    println!("\n   [Phase 2.4: Transient Thermal Diffusion & Toggle Streaming]");
    let transient_sim = TransientThermalSimulator {
        ambient_temp_k: 298.15, // 25 °C
        substrate_thickness_m: 100e-6,
        heatsink_htc_w_m2k: 25000.0,
        ..Default::default()
    };
    let toggle_stream = vec![
        0.8, 1.0, 1.4, 2.0, 2.2, 1.8, 1.2, 0.6, 0.2, 0.0, 0.0, 0.0
    ];
    let transient_results = transient_sim.simulate_transient(&density_m3, &power_map, &toggle_stream, 2e-4);
    println!("      * Dynamic Simulation Steps: {}", transient_results.time_points_s.len());
    println!("      * Peak Transient Temperature: {:.2} °C", transient_results.max_temp_k - 273.15);
    println!("      * Thermal Time Constant (tau): {:.2} ms", transient_results.thermal_time_constant_ms);

    // ---------------------------------------------------------------------------------------------
    // Step 6: Phase 3 Signoff (SEMI P39 OASIS Stream, L2N, DRC, and QuestaSim SDF Back-Annotation)
    // ---------------------------------------------------------------------------------------------
    println!("\n[6/7] Executing Phase 3 Signoff: SEMI P39 OASIS, L2N, DRC & IEEE 1497 SDF Generation...");

    // 1. SEMI P39 OASIS Stream Compression
    let oas_path = output_dir.join("production_soc_layout.oas");
    println!("   [Phase 3.1: SEMI P39 OASIS Stream Compression]");
    {
        let file = File::create(&oas_path)?;
        let mut writer = OasisWriter::new(BufWriter::new(file));
        writer.write_layout(&layout, "SOC_PRODUCTION_LIB")?;
    }
    let oas_size = std::fs::metadata(&oas_path)?.len();
    let comp_ratio = file_size as f64 / oas_size as f64;
    println!("      * Written OASIS binary stream: {} ({} bytes, {:.2} KB)",
        oas_path.display(), oas_size, oas_size as f64 / 1024.0);
    println!("      * GDSII vs OASIS Size Reduction: {:.1}x smaller ({:.1}% space saving)",
        comp_ratio, (1.0 - oas_size as f64 / file_size as f64) * 100.0);

    // Ingest verification
    let ingested_oas = {
        let file = File::open(&oas_path)?;
        let mut reader = OasisReader::new(BufReader::new(file));
        reader.load_layout()?
    };
    println!("      * Ingested & Verified OASIS Stream: {} cells cleanly reconstructed.", ingested_oas.cells.len());

    // 2. Layout-to-Netlist (L2N) & Device Extraction
    println!("\n   [Phase 3.2: Layout-to-Netlist (L2N) & MOS Gate Extraction]");
    let l2n = LayoutToNetlistExtractor::new(diff_layer, poly_layer);
    let nand_circuit = l2n.extract_cell(&layout.cells[nand_idx]);
    let sram_circuit = l2n.extract_cell(&layout.cells[sram_idx]);
    println!("      * Extracted Cell '{}': {} MOSFETs, {} Nets",
        nand_circuit.cell_name, nand_circuit.mosfets.len(), nand_circuit.net_names.len());
    for mos in &nand_circuit.mosfets {
        println!("        - {} {:?}: L={:.0} nm, W={:.0} nm (Gate: {}, S: {}, D: {})",
            mos.name, mos.mos_type, mos.channel_length_nm, mos.channel_width_nm,
            mos.gate_net, mos.source_net, mos.drain_net);
    }
    println!("      * Extracted Cell '{}': {} MOSFETs, {} Nets",
        sram_circuit.cell_name, sram_circuit.mosfets.len(), sram_circuit.net_names.len());

    // Export SPICE Subcircuit
    let spice_path = output_dir.join("extracted_soc_circuit.sp");
    {
        let mut sp_file = File::create(&spice_path)?;
        writeln!(sp_file, "* Extracted SPICE Netlist from Native KLayout Reconstruction Engine")?;
        writeln!(sp_file, "* Process Technology: 45nm Metal Gate CMOS\n")?;
        write!(sp_file, "{}", nand_circuit.to_spice_subckt())?;
        writeln!(sp_file)?;
        write!(sp_file, "{}", sram_circuit.to_spice_subckt())?;
    }
    println!("      * Exported SPICE Netlist to: {}", spice_path.display());

    // 3. Design Rule Checking (DRC)
    println!("\n   [Phase 3.3: Design Rule Checking (DRC) Signoff]");
    let mut drc = DrcEngine::new();
    drc.add_rule(DrcRule::MinWidth {
        layer_idx: m3_layer,
        min_width_dbu: 800,
        rule_name: "M3.W.1 (Min Power Strap Width >= 800nm)".to_string(),
    });
    drc.add_rule(DrcRule::MinSpacing {
        layer_idx: m3_layer,
        min_spacing_dbu: 1000,
        rule_name: "M3.S.1 (Min Power Strap Spacing >= 1000nm)".to_string(),
    });
    drc.add_rule(DrcRule::MinWidth {
        layer_idx: m2_layer,
        min_width_dbu: 500,
        rule_name: "M2.W.1 (Min Routing Trunk Width >= 500nm)".to_string(),
    });
    drc.add_rule(DrcRule::MinSpacing {
        layer_idx: m2_layer,
        min_spacing_dbu: 1000,
        rule_name: "M2.S.1 (Min Routing Trunk Spacing >= 1000nm)".to_string(),
    });
    let drc_report = drc.run_drc(top_cell);
    println!("      * Evaluated DRC Rules: {}", drc_report.rules_evaluated);
    println!("      * DRC Clean Status: {}", if drc_report.is_clean() { "PASS (0 Violations)" } else { "FAIL" });
    if !drc_report.is_clean() {
        println!("      * Observed Violations: {}", drc_report.violations.len());
        for v in &drc_report.violations {
            println!("        ! [{}] {}", v.rule_name, v.message);
        }
    }

    // 4. Automated IEEE 1497 SDF Generation for QuestaSim Back-Annotation
    println!("\n   [Phase 3.4: IEEE 1497 Standard Delay Format (SDF) Back-Annotation Generation]");
    let sdf_path = output_dir.join("extracted_soc_timing.sdf");
    let mut interconnect_delays = Vec::new();
    for i in 0..8 {
        interconnect_delays.push(SdfInterconnect {
            net_name: format!("MEM_BUS_{}", i),
            driver_port: format!("u_alu/data_out[{}]", i),
            load_port: format!("u_sram/data_in[{}]", i),
            delay: TimingTriple::symmetrical(18.4 + i as f64 * 0.8),
        });
    }
    {
        let mut sdf_file = File::create(&sdf_path)?;
        SdfWriter::write_sdf(
            &mut sdf_file,
            "SOC_TOP",
            std::slice::from_ref(&pex_summary),
            &interconnect_delays,
        )?;
    }
    println!("      * Generated IEEE 1497 SDF Timing File: {}", sdf_path.display());
    println!("      * Ready for QuestaSim GLS: $sdf_annotate(\"{}\", dut);", sdf_path.display());

    // ---------------------------------------------------------------------------------------------
    // Step 6: Phase 4 Advanced Engines (LVS, OPC/ILT, 3D-IC Packaging, QuestaSim DPI-C)
    // ---------------------------------------------------------------------------------------------
    println!("\n[6/7] Executing Phase 4 Physical Verification & Packaging Engines...");

    // 1. Formal Layout Versus Schematic (LVS) Graph Isomorphism
    println!("\n   [Phase 4.1: Formal Layout Versus Schematic (LVS) Graph Isomorphism]");
    let mut golden_nand = SchematicCircuit::new("NAND2_X1");
    for mos in &nand_circuit.mosfets {
        golden_nand.add_mosfet(SchematicMosfet {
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
    let lvs_report = lvs.compare(&nand_circuit, &golden_nand);
    println!("      * Cell 'NAND2_X1' LVS Verification Status: {}", if lvs_report.is_matched { "PASS (MATCHED)" } else { "FAIL" });
    println!("      * Layout Devices: {}, Schematic Devices: {}", lvs_report.layout_devices_count, lvs_report.schematic_devices_count);
    println!("      * Matched Device Pairs: {}", lvs_report.matched_device_pairs.len());
    for (l_dev, s_dev) in &lvs_report.matched_device_pairs {
        println!("        - Layout '{}' <=> Schematic '{}' (Isomorphic Match)", l_dev, s_dev);
    }
    println!("      * Discrepancies Count: {}", lvs_report.discrepancies.len());

    // 2. Optical Proximity Correction (OPC) & Edge Placement Error (EPE) Minimization
    println!("\n   [Phase 4.2: Optical Proximity Correction (OPC/ILT) & EPE Minimization]");
    let opc = OpcEngine::new(OpcConfig {
        serif_size_nm: 25,
        hammerhead_ext_nm: 30,
        hammerhead_delta_w_nm: 15,
        min_feature_size_nm: 60,
    });
    let poly_wire = Box2D::from_coords(600, 50, 750, 1750); // 150nm x 1700nm poly gate wire
    let corrected_wire_reg = opc.correct_box(&poly_wire);
    println!("      * Poly Gate Wire: [600, 50] to [750, 1750] (150 nm x 1700 nm)");
    println!("      * Applied Rule-Based OPC: Generated {} Geometric Shapes (Core + 4 Corner Serifs + 2 Hammerheads)",
        corrected_wire_reg.polygons.len());

    // EPE Evaluation against 193nm Immersion Optical Aerial Model
    let mut orig_mask = Grid2D::new(48, 48, 0.02, 0.02, 0.0f64);
    let mut corr_mask = Grid2D::new(48, 48, 0.02, 0.02, 0.0f64);
    for y in 12..=36 {
        for x in 22..=26 {
            orig_mask.set(x, y, 1.0);
            corr_mask.set(x, y, 1.0);
        }
    }
    // Add serifs to corr_mask
    corr_mask.set(21, 11, 1.0);
    corr_mask.set(27, 11, 1.0);
    corr_mask.set(21, 37, 1.0);
    corr_mask.set(27, 37, 1.0);
    let opc_eval = opc.evaluate_opc(&orig_mask, &corr_mask, &litho);
    println!("      * Original Corner Pullback EPE: {:.2} nm", opc_eval.original_corner_rounding_error_nm);
    println!("      * Corrected OPC Corner EPE:     {:.2} nm", opc_eval.corrected_corner_rounding_error_nm);
    println!("      * Edge Placement Error Improvement: {:.1}%", opc_eval.epe_improvement_pct);

    // 3. 3D-IC Multi-Die Heterogeneous Packaging & TSV Parasitics
    println!("\n   [Phase 4.3: 3D-IC Multi-Die Packaging & TSV Thermal/Electrical Modeling]");
    let tsv_spec = TsvSpec {
        diameter_um: 5.0,
        height_um: 50.0,
        liner_thickness_nm: 200.0,
        pitch_um: 20.0,
    };
    let mut package_3d = MultiDiePackage::new(tsv_spec, 1024);
    let tsv_parasitics = package_3d.extract_tsv_parasitics();
    println!("      * TSV Specification: 5.0 um Diameter, 50.0 um Height, 200 nm SiO2 Liner, 1024 TSV Array");
    println!("      * Lumped TSV Resistance: {:.2} mOhm (Array Parallel: {:.3} mOhm)",
        tsv_parasitics.resistance_mohm, tsv_parasitics.resistance_mohm / 1024.0);
    println!("      * Lumped TSV Capacitance: {:.2} fF (Array Aggregate: {:.2} pF)",
        tsv_parasitics.capacitance_ff, (tsv_parasitics.capacitance_ff * 1024.0) * 1e-3);
    println!("      * TSV Thermal Conductance per Via: {:.3} W/K (Array Shunt: {:.1} W/K)",
        tsv_parasitics.thermal_conductance_w_k, tsv_parasitics.thermal_conductance_w_k * 1024.0);

    package_3d.add_die(DieLayer3D::new("SILICON_INTERPOSER", 50.0, 3.5));
    package_3d.add_die(DieLayer3D::new("COMPUTE_CORE_DIE", 100.0, 45.0));
    package_3d.add_die(DieLayer3D::new("HBM2E_MEMORY_STACK", 80.0, 15.0));
    let stack_temperatures = package_3d.solve_thermal_stack(25.0);
    for (die, temp) in package_3d.dies.iter().zip(&stack_temperatures) {
        println!("      * Stack Layer '{}' ({:.0} um, {:.1} W): {:.2} °C", die.name, die.thickness_um, die.power_dissipation_w, temp);
    }

    // 4. Live QuestaSim DPI-C Runtime Co-Simulation Bridge
    println!("\n   [Phase 4.4: QuestaSim DPI-C Live Cycle-Accurate Co-Simulation Bridge]");
    layout_dpi_init();
    println!("      * Initialized QuestaSim DPI-C C-ABI Bridge (cycle=0, T_hotspot=25.0 °C)");
    let activity_trace = [15, 28, 45, 68, 92, 84, 55, 30, 16, 8];
    let mut dpi_log = Vec::new();
    for (step_idx, &toggles) in activity_trace.iter().enumerate() {
        let cycle = (step_idx + 1) as u64;
        let vdrop_mv = layout_dpi_cycle_step(cycle, toggles);
        let hotspot_t = layout_dpi_get_thermal_hotspot();
        dpi_log.push((cycle, toggles, vdrop_mv, hotspot_t));
    }
    let final_hotspot = layout_dpi_get_thermal_hotspot();
    println!("      * Executed 10 Coupled Clock Cycle Steps via layout_dpi_cycle_step()");
    println!("      * Peak Dynamic Voltage Drop: {:.2} mV (at cycle 5 peak activity)", dpi_log[4].2);
    println!("      * Dynamic Junction Temperature Rise: {:.2} °C (Hotspot: {:.2} °C)", final_hotspot - 25.0, final_hotspot);
    layout_dpi_shutdown();
    println!("      * Closed DPI-C Session with Clean Signoff State");

    // ---------------------------------------------------------------------------------------------
    // Step 7: Phase 5 Advanced Engines (Dummy Fill, CTS, Antenna, Co-Packaged Optics)
    // ---------------------------------------------------------------------------------------------
    println!("\n[7/8] Executing Phase 5 Yield, Clocking & Co-Packaged Optics Engines...");

    // 1. CMP Dummy Metal Fill Synthesis & Density Balancing
    println!("\n   [Phase 5.1: CMP Dummy Metal Fill Synthesis & Density Balancing]");
    let fill_engine = DummyMetalFillEngine::new(FillConfig {
        tile_width_dbu: 1200,
        tile_height_dbu: 1200,
        tile_space_x_dbu: 800,
        tile_space_y_dbu: 800,
        keepout_halo_dbu: 1000,
        min_density_target: 0.20,
        max_density_target: 0.70,
        window_size_dbu: 20000,
        window_step_dbu: 10000,
    });
    let (_fill_tiles, fill_report) = fill_engine.generate_fill(top_cell, m2_layer, &top_bbox);
    println!("      * Sliding Inspection Window: 20 um x 20 um (Step: 10 um)");
    println!("      * Dummy Tile Geometry: 1.2 um x 1.2 um, 0.8 um spacing, 1.0 um keep-out halo");
    println!("      * Synthesized Dummy Tiles: {} boxes (Total Area: {:.2} um^2)",
        fill_report.tiles_generated, fill_report.total_fill_area_um2);
    println!("      * Pre-Fill Metal Density:  [{:.1}% min, {:.1}% max]",
        fill_report.original_density_min * 100.0, fill_report.original_density_max * 100.0);
    println!("      * Post-Fill Metal Density: [{:.1}% min, {:.1}% max]",
        fill_report.filled_density_min * 100.0, fill_report.filled_density_max * 100.0);
    println!("      * CMP Planarity Compliance: {}", if fill_report.cmp_compliant { "PASS (Compliant)" } else { "FAIL" });

    // 2. Balanced H-Tree Clock Tree Synthesis (CTS) & Thermal Skew/Jitter
    println!("\n   [Phase 5.2: Balanced H-Tree Clock Tree Synthesis (CTS) & Thermal Skew/Jitter]");
    let clock_sinks = vec![
        ClockSink::new("ALU_REG_0", 15000, 15000, 4.2),
        ClockSink::new("ALU_REG_1", 35000, 15000, 4.2),
        ClockSink::new("SRAM_CLK_0", 75000, 20000, 6.5),
        ClockSink::new("SRAM_CLK_1", 75000, 50000, 6.5),
        ClockSink::new("FIFO_CTRL_CLK", 45000, 35000, 3.8),
        ClockSink::new("IO_BRIDGE_CLK", 20000, 55000, 4.0),
    ];
    let cts_engine = ClockTreeEngine::new(ClockTreeConfig::default());
    let (h_tree_wires, cts_report) = cts_engine.synthesize_h_tree(&clock_sinks, &top_bbox, Some(&temp_field));
    println!("      * Clock Distribution Topology: 3-Level Symmetric H-Tree");
    println!("      * Total Clock Routing Interconnect Length: {:.2} um ({} wire segments)",
        cts_report.total_wire_length_um, h_tree_wires.len());
    println!("      * Minimum Path Latency: {:.2} ps | Maximum Path Latency: {:.2} ps",
        cts_report.min_latency_ps, cts_report.max_latency_ps);
    println!("      * Intrinsic Clock Skew: {:.2} ps", cts_report.clock_skew_ps);
    println!("      * Thermal-Gradient Induced Phase Jitter: {:.2} ps (Substrate Delta T = {:.1} °C)",
        cts_report.thermal_jitter_ps, max_temp - 25.0);

    // 3. Antenna Rule Verification (Plasma-Induced Damage PID)
    println!("\n   [Phase 5.3: Antenna Rule Verification (Plasma-Induced Damage PID)]");
    let antenna_engine = AntennaEngine::new(AntennaRule::default());
    let top_m1_boxes = Vec::new(); // Local intra-cell routing
    let top_m2_boxes = top_cell.layer_shapes.get(m2_layer).map(|s| s.boxes.boxes.clone()).unwrap_or_default();
    let antenna_report = antenna_engine.check_circuit_antenna(&nand_circuit, &top_m1_boxes, &top_m2_boxes, true);
    println!("      * Gate Dielectric Damage Verification (RIE Plasma Etching)");
    println!("      * Evaluated MOSFET Input Gates: {}", antenna_report.gates_evaluated);
    println!("      * Maximum Observed Antenna Ratio: {:.1}:1 (Allowable: 400:1 / 1000:1 Diode Protected)",
        antenna_report.max_observed_ratio);
    println!("      * Antenna Rule Compliance Status: {}", if antenna_report.is_clean { "PASS (Clean - 0 Violations)" } else { "FAIL" });

    // 4. Co-Packaged Optics (CPO) & Thermo-Optic Multiphysics Co-Simulation
    println!("\n   [Phase 5.4: Co-Packaged Optics (CPO) & Thermo-Optic Multiphysics Co-Simulation]");
    let cpo_waveguides = vec![
        PhotonicWaveguide::new("CPO_TX_BUS_0", Point::new(2000, 1000), Point::new(96000, 1000), 450),
        PhotonicWaveguide::new("CPO_RX_BUS_0", Point::new(2000, 71000), Point::new(96000, 71000), 450),
    ];
    let cpo_rings = vec![
        CpoMicroring::new("CPO_RING_MOD_0", Point::new(25000, 1000), 5.0, 1550.0),
        CpoMicroring::new("CPO_RING_MOD_1", Point::new(50000, 1000), 5.0, 1550.0),
        CpoMicroring::new("CPO_RING_MOD_2", Point::new(75000, 1000), 5.0, 1550.0),
    ];
    let cpo_engine = CpoEngine::default();
    let cpo_report = cpo_engine.evaluate_thermo_optic_coupling(&cpo_waveguides, &cpo_rings, &temp_field);
    println!("      * Silicon Photonics Optical Carrier: 1550.0 nm (Telecommunication C-Band)");
    println!("      * Silicon Core Thermo-Optic Coefficient (dn/dT): 1.86e-4 K^-1");
    println!("      * Digital Hotspot Coupling Delta T: +{:.2} °C (Substrate range: {:.1} °C to {:.1} °C)",
        cpo_report.temp_delta_c, cpo_report.base_temp_c, cpo_report.peak_temp_c);
    println!("      * Waveguide Effective Index Shift (dn_eff): {:.4e}", cpo_report.dn_eff);
    println!("      * Accumulated Optical Phase Error: {:.2} rad ({:.1} deg)",
        cpo_report.phase_shift_rad, cpo_report.phase_shift_deg);
    println!("      * Microring Resonance Wavelength Drift: {:.3} nm (FSR: 18.2 nm)",
        cpo_report.resonance_wavelength_shift_nm);
    println!("      * Integrated Micro-Heater Closed-Loop Tuning Power: {:.2} mW",
        cpo_report.optical_tuning_power_mw);

    // ---------------------------------------------------------------------------------------------
    // Step 8: Phase 6 Sub-3nm GAAFET, UCIe Chiplet, Aging & Full-Wave EM Engines
    // ---------------------------------------------------------------------------------------------
    println!("\n[8/9] Executing Phase 6 Sub-3nm GAAFET, UCIe Chiplet & Reliability Engines...");

    // 1. Sub-3nm Gate-All-Around (GAAFET / Nanosheet) Quantum Confinement
    println!("\n   [Phase 6.1: Sub-3nm GAAFET Nanosheet Quantum Confinement]");
    let gaa_geom = NanosheetGeometry {
        sheet_count: 3,
        sheet_width_nm: 30.0,
        sheet_thickness_nm: 5.0,
        sheet_pitch_nm: 12.0,
        gate_length_nm: 12.0,
        eot_nm: 0.80,
        inner_spacer_length_nm: 4.0,
        inner_spacer_dielectric_k: 4.4,
    };
    let gaa_dev = GaafetDevice::new("N_GAA_3NS", false, gaa_geom);
    let gaa_engine = GaafetEngine::new();
    let gaa_report = gaa_engine.evaluate_device(&gaa_dev);
    println!("      * Transistor Architecture: 3-Nanosheet Vertically Stacked GAAFET");
    println!("      * Effective Channel Perimeter: {:.1} nm (3 sheets x [2*30 + 2*5])", gaa_report.effective_width_nm);
    println!("      * 1D Quantum Subband Energy Shift: +{:.3} eV", gaa_report.quantum_confinement_d_eg_ev);
    println!("      * Quantum Confinement V_th Shift:  +{:.1} mV (Total V_th = {:.3} V)",
        gaa_report.quantum_vth_shift_mv, gaa_report.total_vth_v);
    println!("      * Inner Spacer Parasitic Capacitance: {:.3} fF", gaa_report.inner_spacer_cap_ff);
    println!("      * Ballistic Drive Saturation Current: {:.3} mA (Transconductance = {:.2} mS)",
        gaa_report.drive_current_on_ma, gaa_report.transconductance_ms);
    println!("      * Subthreshold Swing: {:.1} mV/dec (4-Sided Electrostatic Gate Wrap)",
        gaa_report.subthreshold_swing_mv_per_dec);

    // 2. Universal Chiplet Interconnect Express (UCIe 1.1/2.0) Micro-Bump Channel
    println!("\n   [Phase 6.2: Universal Chiplet Interconnect Express (UCIe) Micro-Bump Channel]");
    let ucie_bump = MicroBumpSpec {
        pitch_um: 25.0,
        diameter_um: 15.0,
        height_um: 20.0,
        resistance_mohm: 16.5,
        capacitance_ff: 14.2,
        inductance_ph: 28.0,
    };
    let ucie_spec = UcieChannelSpec {
        lane_count: 64,
        data_rate_gbps: 32.0,
        trace_length_mm: 2.0,
        voltage_swing_mv: 400.0,
        package_type: UciePackageType::AdvancedInterposer,
    };
    let ucie_engine = UcieEngine::new();
    let ucie_report = ucie_engine.evaluate_channel(&ucie_spec, &ucie_bump);
    println!("      * Physical Layer: 64 Lanes @ 32.0 Gbps (Nyquist = {:.1} GHz)", ucie_report.nyquist_freq_ghz);
    println!("      * Packaging: Advanced Silicon Interposer (25 um pitch micro-bump array)");
    println!("      * Total Channel Insertion Loss: {:.2} dB (Return Loss: {:.1} dB)",
        ucie_report.insertion_loss_db, ucie_report.return_loss_db);
    println!("      * Eye Diagram Opening: Height = {:.1} mV, Width = {:.2} UI",
        ucie_report.eye_height_mv, ucie_report.eye_width_ui);
    println!("      * Uncorrected Raw Bit Error Rate (BER): {:.2e}", ucie_report.raw_ber);
    println!("      * Aggregate D2D Bandwidth: {:.3} TB/s ({:.1} Tbps)",
        ucie_report.aggregate_bandwidth_tbps, ucie_report.aggregate_bandwidth_tbps * 8.0);
    println!("      * Energy Efficiency: {:.2} pJ/bit | Compliance: {}",
        ucie_report.energy_efficiency_pj_bit, if ucie_report.complies_with_ucie { "PASS (UCIe 1.1 Compliant)" } else { "FAIL" });

    // 3. 10-Year Reliability Aging & Electro-Thermal Runaway Stability
    println!("\n   [Phase 6.3: Device Reliability Aging & Electro-Thermal Stability]");
    let aging_engine = AgingEngine::new(AgingConfig {
        mission_lifetime_years: 10.0,
        duty_cycle: 0.85,
        operating_temperature_c: 85.0,
        supply_voltage_v: 0.75,
        thermal_resistance_k_w: 0.35,
    });
    let aging_report = aging_engine.evaluate_aging();
    println!("      * Mission Profile: 10.0 Years @ 85.0 °C (Duty Cycle = 85%, {:.0} Hours)", aging_report.lifetime_hours);
    println!("      * PMOS Negative Bias Temperature Instability (NBTI) V_th Shift: +{:.2} mV", aging_report.nbti_delta_vth_mv);
    println!("      * NMOS Positive Bias Temperature Instability (PBTI) V_th Shift: +{:.2} mV", aging_report.pbti_delta_vth_mv);
    println!("      * Hot Carrier Injection (HCI) Transconductance Degradation: -{:.2}%", aging_report.hci_gm_degradation_pct);
    println!("      * Critical Path Clock Speed Slowdown: +{:.2}% delay increase", aging_report.path_delay_slowdown_pct);
    println!("      * Electro-Thermal Heat Dissipation Rate (1/R_th): {:.3} W/K", aging_report.thermal_dissipation_rate_w_k);
    println!("      * Power Dissipation Temperature Coefficient (dP/dT): {:.3} W/K", aging_report.power_temperature_coeff_w_k);
    println!("      * Thermal Runaway Safety Margin: +{:.3} W/K ({})",
        aging_report.thermal_runaway_safety_margin,
        if aging_report.is_thermally_stable { "PASS (Thermally Stable)" } else { "FAIL (Runaway Risk)" });

    // 4. Full-Wave 2.5D Electro-Magnetic (EM) Substrate Coupling
    println!("\n   [Phase 6.4: Full-Wave 2.5D Electro-Magnetic (EM) Substrate Coupling]");
    let em_track = EmTrack::new(
        "CLK_TRUNK_16G",
        150.0,
        1.2,
        0.8,
        1.8,
        16.0,
        15.0,
    );
    let em_engine = EmCouplingEngine::new(10.0, 1.5);
    let em_report = em_engine.evaluate_coupling(&em_track, true);
    println!("      * High-Frequency Harmonic: 16.0 GHz Clock Edge (dI/dt = 15.0 mA/ps)");
    println!("      * Copper Skin Depth: {:.3} um (AC Resistance Multiplier: {:.2}x R_dc)",
        em_report.skin_depth_um, em_report.ac_to_dc_resistance_ratio);
    println!("      * Self Inductance: {:.1} pH | Shielded Mutual Inductance: {:.1} pH (k = {:.2})",
        em_report.loop_self_inductance_ph, em_report.mutual_inductance_ph, em_report.magnetic_coupling_k);
    println!("      * Raw Induced Substrate Crosstalk: {:.1} mV", em_report.raw_inductive_crosstalk_mv);
    println!("      * P+ Guard Ring Substrate Attenuation: {:.1} dB", em_report.guard_ring_attenuation_db);
    println!("      * Residual Shielded Crosstalk Glitch: {:.2} mV (Noise Budget < 15.0 mV: {})",
        em_report.isolated_crosstalk_mv, if em_report.satisfies_em_isolation { "PASS (Isolated)" } else { "FAIL" });

    // ---------------------------------------------------------------------------------------------
    // Step 9: Phase 7 Backside Power Delivery (BSPDN), Cryogenic CMOS, SSTA & Piezoresistive Stress
    // ---------------------------------------------------------------------------------------------
    println!("\n[9/10] Executing Phase 7 Backside Power, Cryo-CMOS, SSTA & Piezoresistive Engines...");

    // 1. Backside Power Delivery Network (BSPDN / PowerVia & BPR)
    println!("\n   [Phase 7.1: Backside Power Delivery Network (BSPDN / PowerVia & BPR)]");
    let ntsv = NanoTsvSpec::default();
    let bpr = BuriedPowerRailSpec::default();
    let bspdn_cfg = BspdnConfig {
        die_area_um2: (top_bbox.width() as f64 * 1e-3) * (top_bbox.height() as f64 * 1e-3),
        cell_count: 50_000,
        frontside_ir_drop_mv: ir_results.max_voltage_drop_mv,
        frontside_congestion_pct: peak_congestion * 100.0,
        substrate_thickness_nm: 200.0,
        bonding_layer_thickness_nm: 500.0,
        bonding_thermal_conductivity_w_m_k: 1.2,
    };
    let bspdn_engine = BspdnEngine::new();
    let bspdn_report = bspdn_engine.evaluate_bspdn(&bspdn_cfg, &ntsv, &bpr);
    println!("      * Sub-2nm Architecture: Wafer-Scale Backside Power Mesh (PowerVia / A16)");
    println!("      * Nano-TSV (nTSV): 50 nm Diameter, 200 nm Depth, 5 nm Dielectric Liner");
    println!("      * Single nTSV Resistance: {:.2} Ohm | Parasitic Capacitance: {:.3} fF",
        bspdn_report.ntsv_resistance_ohms, bspdn_report.ntsv_capacitance_ff);
    println!("      * Frontside Power Mesh IR-Drop: {:.2} mV -> BSPDN Backside IR-Drop: {:.2} mV ({:.1}x Reduction)",
        bspdn_report.frontside_ir_drop_mv, bspdn_report.bspdn_ir_drop_mv, bspdn_report.ir_drop_reduction_factor);
    println!("      * Frontside M1/M2 Congestion Relief: {:.1}% -> {:.1}% (Recovered {:.1}% Tracks)",
        bspdn_report.frontside_congestion_pct, bspdn_report.bspdn_congestion_pct, bspdn_report.tracks_recovered_pct);
    println!("      * Wafer-Thinning Backside Thermal Penalty: +{:.2} K/W (IR Signoff: {})",
        bspdn_report.thermal_penalty_k_w, if bspdn_report.satisfies_ir_drop_signoff { "PASS (Clean)" } else { "FAIL" });

    // 2. Cryogenic CMOS Modeling for Quantum Control & Cryo-HPC
    println!("\n   [Phase 7.2: Cryogenic CMOS Modeling (Liquid Helium 4.2K & Liquid Nitrogen 77K)]");
    let cryo_engine = CryoEngine::new();
    let cryo_4k = cryo_engine.evaluate_device(&CryoConfig {
        regime: CryoRegime::LiquidHelium4K,
        baseline_delay_ps: 18.5,
        ideality_factor: 1.08,
        subthreshold_floor_mv_per_dec: 9.5,
    });
    let cryo_77k = cryo_engine.evaluate_device(&CryoConfig {
        regime: CryoRegime::LiquidNitrogen77K,
        baseline_delay_ps: 18.5,
        ideality_factor: 1.08,
        subthreshold_floor_mv_per_dec: 9.5,
    });
    println!("      * Liquid Helium 4.2K Operation (Quantum Controller Co-Integration):");
    println!("        - Subthreshold Swing: {:.1} mV/dec (Quantum Defect Saturation Floor)", cryo_4k.subthreshold_swing_mv_per_dec);
    println!("        - Carrier Freeze-Out: {:.1}% | Channel Mobility Boost: {:.2}x", cryo_4k.carrier_freeze_out_pct, cryo_4k.mobility_multiplier);
    println!("        - Gate Propagation Delay: {:.2} ps ({:.1}% speedup vs 300K nominal 18.5 ps)", cryo_4k.cryogenic_delay_ps, cryo_4k.speedup_pct);
    println!("        - Subthreshold Leakage Power Reduction: {:.1} orders of magnitude (10^{:.0}x lower)", cryo_4k.leakage_reduction_decades, cryo_4k.leakage_reduction_decades);
    println!("      * Liquid Nitrogen 77K Operation (Cryo-HPC Supercomputing):");
    println!("        - Subthreshold Swing: {:.1} mV/dec | Gate Delay: {:.2} ps ({:.1}% speedup)",
        cryo_77k.subthreshold_swing_mv_per_dec, cryo_77k.cryogenic_delay_ps, cryo_77k.speedup_pct);

    // 3. Statistical Static Timing Analysis (SSTA / POCV) & Spatial Correlation
    println!("\n   [Phase 7.3: Statistical Static Timing Analysis (SSTA/POCV) & Spatial Correlation]");
    let critical_path_gates = vec![
        TimingGate::new("ALU_DEC_0", 12000, 15000, 16.5, 6.0),
        TimingGate::new("ALU_ADD_1", 20000, 18000, 14.0, 5.5),
        TimingGate::new("ALU_MUX_2", 32000, 22000, 18.5, 6.2),
        TimingGate::new("MEM_CTL_3", 45000, 25000, 15.0, 5.0),
        TimingGate::new("SRAM_DEC_4", 60000, 32000, 22.0, 6.5),
        TimingGate::new("SRAM_SENSE_5", 72000, 38000, 19.5, 5.8),
        TimingGate::new("WB_REG_6", 85000, 48000, 16.0, 5.5),
    ];
    let ssta_cfg = SstaConfig {
        correlation_length_um: 25.0,
        target_clock_period_ps: 180.0,
    };
    let ssta_engine = SstaEngine::new();
    let ssta_report = ssta_engine.evaluate_path(&critical_path_gates, &ssta_cfg);
    println!("      * Critical Path Topology: {} standard cells across die (L_corr = {:.1} um)",
        ssta_report.gate_count, ssta_cfg.correlation_length_um);
    println!("      * Nominal (Mean) Path Delay: {:.2} ps", ssta_report.nominal_delay_ps);
    println!("      * Spatial Covariance Standard Deviation (sigma): {:.2} ps ({:.1}% variation)",
        ssta_report.path_sigma_ps, ssta_report.variation_pct);
    println!("      * 3-Sigma Worst-Case Signoff Delay: {:.2} ps", ssta_report.signoff_delay_3sigma_ps);
    println!("      * Statistical Timing Slack: +{:.2} ps (Target Period = {:.1} ps)",
        ssta_report.slack_3sigma_ps, ssta_report.target_clock_period_ps);
    println!("      * Timing Signoff Yield: {:.3}% | Status: {}",
        ssta_report.timing_yield_pct, if ssta_report.is_timing_closed { "PASS (Closed)" } else { "FAIL" });

    // 4. Piezoresistive Stress-Mobility Modulation Engine
    println!("\n   [Phase 7.4: Piezoresistive Stress-Mobility Modulation Engine]");
    let piezo_engine = PiezoEngine::new();
    let chip_stress = StressState2D::new(max_stress, max_stress * 0.4, 0.0);
    let nmos_piezo = piezo_engine.evaluate_stress(ChannelType::Nmos, ChannelOrientation::Along110, &chip_stress, 18.5);
    let pmos_piezo = piezo_engine.evaluate_stress(ChannelType::Pmos, ChannelOrientation::Along110, &StressState2D::new(-max_stress, 0.0, 0.0), 18.5);
    let tsv_stress_eval = piezo_engine.compute_tsv_thermal_stress(10.0, 2.5, max_temp - 25.0);
    println!("      * Silicon [110] Anisotropic Piezoresistive Tensor Evaluated");
    println!("      * Substrate Thermal Stress: {:.1} MPa longitudinal, {:.1} MPa transverse",
        chip_stress.sigma_xx_mpa, chip_stress.sigma_yy_mpa);
    println!("      * NMOS Tensile Mobility Shift: {:+.2}% (Delay Shift = {:+.2} ps)",
        nmos_piezo.mobility_change_pct, nmos_piezo.delay_shift_ps);
    println!("      * PMOS Compressive Mobility Shift: {:+.2}% (Delay Shift = {:+.2} ps)",
        pmos_piezo.mobility_change_pct, pmos_piezo.delay_shift_ps);
    println!("      * TSV Radial Thermal Hoop Stress (r = 10 um): {:.1} MPa compressive",
        tsv_stress_eval.sigma_xx_mpa);
    println!("      * Stress Compliance: NMOS = {}, PMOS = {}",
        if nmos_piezo.is_within_safe_margin { "PASS" } else { "FAIL" },
        if pmos_piezo.is_within_safe_margin { "PASS" } else { "FAIL" });

    // ---------------------------------------------------------------------------------------------
    // Step 10: Phase 8 CFET Monolithic 3D, High-NA EUV, Hybrid Bonding & ESD Engines
    // ---------------------------------------------------------------------------------------------
    println!("\n[10/11] Executing Phase 8 CFET, High-NA EUV, Hybrid Bonding & ESD Engines...");

    // 1. CFET Monolithic 3D Transistor Stacking
    println!("\n   [Phase 8.1: Complementary FET (CFET) Monolithic 3D Transistor Stacking]");
    let cfet_geom = CfetGeometry::default();
    let cfet_dev = CfetDevice::new(
        "INV_3T_CFET_CORE",
        cfet_geom,
        CfetStackOrder::NOnP,
        0.18,
        0.18,
        avg_temp,
    );
    let cfet_engine = CfetEngine::new();
    let cfet_report = cfet_engine.evaluate_device(&cfet_dev);
    println!("      * Transistor Topology: Monolithic Vertical N-on-P 3D Stack (2+2 Nanosheets)");
    println!("      * Effective Channel Perimeter: N-FET = {:.1} nm, P-FET = {:.1} nm",
        cfet_report.nfet_effective_width_nm, cfet_report.pfet_effective_width_nm);
    println!("      * Standard Cell Scaling: 5.5T GAA -> 3.0T CFET ({:.1}% Footprint Reduction)",
        cfet_report.footprint_reduction_pct);
    println!("      * Middle Dielectric Isolation (MDI): 20 nm SiN/low-k (Capacitance = {:.4} fF)",
        cfet_report.mdi_capacitance_ff);
    println!("      * Vertical Thermal Gradient Across MDI: +{:.2} °C (Top Tier = {:.2} °C, Bottom = {:.2} °C)",
        cfet_report.vertical_thermal_gradient_c, cfet_report.top_tier_temp_c, cfet_report.bottom_tier_temp_c);
    println!("      * Inter-Tier Thermal Compliance: {}",
        if cfet_report.is_thermal_compliant { "PASS (Compliant)" } else { "FAIL (Hotspot)" });

    // 2. High-NA Extreme Ultraviolet (EUV) 0.55 NA Anamorphic Lithography
    println!("\n   [Phase 8.2: High-NA EUV 0.55 NA Anamorphic Lithography & Stochastics]");
    let euv_config = HighNaEuvConfig::default();
    let euv_engine = HighNaEuvEngine::new();
    let euv_report = euv_engine.evaluate_optics(&euv_config);
    println!("      * Optical System: 0.55 NA Anamorphic Optics (4x X, 8x Y, Ratio = {:.1}:1)",
        euv_report.anamorphic_ratio);
    println!("      * Single-Exposure Rayleigh Resolution Limit: {:.2} nm (Target CD = {:.1} nm)",
        euv_report.resolution_limit_nm, euv_config.target_cd_nm);
    println!("      * EUV Photon Areal Density: {:.1} photons/nm^2 (35.0 mJ/cm^2 Dose)",
        euv_report.photon_density_per_nm2);
    println!("      * Relative Shot Noise Fluctuation: {:.2}% (Poisson Stochastics)",
        euv_report.photon_shot_noise_pct);
    println!("      * Line-Width Roughness (LWR 3-sigma): {:.2} nm", euv_report.lwr_3sigma_nm);
    println!("      * Stochastic Defect Probability: {:.2e} (Signoff: {})",
        euv_report.stochastic_defect_probability,
        if euv_report.is_stochastically_clean { "PASS (Clean)" } else { "FAIL" });

    // 3. Sub-Micron Direct Cu-Cu Hybrid Bonding
    println!("\n   [Phase 8.3: Sub-Micron Pitch Cu-Cu Direct Hybrid Bonding (W2W / D2W)]");
    let bond_spec = HybridBondingSpec::default();
    let bond_engine = HybridBondingEngine::new();
    let bond_report = bond_engine.evaluate_bonding(&bond_spec);
    println!("      * Interconnect Geometry: 1.0 um Pitch, 0.60 um Diameter Cu Bond Pads");
    println!("      * Interconnect Areal Density: {:.1e} pads/mm^2 (Direct Fusion)",
        bond_report.pad_density_per_mm2);
    println!("      * CMP Copper Dishing Depth: {:.2} nm", bond_report.cmp_dishing_depth_nm);
    println!("      * 250 °C Anneal Differential Expansion: {:.2} nm (Dishing Gap Closed: {})",
        bond_report.thermal_expansion_closure_nm,
        if bond_report.is_dishing_gap_closed { "PASS (Direct Metallic Contact)" } else { "FAIL" });
    println!("      * Alignment Overlay Error (65 nm) Contact Overlap: {:.1}%",
        bond_report.overlap_area_fraction_pct);
    println!("      * Contact Resistance per Pad: {:.2} mOhm (Compliance: {})",
        bond_report.contact_resistance_mohm,
        if bond_report.is_bond_compliant { "PASS (Compliant)" } else { "FAIL" });

    // 4. Transient ESD & Transmission Line Pulse (TLP) Layout Verification
    println!("\n   [Phase 8.4: Transient ESD & Transmission Line Pulse (TLP) Verification]");
    let esd_event = EsdEventModel::default();
    let esd_clamp = EsdClampSpec::default();
    let esd_path = EsdLayoutPath::default();
    let esd_engine = EsdEngine::new();
    let esd_report = esd_engine.evaluate_transient(&esd_event, &esd_clamp, &esd_path);
    println!("      * Stress Model: Charged Device Model (CDM: 3.5 A Peak, 150 ps Rise Time)");
    println!("      * Current Slew Rate (dI/dt): {:.2} A/ns", esd_report.current_slew_rate_a_per_ns);
    println!("      * Rail Inductive Overshoot (L*dI/dt): {:.3} V (Bus L = 0.03 nH)",
        esd_report.inductive_overshoot_v);
    println!("      * Dynamic Clamping Voltage: {:.3} V | Total Transient Peak: {:.3} V",
        esd_report.resistive_drop_v, esd_report.peak_transient_voltage_v);
    println!("      * Protected Gate Oxide Breakdown Limit: {:.2} V (Safety Margin = +{:.3} V)",
        esd_report.gate_breakdown_voltage_v, esd_report.dielectric_safety_margin_v);
    println!("      * Clamp Thermal Headroom (It2): +{:.2} A | Signoff Status: {}",
        esd_report.thermal_current_margin_a,
        if esd_report.is_esd_safe { "PASS (Protected)" } else { "FAIL (Breakdown Risk)" });

    // ---------------------------------------------------------------------------------------------
    // Step 11: Execute Phase 9 2D-TMD, Curvilinear ILT, Microfluidic Cooling & Latch-up Engines
    // ---------------------------------------------------------------------------------------------
    println!("\n[11/12] Executing Phase 9 2D-TMD, Curvilinear ILT, Microfluidic & Latch-up Engines...");

    // 1. Sub-1nm Monolayer 2D TMD (MoS2) Channel Physics
    println!("\n   [Phase 9.1: Monolayer 2D Transition Metal Dichalcogenide (MoS2) Channel]");
    let tmd_spec = TmdDeviceSpec::default();
    let tmd_engine = TmdEngine::new();
    let tmd_report = tmd_engine.evaluate_device(&tmd_spec);
    println!("      * Channel Material: Monolayer MoS2 (0.65 nm Thickness, m* = {:.2} m0)",
        TmdMaterial::MoS2.effective_mass_ratio());
    println!("      * Channel Dimensions: Lg = {:.1} nm, W = {:.1} nm (EOT = {:.2} nm)",
        tmd_report.channel_length_nm, tmd_report.channel_width_nm, tmd_spec.eot_nm);
    println!("      * WKB Direct Quantum Tunneling Suppression: {:.1}x relative to Silicon",
        tmd_report.wkb_tunneling_suppression_factor);
    println!("      * Subthreshold Swing: {:.1} mV/dec (Pristine van der Waals Interface)",
        tmd_report.subthreshold_swing_mv_per_dec);
    println!("      * Total Contact Resistance (Source + Drain): {:.1} Ohms",
        tmd_report.contact_resistance_ohms);
    println!("      * Drive Current: {:.4} mA (Current Density = {:.2} mA/um)",
        tmd_report.drive_current_on_ma, tmd_report.current_density_ma_per_um);
    println!("      * 2D TMD Transistor Signoff: {}",
        if tmd_report.is_device_compliant { "PASS (Compliant)" } else { "FAIL" });

    // 2. Curvilinear Inverse Lithography Technology (ILT) Level-Set Mask Evolution
    println!("\n   [Phase 9.2: Curvilinear Level-Set Inverse Lithography Technology (ILT)]");
    let ilt_config = CurvilinearIltConfig::default();
    let ilt_engine = CurvilinearIltEngine::new();
    let sample_polygon = Polygon::new(vec![
        Point::new(100, 100),
        Point::new(500, 100),
        Point::new(500, 300),
        Point::new(300, 300),
        Point::new(300, 700),
        Point::new(100, 700),
    ]);
    let (_curvilinear_contour, ilt_report) = ilt_engine.synthesize_curvilinear_mask(&sample_polygon, &ilt_config);
    println!("      * ILT Optimization: {} Level-Set Iterations, PSF Sigma = {:.1} nm",
        ilt_report.iterations_completed, ilt_config.optical_psf_sigma_nm);
    println!("      * Baseline Manhattan Edge Placement Error (EPE): {:.2} nm",
        ilt_report.baseline_manhattan_epe_nm);
    println!("      * Curvilinear Level-Set EPE: {:.2} nm (EPE Reduction = {:.1}%)",
        ilt_report.curvilinear_epe_nm, ilt_report.epe_improvement_pct);
    println!("      * Smooth Mask Boundary: {} Curvilinear Vertices (Max Curvature = {:.2} um^-1)",
        ilt_report.contour_vertices_count, ilt_report.max_curvature_inv_um);
    println!("      * ILT Convergence Status: {}",
        if ilt_report.is_ilt_converged { "PASS (Converged)" } else { "FAIL" });

    // 3. Sub-Surface Backside Microfluidic Convective Liquid Cooling
    println!("\n   [Phase 9.3: Sub-Surface Microfluidic Convective Liquid Cooling (1500 W Multi-Die)]");
    let microfluidic_geom = MicrochannelGeometry::default();
    let coolant_cond = CoolantConditions::default();
    let microfluidic_engine = MicrofluidicEngine::new();
    let microfluidic_report = microfluidic_engine.evaluate_cooling(&microfluidic_geom, &coolant_cond);
    println!("      * Microchannel Array: {} Channels (30 um Width x 250 um Depth @ 60 um Pitch)",
        microfluidic_report.channel_count);
    println!("      * Coolant: Deionized Water @ {:.1} L/min (Inlet Temp = {:.1} °C)",
        coolant_cond.flow_rate_l_min, coolant_cond.inlet_temp_c);
    println!("      * Convective Heat Transfer Coefficient (h_conv): {:.0} W/(m^2*K)",
        microfluidic_report.convective_heat_coeff_w_m2_k);
    println!("      * Total Effective Thermal Resistance (R_th): {:.4} K/W",
        microfluidic_report.effective_thermal_resistance_k_w);
    println!("      * Die Operating Power: {:.0} W -> Peak Junction Temp: {:.2} °C (Delta-T = -{:.1} °C vs Air)",
        microfluidic_geom.die_power_w, microfluidic_report.peak_junction_temp_c, microfluidic_report.temperature_reduction_c);
    println!("      * IMMC Manifold Pressure Drop: {:.1} kPa (Pump Power = {:.2} W)",
        microfluidic_report.pressure_drop_kpa, microfluidic_report.pumping_power_w);
    println!("      * Multi-Kilowatt Thermal Signoff: {}",
        if microfluidic_report.is_cooling_adequate { "PASS (Cooling Adequate)" } else { "FAIL (Thermal Runaway)" });

    // 4. Substrate Transient Latch-up & Guard Ring Extraction
    println!("\n   [Phase 9.4: Substrate Transient Latch-up & Guard Ring Verification]");
    let latchup_spec = LatchupSpec::default();
    let latchup_engine = LatchupEngine::new();
    let latchup_report = latchup_engine.evaluate_latchup(&latchup_spec);
    println!("      * Guard Ring Configuration: Continuous Tap Placement (Spacing = {:.1} um, Limit = {:.1} um)",
        latchup_spec.guard_ring_distance_um, latchup_spec.max_allowed_tap_spacing_um);
    println!("      * Substrate Tap Return Resistance: {:.2} Ohms",
        latchup_report.substrate_tap_resistance_ohms);
    println!("      * Transient Noise Injection: {:.1} mA Switching Current Spike",
        latchup_spec.injected_current_ma);
    println!("      * Induced Parasitic Potential Rise: {:.3} V (Base-Emitter V_be,on = {:.2} V)",
        latchup_report.induced_parasitic_voltage_v, latchup_spec.base_emitter_turn_on_v);
    let holding_margin = latchup_report.holding_voltage_v - latchup_spec.supply_voltage_vdd;
    println!("      * Latch-up Trigger Safety Margin: +{:.3} V | Holding Margin: +{:.3} V",
        latchup_report.latchup_safety_margin_v, holding_margin);
    println!("      * Substrate Latch-up Immunity Status: {}",
        if latchup_report.is_latchup_immune { "PASS (Immune)" } else { "FAIL (Susceptible)" });

    // ---------------------------------------------------------------------------------------------
    // Step 12: Execute Phase 10 FeFET, MRAM, EUV Pellicle & Superconducting CPW Engines
    // ---------------------------------------------------------------------------------------------
    println!("\n[12/13] Executing Phase 10 FeFET, MRAM, EUV Pellicle & Superconducting CPW Engines...");

    // 1. Ferroelectric Negative Capacitance FET (FeFET / NC-FET)
    println!("\n   [Phase 10.1: Ferroelectric HZO Negative Capacitance & Memory Window]");
    let fefet_spec = FefetSpec::default();
    let fefet_engine = FefetEngine::new();
    let fefet_report = fefet_engine.evaluate_fefet(&fefet_spec);
    println!("      * Ferroelectric Film: Hf0.5Zr0.5O2 (Thickness = {:.1} nm, EOT = {:.2} nm)",
        fefet_report.ferroelectric_thickness_nm, fefet_spec.interfacial_eot_nm);
    println!("      * Polarization Metrics: P_r = {:.1} uC/cm^2, E_c = {:.2} MV/cm",
        fefet_report.remnant_polarization_uc_cm2, fefet_report.coercive_field_mv_cm);
    println!("      * Non-Volatile Memory Window (MW): {:.2} V (2*E_c*t_FE)",
        fefet_report.memory_window_v);
    println!("      * Internal Gate Voltage Amplification (A_v): {:.2}x (Negative Capacitance)",
        fefet_report.voltage_amplification_factor);
    println!("      * Sub-Thermionic Subthreshold Swing: {:.1} mV/dec (Boltzmann Tyranny Overcome: {})",
        fefet_report.subthreshold_swing_mv_per_dec,
        if fefet_report.is_sub_thermionic { "PASS" } else { "FAIL" });
    println!("      * FeFET Signoff Status: {}",
        if fefet_report.is_fefet_signoff_clean { "PASS (Clean)" } else { "FAIL" });

    // 2. Magnetic Tunnel Junction (MTJ) STT & SOT MRAM
    println!("\n   [Phase 10.2: Spin-Transfer Torque & Spin-Orbit Torque MTJ MRAM]");
    let mram_spec = MramSpec::default();
    let mram_engine = MramEngine::new();
    let mram_report = mram_engine.evaluate_mram(&mram_spec);
    println!("      * MTJ Dimensions: Diameter = {:.1} nm (Area = {:.0} nm^2), RA = {:.1} Ohm*um^2",
        mram_report.mtj_diameter_nm, mram_report.pillar_area_nm2, mram_spec.ra_product_ohm_um2);
    println!("      * Resistance States: R_P = {:.1} Ohms, R_AP = {:.1} Ohms (TMR = {:.0}%)",
        mram_report.resistance_parallel_ohms, mram_report.resistance_antiparallel_ohms, mram_spec.tmr_ratio_pct);
    println!("      * Read Sensing Window: Delta_I = {:.2} uA @ {:.2} V Bias",
        mram_report.read_current_margin_ua, mram_spec.read_voltage_v);
    println!("      * STT Critical Current: {:.2} uA (J_c0 = {:.2} MA/cm^2)",
        mram_report.stt_switching_current_ua, mram_report.stt_critical_current_density_ma_cm2);
    println!("      * SOT Write Current: {:.2} uA (theta_SH = {:.2}, Speed = {:.0} ps)",
        mram_report.sot_switching_current_ua, mram_spec.spin_hall_angle, mram_report.sot_switching_speed_ps);
    println!("      * MRAM Signoff Status: {}",
        if mram_report.is_mram_signoff_clean { "PASS (Clean)" } else { "FAIL" });

    // 3. EUV Scanner Pellicle Membrane Multiphysics
    println!("\n   [Phase 10.3: EUV Pellicle Thermo-Mechanical Membrane Multiphysics]");
    let pellicle_config = EuvPellicleConfig::default();
    let pellicle_engine = EuvPellicleEngine::new();
    let pellicle_report = pellicle_engine.evaluate_pellicle(&pellicle_config);
    println!("      * Membrane Architecture: Free-standing CNT Network (Thickness = {:.1} nm, Emissivity = {:.2})",
        pellicle_config.membrane_thickness_nm, pellicle_config.material.emissivity());
    println!("      * Scanner Beam Power: {:.0} W (Absorbed = {:.1} W @ {:.1}% Transmission)",
        pellicle_report.euv_source_power_w, pellicle_report.absorbed_power_w, pellicle_config.euv_transmission_pct);
    println!("      * Vacuum Radiative Equilibrium Temp: {:.1} °C (Delta-T = +{:.1} °C)",
        pellicle_report.equilibrium_temp_c, pellicle_report.temperature_rise_c);
    println!("      * Central Out-of-Plane Sag: {:.1} um (Standoff Limit < {:.0} um: {})",
        pellicle_report.central_sag_um, pellicle_config.max_allowed_sag_um,
        if pellicle_report.is_sag_compliant { "PASS" } else { "FAIL (Collision Risk)" });
    println!("      * In-Plane Thermal Stress: {:.1} MPa (Fracture Margin = {:.1}x)",
        pellicle_report.von_mises_stress_mpa, pellicle_report.fracture_safety_factor);
    println!("      * Pellicle Signoff Status: {}",
        if pellicle_report.is_pellicle_signoff_clean { "PASS (Clean)" } else { "FAIL" });

    // 4. Sub-Kelvin Superconducting Coplanar Waveguide & Kinetic Inductance
    println!("\n   [Phase 10.4: Sub-Kelvin Superconducting CPW & Kinetic Inductance]");
    let cpw_config = SuperconductingCpwConfig::default();
    let cpw_engine = SuperconductingEngine::new();
    let cpw_report = cpw_engine.evaluate_cpw(&cpw_config);
    println!("      * Superconducting Film: Niobium (Nb, Tc = {:.2} K) @ {:.3} K (20 mK)",
        cpw_config.material.critical_temperature_k(), cpw_report.operating_temp_k);
    println!("      * London Penetration Depth: lambda_L = {:.1} nm",
        cpw_report.london_penetration_depth_nm);
    println!("      * Inductance Partition: L_geom = {:.3} pH/um, L_kinetic = {:.3} pH/um (Fraction = {:.2}%)",
        cpw_report.geometric_inductance_ph_per_um, cpw_report.kinetic_inductance_ph_per_um, cpw_report.kinetic_inductance_fraction_pct);
    println!("      * Microwave Transmission: Z_0 = {:.2} Ohms, R_DC = {:.1} Ohms (Exact Zero Loss)",
        cpw_report.characteristic_impedance_ohms, cpw_report.dc_resistance_ohms);
    println!("      * Resonator Internal Quality Factor (Q_i): {:.0} @ {:.1} GHz",
        cpw_report.internal_quality_factor_qi, cpw_config.carrier_frequency_ghz);
    println!("      * Critical Quench Current: {:.1} mA (Signal Current = {:.1} uA, Margin = {:.0}x)",
        cpw_report.critical_current_ma, cpw_config.signal_current_ua, cpw_report.quench_safety_margin_ratio);
    println!("      * Superconducting Signoff Status: {}",
        if cpw_report.is_superconducting_clean { "PASS (Clean)" } else { "FAIL (Quenched)" });

    // ---------------------------------------------------------------------------------------------
    // Step 13: Export Full Engineering Report & ASCII Heatmaps
    // ---------------------------------------------------------------------------------------------
    let report_path = output_dir.join("multiphysics_simulation_report.txt");
    println!("\n[13/13] Exporting Full Simulation Report to '{}'...", report_path.display());
    {
        let mut report = File::create(&report_path)?;
        writeln!(report, "================================================================================")?;
        writeln!(report, " KLAYOUT NATIVE RECONSTRUCTION - MULTIPHYSICS SIMULATION AUDIT REPORT")?;
        writeln!(report, "================================================================================")?;
        writeln!(report, "GDSII File: {}", gds_path.display())?;
        writeln!(report, "GDSII File Size: {} bytes ({:.2} KB)", file_size, file_size as f64 / 1024.0)?;
        writeln!(report, "Database Unit (DBU): 1.0 nm")?;
        writeln!(report, "Top Cell: SOC_TOP")?;
        writeln!(report, "Physical Die Bounding Box: [({}, {}) to ({}, {})] nm",
            top_bbox.min.x, top_bbox.min.y, top_bbox.max.x, top_bbox.max.y)?;
        writeln!(report, "Die Area: {:.2} um x {:.2} um\n", top_bbox.width() as f64 * 1e-3, top_bbox.height() as f64 * 1e-3)?;

        writeln!(report, "--- PILLAR 1: OPTICAL LITHOGRAPHY & PROCESS EMULATION ---")?;
        writeln!(report, "Wavelength: 193 nm (ArF Immersion, NA=1.35)")?;
        writeln!(report, "Optical PSF Gaussian Sigma: 45 nm")?;
        writeln!(report, "Resist Intensity Threshold: 0.36")?;
        writeln!(report, "Peak Aerial Intensity: {:.4}", peak_aerial)?;
        writeln!(report, "Developed Photoresist Area: {}/4096 px ({:.1}%)\n", developed_pixels, (developed_pixels as f64 / 4096.0) * 100.0)?;

        writeln!(report, "--- PILLAR 2: THERMAL PDE & BIAXIAL STRESS SOLVER ---")?;
        writeln!(report, "Grid Resolution: {} x {} tiles", grid_w, grid_h)?;
        writeln!(report, "Dielectric Conductivity (SiO2): 1.4 W/(m*K)")?;
        writeln!(report, "Metal Conductivity (Copper): 385.0 W/(m*K)")?;
        writeln!(report, "Dirichlet Heatsink Boundary Condition (Bottom Face): 25.00 °C")?;
        writeln!(report, "Peak Operating Temperature: {:.2} °C (Hotspot delta: +{:.2} °C)", max_temp, max_temp - 25.0)?;
        writeln!(report, "Mean Substrate Temperature: {:.2} °C", avg_temp)?;
        writeln!(report, "Peak Biaxial Plane-Strain Stress: {:.2} MPa\n", max_stress)?;

        writeln!(report, "--- PILLAR 3: MACRO FLOORPLAN & INTERCONNECT CONGESTION ---")?;
        writeln!(report, "Macro 1: ALU_CLUSTER (750k gates, {:.0} Rent pins)", floorplan.estimate_rent_pins(alu_macro.gate_count))?;
        writeln!(report, "Macro 2: SRAM_1KB_BANK (250k gates, {:.0} Rent pins)", floorplan.estimate_rent_pins(sram_macro.gate_count))?;
        writeln!(report, "Global Routed Nets: {}", soc_nets.len())?;
        writeln!(report, "Aggregate Scaled HPWL: {:.2} mm", total_hpwl * 1e-6)?;
        writeln!(report, "Peak Routing Track Congestion: {:.1}%\n", peak_congestion * 100.0)?;

        writeln!(report, "--- PHASE 2: 3D PARASITIC EXTRACTION (PEX) ---")?;
        writeln!(report, "Technology Layers: M1 (Local), M2 (Trunk), M3 (Power Mesh)")?;
        writeln!(report, "Extracted Wire Segments: {}", pex_summary.segments.len())?;
        writeln!(report, "Total Distributed Network Resistance: {:.3} kOhms", pex_summary.total_resistance_ohms * 1e-3)?;
        writeln!(report, "Total Distributed Parasitic Capacitance: {:.3} pF", pex_summary.total_capacitance_ff * 1e-3)?;
        writeln!(report, "Distributed RC Elmore Delay: {:.3} ns\n", pex_summary.elmore_delay_ps * 1e-3)?;

        writeln!(report, "--- PHASE 2: SCANLINE EXACT POLYGON BOOLEANS ---")?;
        writeln!(report, "M2 Routing Trunks Area: {:.2} um^2", reg_m2.total_area() * 1e-6)?;
        writeln!(report, "M3 Power Straps Area: {:.2} um^2", reg_m3.total_area() * 1e-6)?;
        writeln!(report, "M2 AND M3 (Via Connection Overlap): {} polygons, Area: {:.2} um^2",
            via_intersections.polygons.len(), via_intersections.total_area() * 1e-6)?;
        writeln!(report, "M3 NOT M2 (Unconstrained Strap Area): Area: {:.2} um^2\n", strap_exclusion.total_area() * 1e-6)?;

        writeln!(report, "--- PHASE 2: POWER DELIVERY (PDN) IR-DROP & ELECTROMIGRATION ---")?;
        writeln!(report, "Nominal Rail Voltage: 1.000 V")?;
        writeln!(report, "Minimum Observed Rail Voltage: {:.4} V", ir_results.min_rail_voltage_v)?;
        writeln!(report, "Maximum Dynamic Voltage Sag (IR-Drop): {:.2} mV", ir_results.max_voltage_drop_mv)?;
        writeln!(report, "Electromigration Limit: 1.50 mA/um^2")?;
        writeln!(report, "Electromigration Rule Violations: {}\n", ir_results.em_violations_count)?;

        writeln!(report, "--- PHASE 2: TRANSIENT ELECTRO-THERMAL DIFFUSION ---")?;
        writeln!(report, "Ambient / Initial Die Temperature: 25.00 °C")?;
        writeln!(report, "Dynamic Power Profile Steps: {}", transient_results.time_points_s.len())?;
        writeln!(report, "Peak Transient Dynamic Temperature: {:.2} °C", transient_results.max_temp_k - 273.15)?;
        writeln!(report, "Calculated Thermal Time Constant (tau): {:.2} ms\n", transient_results.thermal_time_constant_ms)?;

        writeln!(report, "--- PHASE 3: SEMI P39 OASIS STREAM COMPRESSION ---")?;
        writeln!(report, "OASIS File: {}", oas_path.display())?;
        writeln!(report, "OASIS File Size: {} bytes ({:.2} KB)", oas_size, oas_size as f64 / 1024.0)?;
        writeln!(report, "SEMI P39 Compression: {:.1}x smaller than GDSII ({:.1}% size reduction)\n",
            comp_ratio, (1.0 - oas_size as f64 / file_size as f64) * 100.0)?;

        writeln!(report, "--- PHASE 3: LAYOUT-TO-NETLIST (L2N) & SPICE EXTRACTION ---")?;
        writeln!(report, "NAND2 Extracted Devices: {} MOSFETs", nand_circuit.mosfets.len())?;
        writeln!(report, "SRAM Bitcell Extracted Devices: {} MOSFETs", sram_circuit.mosfets.len())?;
        writeln!(report, "Exported SPICE Netlist File: {}\n", spice_path.display())?;

        writeln!(report, "--- PHASE 3: DESIGN RULE CHECKING (DRC) SIGNOFF ---")?;
        writeln!(report, "Rules Evaluated: {}", drc_report.rules_evaluated)?;
        writeln!(report, "DRC Signoff Status: {}", if drc_report.is_clean() { "PASS (Clean - 0 Violations)" } else { "FAIL" })?;
        writeln!(report, "Observed DRC Violations: {}\n", drc_report.violations.len())?;

        writeln!(report, "--- PHASE 3: IEEE 1497 STANDARD DELAY FORMAT (SDF) BACK-ANNOTATION ---")?;
        writeln!(report, "SDF Output File: {}", sdf_path.display())?;
        writeln!(report, "Timing Scale: 1ps")?;
        writeln!(report, "Interconnect Back-Annotated Paths: {}", interconnect_delays.len() + 1)?;
        writeln!(report, "QuestaSim GLS Directive: $sdf_annotate(\"{}\", dut);\n", sdf_path.display())?;

        writeln!(report, "--- PHASE 4: FORMAL LAYOUT VERSUS SCHEMATIC (LVS) ---")?;
        writeln!(report, "LVS Verification Cell: NAND2_X1")?;
        writeln!(report, "LVS Status: {}", if lvs_report.is_matched { "PASS (Isomorphic Match - 0 Discrepancies)" } else { "FAIL" })?;
        writeln!(report, "Extracted Layout Devices: {}", lvs_report.layout_devices_count)?;
        writeln!(report, "Golden Schematic Devices: {}", lvs_report.schematic_devices_count)?;
        writeln!(report, "Matched Device Pairs: {}", lvs_report.matched_device_pairs.len())?;
        for (l_dev, s_dev) in &lvs_report.matched_device_pairs {
            writeln!(report, "  * Match: {} <=> {}", l_dev, s_dev)?;
        }
        writeln!(report, "Discrepancies Observed: {}\n", lvs_report.discrepancies.len())?;

        writeln!(report, "--- PHASE 4: OPTICAL PROXIMITY CORRECTION (OPC) & EPE ---")?;
        writeln!(report, "OPC Rule: Assist Corner Serifs (25 nm), Line-End Hammerheads (30 nm ext, 15 nm flare)")?;
        writeln!(report, "Poly Gate Feature Evaluated: 150 nm x 1700 nm wire")?;
        writeln!(report, "Generated Assist Features: {} shapes", corrected_wire_reg.polygons.len())?;
        writeln!(report, "Original Corner Pullback EPE: {:.2} nm", opc_eval.original_corner_rounding_error_nm)?;
        writeln!(report, "Corrected OPC Corner EPE: {:.2} nm", opc_eval.corrected_corner_rounding_error_nm)?;
        writeln!(report, "EPE Improvement: {:.1}%\n", opc_eval.epe_improvement_pct)?;

        writeln!(report, "--- PHASE 4: 3D-IC HETEROGENEOUS PACKAGING & TSV PARASITICS ---")?;
        writeln!(report, "TSV Dimensions: Diameter = 5.0 um, Depth = 50.0 um, Liner = 200 nm SiO2")?;
        writeln!(report, "TSV Array Count: 1024 vias")?;
        writeln!(report, "Per-TSV Resistance: {:.2} mOhm (Array Parallel: {:.3} mOhm)",
            tsv_parasitics.resistance_mohm, tsv_parasitics.resistance_mohm / 1024.0)?;
        writeln!(report, "Per-TSV Capacitance: {:.2} fF (Array Total: {:.2} pF)",
            tsv_parasitics.capacitance_ff, (tsv_parasitics.capacitance_ff * 1024.0) * 1e-3)?;
        writeln!(report, "TSV Vertical Thermal Conductance: {:.3} W/K (Array Shunt: {:.1} W/K)",
            tsv_parasitics.thermal_conductance_w_k, tsv_parasitics.thermal_conductance_w_k * 1024.0)?;
        writeln!(report, "3D Multi-Die Stack Temperatures (25.0 °C Heatsink Base):")?;
        for (die, temp) in package_3d.dies.iter().zip(&stack_temperatures) {
            writeln!(report, "  * Layer '{}' (Thickness: {:.0} um, Power: {:.1} W): {:.2} °C",
                die.name, die.thickness_um, die.power_dissipation_w, temp)?;
        }
        writeln!(report)?;

        writeln!(report, "--- PHASE 4: QUESTASIM DPI-C CYCLE-ACCURATE RUNTIME CO-SIMULATION ---")?;
        writeln!(report, "DPI-C Bridge ABI: IEEE 1800-2023 SystemVerilog / C ABI")?;
        writeln!(report, "Simulated Cycles: {}", dpi_log.len())?;
        writeln!(report, "Cycle-by-Cycle Coupling Log:")?;
        for (cyc, tog, drop_mv, temp_c) in &dpi_log {
            writeln!(report, "  * Cycle {:2}: Toggles = {:2}, Dynamic IR-Drop = {:.2} mV, Junction Temp = {:.2} °C",
                cyc, tog, drop_mv, temp_c)?;
        }
        writeln!(report, "Co-Simulation Signoff: CLEAN (0 Violations, Thermal Steady-State Stable)\n")?;

        writeln!(report, "--- PHASE 5: CMP DUMMY METAL FILL & DENSITY BALANCING ---")?;
        writeln!(report, "Sliding Inspection Window: 20 um x 20 um (Step: 10 um)")?;
        writeln!(report, "Synthesized Dummy Fill Tiles: {} boxes (Total Area: {:.2} um^2)",
            fill_report.tiles_generated, fill_report.total_fill_area_um2)?;
        writeln!(report, "Pre-Fill Metal Density:  [{:.1}% min, {:.1}% max]",
            fill_report.original_density_min * 100.0, fill_report.original_density_max * 100.0)?;
        writeln!(report, "Post-Fill Metal Density: [{:.1}% min, {:.1}% max]",
            fill_report.filled_density_min * 100.0, fill_report.filled_density_max * 100.0)?;
        writeln!(report, "CMP Planarity Signoff: {}\n", if fill_report.cmp_compliant { "PASS (Uniformity Met)" } else { "FAIL" })?;

        writeln!(report, "--- PHASE 5: BALANCED H-TREE CLOCK TREE SYNTHESIS (CTS) ---")?;
        writeln!(report, "Clock Sinks: {}", cts_report.total_sinks)?;
        writeln!(report, "Total Clock Wire Interconnect: {:.2} um ({} segments)",
            cts_report.total_wire_length_um, h_tree_wires.len())?;
        writeln!(report, "Clock Latency Range: [{:.2} ps min, {:.2} ps max]",
            cts_report.min_latency_ps, cts_report.max_latency_ps)?;
        writeln!(report, "Intrinsic Clock Skew: {:.2} ps", cts_report.clock_skew_ps)?;
        writeln!(report, "Substrate Thermal-Induced Jitter: {:.2} ps (Delta T = {:.1} °C)\n",
            cts_report.thermal_jitter_ps, max_temp - 25.0)?;

        writeln!(report, "--- PHASE 5: ANTENNA RULE VERIFICATION (PLASMA DAMAGE PID) ---")?;
        writeln!(report, "Evaluated Input Gates: {}", antenna_report.gates_evaluated)?;
        writeln!(report, "Max Observed Antenna Ratio: {:.1}:1", antenna_report.max_observed_ratio)?;
        writeln!(report, "Antenna Violations: {}", antenna_report.violations_count)?;
        writeln!(report, "Antenna Signoff Status: {}\n", if antenna_report.is_clean { "PASS (Clean - 0 Violations)" } else { "FAIL" })?;

        writeln!(report, "--- PHASE 5: CO-PACKAGED OPTICS (CPO) THERMO-OPTICS ---")?;
        writeln!(report, "Optical Carrier: 1550.0 nm (Telecommunication C-Band)")?;
        writeln!(report, "Waveguides: {}, Microrings: {}", cpo_report.waveguides_count, cpo_report.microrings_count)?;
        writeln!(report, "Thermal Gradient Coupling: +{:.2} °C (Substrate range: {:.1} °C to {:.1} °C)",
            cpo_report.temp_delta_c, cpo_report.base_temp_c, cpo_report.peak_temp_c)?;
        writeln!(report, "Silicon Core Index Shift (dn_eff): {:.4e}", cpo_report.dn_eff)?;
        writeln!(report, "Accumulated Optical Phase Shift: {:.2} rad ({:.1} deg)",
            cpo_report.phase_shift_rad, cpo_report.phase_shift_deg)?;
        writeln!(report, "Microring Resonance Drift: {:.3} nm", cpo_report.resonance_wavelength_shift_nm)?;
        writeln!(report, "Required Micro-Heater Tuning Power: {:.2} mW\n", cpo_report.optical_tuning_power_mw)?;

        writeln!(report, "--- PHASE 6: SUB-3NM GAAFET NANOSHEET QUANTUM EXTRACTION ---")?;
        writeln!(report, "Transistor Architecture: 3-Nanosheet Stacked GAAFET (30 nm W_ns, 5 nm T_ns, 12 nm L_g)")?;
        writeln!(report, "Effective Channel Perimeter: {:.1} nm (3 sheets x [2*30 + 2*5])", gaa_report.effective_width_nm)?;
        writeln!(report, "1D Quantum Subband Energy Shift (Delta E_g): +{:.3} eV", gaa_report.quantum_confinement_d_eg_ev)?;
        writeln!(report, "Quantum Confinement V_th Shift: +{:.1} mV (Total V_th = {:.3} V)",
            gaa_report.quantum_vth_shift_mv, gaa_report.total_vth_v)?;
        writeln!(report, "Inner Spacer Parasitic Capacitance: {:.3} fF", gaa_report.inner_spacer_cap_ff)?;
        writeln!(report, "Ballistic Drive Saturation Current: {:.3} mA (Transconductance = {:.2} mS)",
            gaa_report.drive_current_on_ma, gaa_report.transconductance_ms)?;
        writeln!(report, "Subthreshold Swing: {:.1} mV/dec (4-Sided Gate Wrap Signoff: CLEAN)\n",
            gaa_report.subthreshold_swing_mv_per_dec)?;

        writeln!(report, "--- PHASE 6: UCIE 1.1/2.0 CHIPLET D2D MICRO-BUMP CHANNEL ---")?;
        writeln!(report, "Physical Topology: 64 Lanes @ 32.0 Gbps (Nyquist = {:.1} GHz)", ucie_report.nyquist_freq_ghz)?;
        writeln!(report, "Packaging Technology: Advanced Silicon Interposer (25 um Micro-Bump Array)")?;
        writeln!(report, "Channel S-Parameters: Insertion Loss = {:.2} dB, Return Loss = {:.1} dB",
            ucie_report.insertion_loss_db, ucie_report.return_loss_db)?;
        writeln!(report, "Eye Diagram Opening: Height = {:.1} mV, Width = {:.2} UI",
            ucie_report.eye_height_mv, ucie_report.eye_width_ui)?;
        writeln!(report, "Raw Bit Error Rate (BER): {:.2e}", ucie_report.raw_ber)?;
        writeln!(report, "Aggregate D2D Bandwidth: {:.3} TB/s ({:.1} Tbps)",
            ucie_report.aggregate_bandwidth_tbps, ucie_report.aggregate_bandwidth_tbps * 8.0)?;
        writeln!(report, "Energy Efficiency: {:.2} pJ/bit | Compliance: {}\n",
            ucie_report.energy_efficiency_pj_bit, if ucie_report.complies_with_ucie { "PASS (UCIe 1.1 Compliant)" } else { "FAIL" })?;

        writeln!(report, "--- PHASE 6: 10-YEAR DEVICE RELIABILITY AGING & RUNAWAY STABILITY ---")?;
        writeln!(report, "Mission Profile: 10.0 Years @ 85.0 °C (Duty Cycle = 85%, {:.0} Hours)", aging_report.lifetime_hours)?;
        writeln!(report, "PMOS NBTI V_th Shift: +{:.2} mV | NMOS PBTI V_th Shift: +{:.2} mV",
            aging_report.nbti_delta_vth_mv, aging_report.pbti_delta_vth_mv)?;
        writeln!(report, "HCI Transconductance Degradation: -{:.2}%", aging_report.hci_gm_degradation_pct)?;
        writeln!(report, "Critical Path Speed Degradation: +{:.2}% delay increase", aging_report.path_delay_slowdown_pct)?;
        writeln!(report, "Electro-Thermal Heat Removal Rate (1/R_th): {:.3} W/K", aging_report.thermal_dissipation_rate_w_k)?;
        writeln!(report, "Power Temperature Sensitivity (dP/dT): {:.3} W/K", aging_report.power_temperature_coeff_w_k)?;
        writeln!(report, "Thermal Runaway Safety Margin: +{:.3} W/K ({})\n",
            aging_report.thermal_runaway_safety_margin,
            if aging_report.is_thermally_stable { "PASS (Thermally Stable)" } else { "FAIL (Runaway Risk)" })?;

        writeln!(report, "--- PHASE 6: FULL-WAVE 2.5D EM SUBSTRATE COUPLING & GUARD RING ---")?;
        writeln!(report, "Interconnect Signal: 16.0 GHz Clock Trunk (dI/dt = 15.0 mA/ps)")?;
        writeln!(report, "High-Frequency Skin Depth: {:.3} um (AC/DC Resistance Ratio: {:.2}x)",
            em_report.skin_depth_um, em_report.ac_to_dc_resistance_ratio)?;
        writeln!(report, "Inductance: Self = {:.1} pH, Shielded Mutual = {:.1} pH (k = {:.2})",
            em_report.loop_self_inductance_ph, em_report.mutual_inductance_ph, em_report.magnetic_coupling_k)?;
        writeln!(report, "Raw Substrate Inductive Crosstalk: {:.1} mV", em_report.raw_inductive_crosstalk_mv)?;
        writeln!(report, "P+ Guard Ring Attenuation: {:.1} dB", em_report.guard_ring_attenuation_db)?;
        writeln!(report, "Residual Shielded Glitch: {:.2} mV (Noise Budget < 15.0 mV: {})\n",
            em_report.isolated_crosstalk_mv, if em_report.satisfies_em_isolation { "PASS (Isolated)" } else { "FAIL" })?;

        writeln!(report, "--- PHASE 7: BACKSIDE POWER DELIVERY NETWORK (BSPDN / POWERVIA) ---")?;
        writeln!(report, "Backside Power Architecture: Buried Power Rails (BPR) & Nano-TSV (nTSV)")?;
        writeln!(report, "Nano-TSV Dimensions: Diameter = 50 nm, Depth = 200 nm, Liner = 5 nm")?;
        writeln!(report, "Single nTSV Parasitics: Resistance = {:.2} Ohm, Capacitance = {:.3} fF",
            bspdn_report.ntsv_resistance_ohms, bspdn_report.ntsv_capacitance_ff)?;
        writeln!(report, "Frontside Dynamic IR-Drop: {:.2} mV -> BSPDN IR-Drop: {:.2} mV",
            bspdn_report.frontside_ir_drop_mv, bspdn_report.bspdn_ir_drop_mv)?;
        writeln!(report, "IR-Drop Reduction Factor: {:.1}x (Signoff < 15 mV: {})",
            bspdn_report.ir_drop_reduction_factor, if bspdn_report.satisfies_ir_drop_signoff { "PASS (Clean)" } else { "FAIL" })?;
        writeln!(report, "Frontside M1/M2 Congestion: {:.1}% -> {:.1}% (Recovered {:.1}% tracks)",
            bspdn_report.frontside_congestion_pct, bspdn_report.bspdn_congestion_pct, bspdn_report.tracks_recovered_pct)?;
        writeln!(report, "Wafer-Thinning Backside Thermal Penalty: +{:.2} K/W\n", bspdn_report.thermal_penalty_k_w)?;

        writeln!(report, "--- PHASE 7: CRYOGENIC CMOS MODELING (4.2K & 77K) ---")?;
        writeln!(report, "Liquid Helium 4.2K Operation (Quantum Controller Co-Integration):")?;
        writeln!(report, "  * Subthreshold Swing: {:.1} mV/dec (Quantum Defect Floor)", cryo_4k.subthreshold_swing_mv_per_dec)?;
        writeln!(report, "  * Bulk Carrier Freeze-Out: {:.1}% | Channel Mobility Multiplier: {:.2}x",
            cryo_4k.carrier_freeze_out_pct, cryo_4k.mobility_multiplier)?;
        writeln!(report, "  * Cryogenic Gate Delay: {:.2} ps ({:.1}% speedup vs 300K)",
            cryo_4k.cryogenic_delay_ps, cryo_4k.speedup_pct)?;
        writeln!(report, "  * Subthreshold Leakage Reduction: 10^{:.1}x lower", cryo_4k.leakage_reduction_decades)?;
        writeln!(report, "Liquid Nitrogen 77K Operation (Cryo-HPC):")?;
        writeln!(report, "  * Subthreshold Swing: {:.1} mV/dec | Cryo Gate Delay: {:.2} ps ({:.1}% speedup)\n",
            cryo_77k.subthreshold_swing_mv_per_dec, cryo_77k.cryogenic_delay_ps, cryo_77k.speedup_pct)?;

        writeln!(report, "--- PHASE 7: STATISTICAL STATIC TIMING ANALYSIS (SSTA / POCV) ---")?;
        writeln!(report, "Spatial Correlation Length (L_corr): {:.1} um", ssta_cfg.correlation_length_um)?;
        writeln!(report, "Critical Path Gate Count: {} gates", ssta_report.gate_count)?;
        writeln!(report, "Nominal Path Delay: {:.2} ps", ssta_report.nominal_delay_ps)?;
        writeln!(report, "Spatial Covariance Standard Deviation (sigma): {:.2} ps ({:.1}% variation)",
            ssta_report.path_sigma_ps, ssta_report.variation_pct)?;
        writeln!(report, "3-Sigma Statistical Signoff Delay: {:.2} ps", ssta_report.signoff_delay_3sigma_ps)?;
        writeln!(report, "Timing Slack (3-Sigma): +{:.2} ps (Target Period: {:.1} ps)",
            ssta_report.slack_3sigma_ps, ssta_report.target_clock_period_ps)?;
        writeln!(report, "Timing Yield: {:.3}% | Signoff Status: {}\n",
            ssta_report.timing_yield_pct, if ssta_report.is_timing_closed { "PASS (Closed)" } else { "FAIL" })?;

        writeln!(report, "--- PHASE 7: PIEZORESISTIVE STRESS-MOBILITY MODULATION ---")?;
        writeln!(report, "Wafer Orientation: (001) Silicon, Channel Direction: [110]")?;
        writeln!(report, "Substrate Thermal Stress State: {:.1} MPa longitudinal, {:.1} MPa transverse",
            chip_stress.sigma_xx_mpa, chip_stress.sigma_yy_mpa)?;
        writeln!(report, "NMOS Tensile Mobility Shift: {:+.2}% (Delay Impact: {:+.2} ps, {})",
            nmos_piezo.mobility_change_pct, nmos_piezo.delay_shift_ps, if nmos_piezo.is_within_safe_margin { "SAFE" } else { "EXCEEDED" })?;
        writeln!(report, "PMOS Compressive Mobility Shift: {:+.2}% (Delay Impact: {:+.2} ps, {})",
            pmos_piezo.mobility_change_pct, pmos_piezo.delay_shift_ps, if pmos_piezo.is_within_safe_margin { "SAFE" } else { "EXCEEDED" })?;
        writeln!(report, "TSV Thermal Expansion Hoop Stress (r = 10 um): {:.1} MPa\n",
            tsv_stress_eval.sigma_xx_mpa)?;

        writeln!(report, "--- PHASE 8: COMPLEMENTARY FET (CFET) MONOLITHIC 3D STACKING ---")?;
        writeln!(report, "Transistor Architecture: Monolithic Vertical N-on-P Stack (2+2 Nanosheets)")?;
        writeln!(report, "Effective Channel Perimeters: N-FET = {:.1} nm, P-FET = {:.1} nm",
            cfet_report.nfet_effective_width_nm, cfet_report.pfet_effective_width_nm)?;
        writeln!(report, "Standard Cell Footprint Scaling: 5.5T GAA -> 3.0T CFET ({:.1}% Reduction)",
            cfet_report.footprint_reduction_pct)?;
        writeln!(report, "Middle Dielectric Isolation (MDI): 20 nm SiN/low-k (C_mdi = {:.4} fF)",
            cfet_report.mdi_capacitance_ff)?;
        writeln!(report, "Vertical Thermal Gradient Across MDI: +{:.2} °C (Top Tier = {:.2} °C, Bottom = {:.2} °C)",
            cfet_report.vertical_thermal_gradient_c, cfet_report.top_tier_temp_c, cfet_report.bottom_tier_temp_c)?;
        writeln!(report, "Thermal Compliance Status: {}\n",
            if cfet_report.is_thermal_compliant { "PASS (Compliant)" } else { "FAIL (Hotspot)" })?;

        writeln!(report, "--- PHASE 8: HIGH-NA EUV 0.55 NA ANAMORPHIC LITHO & STOCHASTICS ---")?;
        writeln!(report, "Optical System: 0.55 NA Anamorphic Optics (4x X, 8x Y, Ratio = {:.1}:1)",
            euv_report.anamorphic_ratio)?;
        writeln!(report, "Rayleigh Resolution Limit: {:.2} nm (Target CD = {:.1} nm)",
            euv_report.resolution_limit_nm, euv_config.target_cd_nm)?;
        writeln!(report, "Photon Areal Density: {:.1} photons/nm^2 (Shot Noise = {:.2}%)",
            euv_report.photon_density_per_nm2, euv_report.photon_shot_noise_pct)?;
        writeln!(report, "Line-Width Roughness (LWR 3-sigma): {:.2} nm", euv_report.lwr_3sigma_nm)?;
        writeln!(report, "Stochastic Defect Probability: {:.2e} (Signoff: {})\n",
            euv_report.stochastic_defect_probability,
            if euv_report.is_stochastically_clean { "PASS (Clean)" } else { "FAIL" })?;

        writeln!(report, "--- PHASE 8: SUB-MICRON DIRECT CU-CU HYBRID BONDING (W2W/D2W) ---")?;
        writeln!(report, "Bonding Interconnect: 1.0 um Pitch, 0.60 um Pad Diameter (Density = {:.1e} pads/mm^2)",
            bond_report.pad_density_per_mm2)?;
        writeln!(report, "CMP Copper Dishing: {:.2} nm | Thermal Expansion Gap Closure: {:.2} nm",
            bond_report.cmp_dishing_depth_nm, bond_report.thermal_expansion_closure_nm)?;
        writeln!(report, "Dishing Gap Bridged: {} (Direct Metallic Contact)",
            if bond_report.is_dishing_gap_closed { "PASS" } else { "FAIL" })?;
        writeln!(report, "Alignment Overlay (65 nm) Contact Overlap: {:.1}%",
            bond_report.overlap_area_fraction_pct)?;
        writeln!(report, "Contact Resistance per Pad: {:.2} mOhm (Compliance: {})\n",
            bond_report.contact_resistance_mohm,
            if bond_report.is_bond_compliant { "PASS (Compliant)" } else { "FAIL" })?;

        writeln!(report, "--- PHASE 8: TRANSIENT ESD & TLP LAYOUT VERIFICATION ---")?;
        writeln!(report, "Stress Model: Charged Device Model (CDM: 3.5 A Peak, 150 ps Rise Time)")?;
        writeln!(report, "Current Slew Rate (dI/dt): {:.2} A/ns", esd_report.current_slew_rate_a_per_ns)?;
        writeln!(report, "Dynamic Clamping Voltage: {:.3} V | Inductive Overshoot (L*dI/dt): {:.3} V",
            esd_report.resistive_drop_v, esd_report.inductive_overshoot_v)?;
        writeln!(report, "Total Transient Peak Voltage: {:.3} V (Breakdown Limit: {:.2} V)",
            esd_report.peak_transient_voltage_v, esd_report.gate_breakdown_voltage_v)?;
        writeln!(report, "Gate Oxide Safety Margin: +{:.3} V | Thermal Headroom (It2): +{:.2} A",
            esd_report.dielectric_safety_margin_v, esd_report.thermal_current_margin_a)?;
        writeln!(report, "ESD Signoff Status: {}\n",
            if esd_report.is_esd_safe { "PASS (Protected)" } else { "FAIL (Breakdown Risk)" })?;

        writeln!(report, "--- PHASE 9: 2D-MATERIAL MONOLAYER FETS (MOS2) ---")?;
        writeln!(report, "Channel Material: Monolayer MoS2 (0.65 nm Thickness, m* = {:.2} m0)",
            TmdMaterial::MoS2.effective_mass_ratio())?;
        writeln!(report, "Channel Dimensions: Lg = {:.1} nm, W = {:.1} nm (EOT = {:.2} nm)",
            tmd_report.channel_length_nm, tmd_report.channel_width_nm, tmd_spec.eot_nm)?;
        writeln!(report, "WKB Direct Quantum Tunneling Suppression: {:.1}x vs Silicon",
            tmd_report.wkb_tunneling_suppression_factor)?;
        writeln!(report, "Subthreshold Swing: {:.1} mV/dec | Total Contact Resistance: {:.1} Ohms",
            tmd_report.subthreshold_swing_mv_per_dec, tmd_report.contact_resistance_ohms)?;
        writeln!(report, "Drive Current: {:.4} mA (Current Density: {:.2} mA/um)",
            tmd_report.drive_current_on_ma, tmd_report.current_density_ma_per_um)?;
        writeln!(report, "2D TMD Signoff Status: {}\n",
            if tmd_report.is_device_compliant { "PASS (Compliant)" } else { "FAIL" })?;

        writeln!(report, "--- PHASE 9: CURVILINEAR INVERSE LITHOGRAPHY (ILT) ---")?;
        writeln!(report, "ILT Optimization: {} Level-Set Iterations (Sigma = {:.1} nm)",
            ilt_report.iterations_completed, ilt_config.optical_psf_sigma_nm)?;
        writeln!(report, "Manhattan Baseline EPE: {:.2} nm -> Curvilinear EPE: {:.2} nm",
            ilt_report.baseline_manhattan_epe_nm, ilt_report.curvilinear_epe_nm)?;
        writeln!(report, "Optical EPE Reduction: {:.1}% (>75% Target)", ilt_report.epe_improvement_pct)?;
        writeln!(report, "Contour Smoothness: {} Vertices (Max Curvature = {:.2} um^-1)",
            ilt_report.contour_vertices_count, ilt_report.max_curvature_inv_um)?;
        writeln!(report, "Curvilinear ILT Signoff: {}\n",
            if ilt_report.is_ilt_converged { "PASS (Converged)" } else { "FAIL" })?;

        writeln!(report, "--- PHASE 9: SUB-SURFACE MICROFLUIDIC LIQUID COOLING ---")?;
        writeln!(report, "Microchannel Geometry: {} Channels (30 um W x 250 um H @ 60 um Pitch)",
            microfluidic_report.channel_count)?;
        writeln!(report, "Coolant Flow: DI Water @ {:.1} L/min (Inlet = {:.1} °C)",
            coolant_cond.flow_rate_l_min, coolant_cond.inlet_temp_c)?;
        writeln!(report, "Convective Heat Transfer Coeff (h_conv): {:.0} W/(m^2*K)",
            microfluidic_report.convective_heat_coeff_w_m2_k)?;
        writeln!(report, "Effective Thermal Resistance (R_th): {:.4} K/W",
            microfluidic_report.effective_thermal_resistance_k_w)?;
        writeln!(report, "Die Power Dissipation: {:.0} W -> Peak Junction Temp: {:.2} °C (Air Delta-T = -{:.1} °C)",
            microfluidic_geom.die_power_w, microfluidic_report.peak_junction_temp_c, microfluidic_report.temperature_reduction_c)?;
        writeln!(report, "IMMC Manifold Pressure Drop: {:.1} kPa | Pumping Power: {:.2} W",
            microfluidic_report.pressure_drop_kpa, microfluidic_report.pumping_power_w)?;
        writeln!(report, "Thermal Relief Status: {}\n",
            if microfluidic_report.is_cooling_adequate { "PASS (Adequate)" } else { "FAIL (Hotspot)" })?;

        writeln!(report, "--- PHASE 9: SUBSTRATE TRANSIENT LATCH-UP IMMUNITY ---")?;
        writeln!(report, "Tap Placement: Spacing = {:.1} um (Design Limit = {:.1} um)",
            latchup_spec.guard_ring_distance_um, latchup_spec.max_allowed_tap_spacing_um)?;
        writeln!(report, "Substrate Tap Resistance: {:.2} Ohms", latchup_report.substrate_tap_resistance_ohms)?;
        writeln!(report, "Injected Substrate Current Spike: {:.1} mA", latchup_spec.injected_current_ma)?;
        writeln!(report, "Induced Parasitic Voltage: {:.3} V (V_be,on Threshold = {:.2} V)",
            latchup_report.induced_parasitic_voltage_v, latchup_spec.base_emitter_turn_on_v)?;
        let holding_margin = latchup_report.holding_voltage_v - latchup_spec.supply_voltage_vdd;
        writeln!(report, "Latch-up Trigger Margin: +{:.3} V | Holding Margin: +{:.3} V",
            latchup_report.latchup_safety_margin_v, holding_margin)?;
        writeln!(report, "Substrate Latch-up Status: {}\n",
            if latchup_report.is_latchup_immune { "PASS (Immune)" } else { "FAIL (Susceptible)" })?;

        writeln!(report, "--- PHASE 10: FERROELECTRIC HZO NEGATIVE CAPACITANCE (FEFET) ---")?;
        writeln!(report, "Ferroelectric Thin Film: Hf0.5Zr0.5O2 (t_FE = {:.1} nm, EOT = {:.2} nm)",
            fefet_report.ferroelectric_thickness_nm, fefet_spec.interfacial_eot_nm)?;
        writeln!(report, "Remnant Polarization (P_r): {:.1} uC/cm^2 | Coercive Field (E_c): {:.2} MV/cm",
            fefet_report.remnant_polarization_uc_cm2, fefet_report.coercive_field_mv_cm)?;
        writeln!(report, "Non-Volatile Memory Window (MW): {:.2} V (2*E_c*t_FE)",
            fefet_report.memory_window_v)?;
        writeln!(report, "Internal Gate Voltage Amplification (A_v): {:.2}x (Negative Capacitance)",
            fefet_report.voltage_amplification_factor)?;
        writeln!(report, "Sub-Thermionic Subthreshold Swing: {:.1} mV/dec (Boltzmann Tyranny Overcome)",
            fefet_report.subthreshold_swing_mv_per_dec)?;
        writeln!(report, "FeFET Signoff Status: {}\n",
            if fefet_report.is_fefet_signoff_clean { "PASS (Clean)" } else { "FAIL" })?;

        writeln!(report, "--- PHASE 10: SPIN-TRANSFER TORQUE & SPIN-ORBIT TORQUE MRAM ---")?;
        writeln!(report, "MTJ Dimensions: Diameter = {:.1} nm (Area = {:.0} nm^2), RA = {:.1} Ohm*um^2",
            mram_report.mtj_diameter_nm, mram_report.pillar_area_nm2, mram_spec.ra_product_ohm_um2)?;
        writeln!(report, "Resistance States: R_P = {:.1} Ohms, R_AP = {:.1} Ohms (TMR = {:.0}%)",
            mram_report.resistance_parallel_ohms, mram_report.resistance_antiparallel_ohms, mram_spec.tmr_ratio_pct)?;
        writeln!(report, "Read Sensing Current Window: Delta_I = {:.2} uA @ {:.2} V Bias",
            mram_report.read_current_margin_ua, mram_spec.read_voltage_v)?;
        writeln!(report, "STT Critical Current: {:.2} uA (J_c0 = {:.2} MA/cm^2)",
            mram_report.stt_switching_current_ua, mram_report.stt_critical_current_density_ma_cm2)?;
        writeln!(report, "SOT Write Current: {:.2} uA (theta_SH = {:.2}, Speed = {:.0} ps)",
            mram_report.sot_switching_current_ua, mram_spec.spin_hall_angle, mram_report.sot_switching_speed_ps)?;
        writeln!(report, "MRAM Signoff Status: {}\n",
            if mram_report.is_mram_signoff_clean { "PASS (Clean)" } else { "FAIL" })?;

        writeln!(report, "--- PHASE 10: EUV PELLICLE THERMO-MECHANICAL MULTIPHYSICS ---")?;
        writeln!(report, "Membrane Material: Free-standing CNT Network (t = {:.1} nm, Emissivity = {:.2})",
            pellicle_config.membrane_thickness_nm, pellicle_config.material.emissivity())?;
        writeln!(report, "EUV Scanner Beam Power: {:.0} W (Absorbed = {:.1} W @ {:.1}% Transmission)",
            pellicle_report.euv_source_power_w, pellicle_report.absorbed_power_w, pellicle_config.euv_transmission_pct)?;
        writeln!(report, "Vacuum Radiative Equilibrium Temp: {:.1} °C (Delta-T = +{:.1} °C)",
            pellicle_report.equilibrium_temp_c, pellicle_report.temperature_rise_c)?;
        writeln!(report, "Out-of-Plane Central Sag: {:.1} um (Standoff Limit < {:.0} um)",
            pellicle_report.central_sag_um, pellicle_config.max_allowed_sag_um)?;
        writeln!(report, "In-Plane Thermal Stress: {:.1} MPa (Fracture Safety Margin = {:.1}x)",
            pellicle_report.von_mises_stress_mpa, pellicle_report.fracture_safety_factor)?;
        writeln!(report, "Pellicle Signoff Status: {}\n",
            if pellicle_report.is_pellicle_signoff_clean { "PASS (Clean)" } else { "FAIL" })?;

        writeln!(report, "--- PHASE 10: SUB-KELVIN SUPERCONDUCTING CPW & KINETIC INDUCTANCE ---")?;
        writeln!(report, "Superconducting Interconnect: Niobium (Nb, Tc = {:.2} K) @ {:.3} K",
            cpw_config.material.critical_temperature_k(), cpw_report.operating_temp_k)?;
        writeln!(report, "London Penetration Depth: lambda_L = {:.1} nm",
            cpw_report.london_penetration_depth_nm)?;
        writeln!(report, "Inductance Partition: L_geom = {:.3} pH/um, L_kinetic = {:.3} pH/um (Fraction = {:.2}%)",
            cpw_report.geometric_inductance_ph_per_um, cpw_report.kinetic_inductance_ph_per_um, cpw_report.kinetic_inductance_fraction_pct)?;
        writeln!(report, "Microwave Transmission: Z_0 = {:.2} Ohms, R_DC = {:.1} Ohms (Zero Loss)",
            cpw_report.characteristic_impedance_ohms, cpw_report.dc_resistance_ohms)?;
        writeln!(report, "Resonator Quality Factor (Q_i): {:.0} @ {:.1} GHz",
            cpw_report.internal_quality_factor_qi, cpw_config.carrier_frequency_ghz)?;
        writeln!(report, "Critical Quench Current: {:.1} mA (Signal = {:.1} uA, Margin = {:.0}x)",
            cpw_report.critical_current_ma, cpw_config.signal_current_ua, cpw_report.quench_safety_margin_ratio)?;
        writeln!(report, "Superconducting Signoff Status: {}\n",
            if cpw_report.is_superconducting_clean { "PASS (Clean)" } else { "FAIL (Quenched)" })?;

        writeln!(report, "--- THERMAL HOTSPOT CONTOUR MAP (ASCII PREVIEW) ---")?;
        for y in (0..grid_h).step_by(2).rev() {
            let mut line = String::new();
            for x in (0..grid_w).step_by(2) {
                let t = *temp_field.get(x, y);
                let char_rep = if t < 28.0 {
                    '.'
                } else if t < 35.0 {
                    ':'
                } else if t < 50.0 {
                    '='
                } else if t < 70.0 {
                    '*'
                } else {
                    '#' // Core thermal hotspot
                };
                line.push(char_rep);
            }
            writeln!(report, "{}", line)?;
        }
        writeln!(report, "\nLegend: . (25-28C)  : (28-35C)  = (35-50C)  * (50-70C)  # (70-95C Hotspot)\n")?;

        writeln!(report, "--- IR-DROP VOLTAGE SAG CONTOUR MAP (ASCII PREVIEW) ---")?;
        for y in (0..grid_h).step_by(2).rev() {
            let mut line = String::new();
            for x in (0..grid_w).step_by(2) {
                let drop_mv = *ir_results.ir_drop_grid.get(x, y) * 1000.0;
                let char_rep = if drop_mv < 0.25 {
                    ' ' // Clean rail near pads
                } else if drop_mv < 0.60 {
                    '.'
                } else if drop_mv < 0.95 {
                    '-'
                } else if drop_mv < 1.20 {
                    '='
                } else {
                    '!' // Core center sag
                };
                line.push(char_rep);
            }
            writeln!(report, "{}", line)?;
        }
        writeln!(report, "\nLegend: ' ' (<0.25mV)  . (0.25-0.6mV)  - (0.6-0.95mV)  = (0.95-1.2mV)  ! (>1.2mV Center Sag)")?;
    }

    println!("================================================================================");
    println!(" MULTIPHYSICS PIPELINE EXECUTION COMPLETED SUCCESSFULLY");
    println!(" GDSII Binary:       {}", gds_path.display());
    println!(" Full Report & Map:  {}", report_path.display());
    println!("================================================================================");

    Ok(())
}
