//! Cross-Domain Integration Test Suite (Gap 7)
//! Validates HDL Simulation + Electro-Photonic Bridge + Quantum Fock States +
//! Closed-Loop VJP Optimization + Physical GDSII/DRC + Unified Workbench Shell.

use electro_photonic_bridge::{
    ClosedLoopConfig, ClosedLoopVerifier, ConversionModel, CouplingMode, CrossDomainSignalRegistry,
    ElectroPhotonicBridge, MultiModeClosedLoopConfig, TargetUnitaryPreset,
};
use frontend::RustIrNetlist;
use photon_eda_project::{BindingDirection, PhotonEdaProject};
use sim_core::logic4::Logic4Val;
use std::collections::HashMap;
use std::f64::consts::PI;
use unified_shell::{ActiveWorkspaceView, CrossDomainEvent, UnifiedWorkbench};

#[test]
fn test_manifest_load_and_elaboration_binding() {
    let manifest_path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../examples/photonic_qpu_with_cmos_driver/photon_eda.toml"
    );
    let proj = PhotonEdaProject::from_file(manifest_path).expect("load example photon_eda.toml");
    assert_eq!(proj.project.name, "photonic_qpu_with_cmos_driver");
    assert_eq!(proj.hdl.top_module, "dac_driver_top");
    assert_eq!(proj.bridge.bindings.len(), 3);
    assert_eq!(proj.bridge.bindings[0].direction, BindingDirection::HdlToPhotonic);
    assert_eq!(proj.bridge.bindings[2].direction, BindingDirection::PhotonicToHdl);

    let reg = CrossDomainSignalRegistry::from_project(&proj).expect("build signal registry");
    let fake_ir = RustIrNetlist {
        top_name: "dac_driver_top".into(),
        nets: vec![
            frontend::LoweredNet {
                id: 0,
                name: "dac_driver_top.heater_dac_0".into(),
                width: 16,
                is_signed: false,
            },
            frontend::LoweredNet {
                id: 1,
                name: "dac_driver_top.heater_dac_1".into(),
                width: 16,
                is_signed: false,
            },
            frontend::LoweredNet {
                id: 2,
                name: "dac_driver_top.det_out_0".into(),
                width: 1,
                is_signed: false,
            },
        ],
        process_count: 1,
    };

    let resolved = reg
        .validate_elaboration(Some(&fake_ir), None, 4, 4)
        .expect("elaboration validation");
    assert_eq!(resolved.len(), 3);
}

#[test]
fn test_hdl_dac_drives_photonic_mzi_and_hom_interference() {
    let mut reg = CrossDomainSignalRegistry::new();
    let model = ConversionModel::ThermoOpticDac {
        dac_bits: 16,
        v_ref: 5.0,
        resistance_ohm: 100.0,
        p_pi_watts: 0.020,
    };
    reg.bind_hdl_to_photonic("dac_driver_top.heater_dac_0", 0, model.clone());
    reg.bind_hdl_to_photonic("dac_driver_top.heater_dac_1", 1, model);
    reg.bind_photonic_to_hdl(0, "dac_driver_top.det_out_0");

    let mut bridge = ElectroPhotonicBridge::new(reg, CouplingMode::EventDriven, 2);

    // 1. Code 0 -> 0 V -> 0 rad -> 100% cross transmission in balanced MZI
    let mut regs = HashMap::new();
    regs.insert("dac_driver_top.heater_dac_0".into(), Logic4Val::from_u64(0));
    regs.insert("dac_driver_top.heater_dac_1".into(), Logic4Val::from_u64(0));
    let out0 = bridge
        .step_co_sim(0, &regs, 1.55e-6, &[1, 0], 0.5, false)
        .expect("initial sync");
    let t_bar_0 = out0.snapshot.transmission_matrix.get(0, 0).norm_sqr();
    let t_cross_0 = out0.snapshot.transmission_matrix.get(1, 0).norm_sqr();
    assert!(t_bar_0 < 1e-6, "Expected ~0 bar at phi=0, got {t_bar_0}");
    assert!((t_cross_0 - 1.0).abs() < 1e-6, "Expected ~1 cross at phi=0, got {t_cross_0}");

    // 2. DAC code for pi phase shift: P=20mW, R=100 -> V = sqrt(2.0) = 1.41421V
    let code_pi = bridge.phase_to_dac_code(PI, 16, 5.0, 100.0, 0.020);
    regs.insert("dac_driver_top.heater_dac_0".into(), Logic4Val::from_u64(code_pi as u64));
    let out_pi = bridge
        .step_co_sim(1_000_000, &regs, 1.55e-6, &[1, 0], 0.5, false)
        .expect("event-driven sync on DAC change");
    let t_bar_pi = out_pi.snapshot.transmission_matrix.get(0, 0).norm_sqr();
    assert!((t_bar_pi - 1.0).abs() < 1e-4, "Expected ~1 bar at phi=pi, got {t_bar_pi}");
    assert_eq!(out_pi.detector_digital_outputs["dac_driver_top.det_out_0"], Logic4Val::SCALAR_1);

    // 3. DAC code for pi/2 -> 50:50 splitter -> Hong-Ou-Mandel bunching for |1,1> input
    let code_half_pi = bridge.phase_to_dac_code(PI / 2.0, 16, 5.0, 100.0, 0.020);
    regs.insert("dac_driver_top.heater_dac_0".into(), Logic4Val::from_u64(code_half_pi as u64));
    let out_hom = bridge
        .step_co_sim(2_000_000, &regs, 1.55e-6, &[1, 1], 0.5, false)
        .expect("HOM sync");
    let p_11 = out_hom.snapshot.fock_probabilities.get(&vec![1, 1]).copied().unwrap_or(1.0);
    let p_20 = out_hom.snapshot.fock_probabilities.get(&vec![2, 0]).copied().unwrap_or(0.0);
    let p_02 = out_hom.snapshot.fock_probabilities.get(&vec![0, 2]).copied().unwrap_or(0.0);
    assert!(p_11 < 1e-4, "HOM dip suppression failed: P(|1,1>) = {p_11}");
    assert!((p_20 - 0.5).abs() < 1e-3 && (p_02 - 0.5).abs() < 1e-3);
}

#[test]
fn test_hdl_unknown_x_propagates_to_photonic_and_back() {
    let mut reg = CrossDomainSignalRegistry::new();
    let model = ConversionModel::ThermoOpticDac {
        dac_bits: 16,
        v_ref: 5.0,
        resistance_ohm: 100.0,
        p_pi_watts: 0.020,
    };
    reg.bind_hdl_to_photonic("dac_driver_top.heater_dac_0", 0, model);
    reg.bind_photonic_to_hdl(0, "dac_driver_top.det_out_0");

    let mut bridge = ElectroPhotonicBridge::new(reg, CouplingMode::EventDriven, 2);
    let mut regs = HashMap::new();
    regs.insert("dac_driver_top.heater_dac_0".into(), Logic4Val::X);

    let out = bridge
        .step_co_sim(500_000, &regs, 1.55e-6, &[1, 0], 0.5, false)
        .expect("sync on X register");
    assert!(out.snapshot.is_unknown_x);
    assert!(out.snapshot.heater_voltages_v[0].is_nan());
    assert!(out.snapshot.phase_angles_rad[0].is_nan());
    assert_eq!(out.detector_digital_outputs["dac_driver_top.det_out_0"], Logic4Val::SCALAR_X);
}

#[test]
fn test_thermal_crosstalk_inverse_cancellation() {
    let reg = CrossDomainSignalRegistry::new();
    let bridge = ElectroPhotonicBridge::new(reg, CouplingMode::EventDriven, 4);
    let target = vec![PI, PI / 2.0, 0.75, 1.25];
    let comp = bridge.apply_thermal_crosstalk_inverse(&target, 0.08);
    // Forward multiply C * comp should match target
    for i in 0..4 {
        let mut actual = comp[i];
        if i > 0 {
            actual += 0.08 * comp[i - 1];
        }
        if i + 1 < 4 {
            actual += 0.08 * comp[i + 1];
        }
        assert!((actual - target[i]).abs() < 1e-12);
    }
}

#[test]
fn test_closed_loop_vjp_optimize_to_hdl_and_gds() {
    let report = ClosedLoopVerifier::run_mzi_closed_loop(&ClosedLoopConfig::default())
        .expect("closed-loop verifier");
    assert!(report.closed_loop_passed, "Closed loop report failed: {report:?}");
    assert!(report.optimized_bar_transmission > 0.999);
    assert!(report.verified_hdl_bar_transmission > 0.999);
    assert!(report.phase_error_rad < 1e-3);
    assert!(report.drc_report.is_clean);
    assert!(report.gds_byte_len > 1000);
    assert!(report.generated_sv_package.contains("package dac_params_pkg;"));
    assert!(report.generated_sv_package.contains("DAC_INIT_0"));
}

#[test]
fn test_unified_workbench_commands_and_dashboard_render() {
    let manifest_path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../examples/photonic_qpu_with_cmos_driver/photon_eda.toml"
    );
    let mut wb = UnifiedWorkbench::from_manifest(manifest_path).expect("load workbench");
    let vlog_out = wb.execute_command("vlog");
    assert!(vlog_out.contains("Elaborated 'dac_driver_top'"));

    let dac_out = wb.execute_command("set_dac 0 0x4865");
    assert!(dac_out.contains("[bridge] Synced"));

    let opt_out = wb.execute_command("verify_closed_loop");
    assert!(opt_out.contains("Passed=true"));

    let buf = wb.render_composite_dashboard(800, 500);
    let bmp = buf.to_bmp_bytes();
    assert_eq!(&bmp[0..2], b"BM");
    assert!(bmp.len() > 800 * 500 * 3);
    assert!(!wb.event_log.is_empty());
}

#[test]
fn test_phase2_multimode_qft4_calibration_sv_sva_and_artifacts() {
    let cfg = MultiModeClosedLoopConfig {
        preset: TargetUnitaryPreset::Qft4,
        coupler_kappa_error: 0.03,
        thermal_crosstalk_coeff: 0.05,
        ..MultiModeClosedLoopConfig::default()
    };
    let rep = ClosedLoopVerifier::run_multimode_closed_loop(&cfg).expect("phase 2 multimode");
    assert!(rep.closed_loop_passed, "Phase 2 report failed: {rep:?}");
    assert!(rep.uncalibrated_fidelity < 0.999, "Expected coupler mismatch degradation");
    assert!(rep.calibrated_fidelity >= 0.9999);
    assert!(rep.verified_hdl_fidelity >= 0.999);
    assert!(rep.sv_elaborated_params_matched);
    assert!(rep.sva_assertions_passed > 0);
    assert_eq!(rep.sva_assertions_failed, 0);
    assert!(rep.drc_report.is_clean);
    assert!(rep.hdl_settling_cycles >= 1);
    assert_eq!(rep.dac_codes.len(), rep.num_heaters);

    // Also test workbench `verify_qpu` command
    let mut wb = UnifiedWorkbench::new_default();
    let qpu_out = wb.execute_command("verify_qpu hadamard4");
    assert!(qpu_out.contains("Passed=true"), "Unexpected output: {qpu_out}");
}

#[test]
fn test_phase3_unified_shell_views_and_cross_domain_click() {
    let manifest_path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../examples/photonic_qpu_with_cmos_driver/photon_eda.toml"
    );
    let mut wb = UnifiedWorkbench::from_manifest(manifest_path).expect("load workbench");

    // Verify all 4 ActiveWorkspaceView modes render valid BMP frames
    for (cmd, expected_view) in [
        ("view hdl", ActiveWorkspaceView::HdlOnly),
        ("view photonic", ActiveWorkspaceView::PhotonicOnly),
        ("view physical", ActiveWorkspaceView::PhysicalOnly),
        ("view composite", ActiveWorkspaceView::Composite),
    ] {
        let out = wb.execute_command(cmd);
        assert!(out.contains("Active workspace view"), "Unexpected view output: {out}");
        assert_eq!(wb.active_view, expected_view);
        let bmp = wb.render_active_view(960, 600).to_bmp_bytes();
        assert_eq!(&bmp[0..2], b"BM");
    }

    // Interactive click on first MZI cell inside Composite Physical quadrant (top-left of bottom-left quadrant)
    // Top bar=28, body_h=568, half_h=284 => Physical starts at y=312; cell 0 starts at x>=20, y>=312+40=352
    let click_res = wb
        .handle_canvas_click(45, 365, 960, 600)
        .expect("clicking MZI_0 in composite physical panel should emit cross-domain event");
    assert!(click_res.contains("mzi_0"));
    assert_eq!(wb.photonic_panel.selected_heater.as_deref(), Some("mzi_0"));
    assert!(wb.event_log.iter().any(|e| matches!(
        e,
        CrossDomainEvent::GdsiiCellSelected { cell_name } if cell_name == "mzi_0"
    )));
}

#[test]
fn test_phase5_live_rtl_cosim_traces_and_interactive_controls() {
    let manifest_path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../examples/photonic_qpu_with_cmos_driver/photon_eda.toml"
    );
    let mut wb = UnifiedWorkbench::from_manifest(manifest_path).expect("load manifest");
    assert!(wb.rtl_driver.is_some(), "Expected live RtlCoSimDriver from manifest SV sources");

    // Step multiple cycles using elaborated SV parameters & feedback loop
    let run_out = wb.execute_command("run 40ns");
    assert!(run_out.contains("[rtl-run"), "Unexpected rtl-run output: {run_out}");
    assert!(wb.trace_recorder.len() >= 2, "Expected recorded synchronized co-sim trace samples");

    // Export VCD & CSV trace strings
    let vcd = wb.trace_recorder.to_vcd("dac_driver_top");
    assert!(vcd.contains("$var real 64 bar bar_transmission $end"));
    let csv = wb.trace_recorder.to_csv();
    assert!(csv.contains("time_ns,bar_transmission,cross_transmission"));

    // Interactive tuning (`tune`), thermal feedback (`thermal on`), hover, and multi-panel clicks
    let tune_out = wb.execute_command("tune 512");
    assert!(tune_out.contains("[tune ch0"), "Unexpected tune output: {tune_out}");

    let therm_out = wb.execute_command("thermal on");
    assert!(therm_out.contains("[multiphysics thermal=true]"), "Unexpected thermal output: {therm_out}");
    assert!(therm_out.contains("LVS=true"), "Expected clean LVS check: {therm_out}");
    assert!(wb.bridge.apply_physical_thermal_drift);
    assert!(wb.physical_panel.multiphysics.is_some());

    let hover = wb.handle_canvas_hover(45, 42, 960, 600);
    assert!(!hover.is_empty());

    // Click an HDL register row (row 0 @ y=36 inside composite HDL quadrant starting at y=28 -> y=64)
    let hdl_click = wb
        .handle_canvas_click(60, 64, 960, 600)
        .expect("clicking HDL register row should emit selection");
    assert!(hdl_click.contains("Selected HDL register"));

    // Click waveform scope area (lower half of HDL quadrant: y=180..290)
    let wave_click = wb
        .handle_canvas_click(120, 220, 960, 600)
        .expect("clicking waveform plot should scrub WaveformTimeChanged");
    assert!(wave_click.contains("Scrubbed waveform"));
    assert!(wb.hdl_panel.scrubbed_time_fs.is_some());

    // Click Photonic right-half panel to cycle view tabs
    let pho_click = wb
        .handle_canvas_click(720, 240, 960, 600)
        .expect("clicking Photonic panel should cycle view tabs");
    assert!(pho_click.contains("Switched tab"));
}

#[test]
fn test_phase5_n8_qpu_and_custom_json_unitary_with_multiphysics() {
    // 1. Built-in 8-mode QFT8 calibration + corner sweep + layout_sim multiphysics
    let cfg8 = MultiModeClosedLoopConfig {
        preset: TargetUnitaryPreset::Qft8,
        coupler_kappa_error: 0.02,
        thermal_crosstalk_coeff: 0.03,
        calibration_iterations: 450,
        ..MultiModeClosedLoopConfig::default()
    };
    let rep8 = ClosedLoopVerifier::run_multimode_closed_loop(&cfg8).expect("qft8");
    assert_eq!(rep8.num_modes, 8);
    assert!(rep8.closed_loop_passed, "Qft8 closed-loop failed: {rep8:?}");
    assert!(rep8.verified_hdl_fidelity >= 0.999);
    assert!(rep8.worst_corner_fidelity > 0.5);
    let mp8 = rep8.multiphysics_report.expect("multiphysics report present");
    assert!(mp8.lvs_matched);
    assert!(mp8.physical_drc_clean);

    // 2. Arbitrary 4x4 permutation/SWAP unitary supplied as custom JSON string
    let custom_json = r#"{
        "real": [
            [1.0, 0.0, 0.0, 0.0],
            [0.0, 0.0, 1.0, 0.0],
            [0.0, 1.0, 0.0, 0.0],
            [0.0, 0.0, 0.0, 1.0]
        ],
        "imag": [
            [0.0, 0.0, 0.0, 0.0],
            [0.0, 0.0, 0.0, 0.0],
            [0.0, 0.0, 0.0, 0.0],
            [0.0, 0.0, 0.0, 0.0]
        ]
    }"#;
    let cfg_json = MultiModeClosedLoopConfig {
        custom_unitary_json: Some(custom_json.to_string()),
        ..MultiModeClosedLoopConfig::default()
    };
    let rep_json = ClosedLoopVerifier::run_multimode_closed_loop(&cfg_json).expect("custom json");
    assert_eq!(rep_json.num_modes, 4);
    assert!(rep_json.closed_loop_passed);
}

#[test]
fn test_phase6_qec_cpo_neuromorphic_and_ucis_signoff() {
    let manifest_path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../examples/photonic_qpu_with_cmos_driver/photon_eda.toml"
    );
    let mut wb = UnifiedWorkbench::from_manifest(manifest_path).expect("load manifest");
    let _ = wb.execute_command("run 30ns");

    let qec_msg = wb.execute_command("qec");
    assert!(qec_msg.contains("MWPM=true"), "Unexpected qec msg: {qec_msg}");

    let cpo_msg = wb.execute_command("cpo");
    assert!(cpo_msg.contains("Viable=true") && cpo_msg.contains("Locked=true"), "Unexpected cpo msg: {cpo_msg}");

    let onn_msg = wb.execute_command("onn");
    assert!(onn_msg.contains("Reduced=true"), "Unexpected onn msg: {onn_msg}");

    let signoff_msg = wb.execute_command("signoff qft4");
    assert!(signoff_msg.contains("[signoff] Approved=true"), "Unexpected signoff msg: {signoff_msg}");
    assert!(signoff_msg.contains("Tapeout(G1-G8)=true"), "Expected 8-gate pass: {signoff_msg}");

    let rep = wb.last_signoff.as_ref().expect("signoff report stored");
    assert!(rep.overall_signoff_passed);
    assert!(rep.pre_silicon_signoff.tapeout_approved);
    assert_eq!(rep.pre_silicon_signoff.gates.len(), 8);
    assert!(rep.ucis_toggle_coverage_pct >= 95.0);
    assert!(rep.signoff_certificate.contains("PRE-SILICON"));
}

#[test]
fn test_phase7_research_tracks_cryo_smt_ilt_qem_gbs() {
    let mut wb = UnifiedWorkbench::new_default();
    let res = wb.execute_command("research all");
    assert!(res.contains("[research-ALL] Passed=true"), "Unexpected research output: {res}");

    let rep = wb.last_research.as_ref().expect("research report stored");
    assert!(rep.all_tracks_passed, "Research suite failed: {rep:?}");
    // R1: 4.2K Cryo-CMOS speedup + Nb quench safety + zero-heat EO bar transmission
    assert!(rep.r1_cryo.satisfies_cryo_spec);
    assert!(rep.r1_cryo.speedup_vs_300k_pct > 25.0);
    assert!(rep.r1_cryo.is_quench_safe);
    assert!(rep.r1_cryo.cryo_eo_bar_transmission > 0.99);
    // R2: eda_solver SMT formal synthesis within thermal ceiling
    assert!(rep.r2_formal_smt.formal_safety_passed);
    assert!(rep.r2_formal_smt.thermal_safety_margin_c > 0.0);
    // R3: Curvilinear ILT reduces EPE and preserves QFT4 post-litho fidelity
    assert!(rep.r3_litho_unitary.fidelity_recovered);
    assert!(rep.r3_litho_unitary.epe_improvement_pct > 75.0);
    // R4: Richardson ZNE + Virtual Distillation + MLE Tomography + SO2 Vibronic GBS
    assert!(rep.r4_qem_vibronic.qem_passed);
    assert!(rep.r4_qem_vibronic.zne_error_reduction_factor > 5.0);
    assert!(rep.r4_qem_vibronic.tomography_mle_purity > 0.85);
}

#[test]
fn test_phase8_uvm_3dic_negf_and_research_hud() {
    let mut wb = UnifiedWorkbench::new_default();
    let _ = wb.execute_command("signoff qft4");
    let res = wb.execute_command("research all");
    assert!(res.contains("R6 UVM=true") && res.contains("R7 3DIC=true"), "Unexpected Phase 8 summary: {res}");

    let rep = wb.last_research.as_ref().expect("research report");
    let r6 = rep.r6_uvm.as_ref().expect("R6 UVM report present");
    assert_eq!(r6.phases_executed, 9);
    assert!(r6.scoreboard_passes >= 6);
    assert_eq!(r6.scoreboard_failures, 0);
    assert!(r6.x_propagation_verified);
    assert!(r6.uvm_passed);

    let r7 = rep.r7_3dic.as_ref().expect("R7 3DIC report present");
    assert!(r7.is_cooling_adequate);
    assert!(r7.microfluidic_peak_junction_temp_c < 65.0);
    assert!(r7.is_bond_compliant);
    assert!(r7.is_timing_closed);
    assert!(r7.negf_ion_ioff_ratio > 100.0);
    assert!(r7.track_passed);

    // Interactive Research HUD viewport renders valid BMP telemetry
    let view_msg = wb.execute_command("view research");
    assert!(view_msg.contains("ResearchHud"));
    assert_eq!(wb.active_view, ActiveWorkspaceView::ResearchHud);
    let hud_bmp = wb.render_active_view(1024, 640).to_bmp_bytes();
    assert_eq!(&hud_bmp[0..2], b"BM");
}

#[test]
fn test_phase9_ffi_dpi_and_in_memory_rest_api() {
    use diff_photonic_service::{HttpMethod, HttpRequest, PhotonicServiceServer};
    use std::collections::HashMap;

    // 1. Track R8 IEEE 1800 DPI-C svLogicVecVal + panic firewall boundary
    let mut wb = UnifiedWorkbench::new_default();
    let r8_out = wb.execute_command("research r8");
    assert!(r8_out.contains("Passed=true") && r8_out.contains("XDet=true"), "Unexpected R8 output: {r8_out}");

    // 2. Embedded Photon-EDA REST routes in diff_photonic_service (zero-TCP in-memory dispatch)
    let srv = PhotonicServiceServer::new_in_memory();

    let req_bridge = HttpRequest {
        method: HttpMethod::Post,
        path: "/api/v1/photon-eda/bridge-eval".into(),
        query_params: HashMap::new(),
        headers: HashMap::new(),
        body: r#"{"dac0_aval":18536,"dac0_bval":0}"#.into(),
    };
    let resp_bridge = srv.dispatch(&req_bridge);
    assert_eq!(resp_bridge.status_code, 200);
    let body_b = String::from_utf8_lossy(&resp_bridge.body);
    assert!(body_b.contains("\"success\": true") && body_b.contains("bar_transmission"));

    let req_signoff = HttpRequest {
        method: HttpMethod::Post,
        path: "/api/v1/photon-eda/signoff".into(),
        query_params: HashMap::new(),
        headers: HashMap::new(),
        body: r#"{"preset":"qft4"}"#.into(),
    };
    let resp_signoff = srv.dispatch(&req_signoff);
    assert_eq!(resp_signoff.status_code, 200);
    let body_s = String::from_utf8_lossy(&resp_signoff.body);
    assert!(body_s.contains("\"overall_signoff_passed\": true") && body_s.contains("\"tapeout_approved\": true"));

    let req_research = HttpRequest {
        method: HttpMethod::Post,
        path: "/api/v1/photon-eda/research".into(),
        query_params: HashMap::new(),
        headers: HashMap::new(),
        body: "{}".into(),
    };
    let resp_research = srv.dispatch(&req_research);
    assert_eq!(resp_research.status_code, 200);
    let body_r = String::from_utf8_lossy(&resp_research.body);
    assert!(body_r.contains("\"all_tracks_passed\": true") && body_r.contains("r8_ffi_dpi"));
}

#[test]
fn test_phase10_ultra_procedural_sim_and_rest_api() {
    use diff_photonic_service::{HttpMethod, HttpRequest, PhotonicServiceServer};
    use std::collections::HashMap;

    let mut wb = UnifiedWorkbench::new_default();
    let r9_out = wb.execute_command("research r9");
    assert!(
        r9_out.contains("FIFO rdata=0xF5555552") && r9_out.contains("Passed=true"),
        "Unexpected R9 output: {r9_out}"
    );

    let tmp_dir = std::env::temp_dir().join("photon_eda_cross_domain_ultra");
    let ultra_cmd = format!("ultra {}", tmp_dir.display());
    let ultra_out = wb.execute_command(&ultra_cmd);
    assert!(
        ultra_out.contains("Passed=true") && ultra_out.contains("0xF5555552"),
        "Unexpected ultra command output: {ultra_out}"
    );
    assert!(tmp_dir.join("vsim.vcd").exists());
    assert!(tmp_dir.join("switching_activity.saif").exists());
    assert!(tmp_dir.join("simulation_coverage.ucdb").exists());
    assert!(tmp_dir.join("ultra_evidence_ledger.json").exists());

    let srv = PhotonicServiceServer::new_in_memory();
    let req_ultra = HttpRequest {
        method: HttpMethod::Post,
        path: "/api/v1/photon-eda/ultra".into(),
        query_params: HashMap::new(),
        headers: HashMap::new(),
        body: r#"{"quick_bench":true}"#.into(),
    };
    let resp = srv.dispatch(&req_ultra);
    assert_eq!(resp.status_code, 200);
    let body = String::from_utf8_lossy(&resp.body);
    assert!(body.contains("\"all_evidence_passed\": true") && body.contains("0xF5555552"));
}
