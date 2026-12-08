//! Master Unified Workbench orchestrating HDL Simulation, Photonic Quantum Simulation,
//! Physical Layout, Electro-Photonic Bridge, and Closed-Loop Optimization.

use crate::panels::{
    CrossDomainEvent, HdlSimPanel, PhotonicPanel, PhysicalLayoutPanel, WorkbenchPanel,
};
use diff_photonic_gui::{PixelBuffer, Rgba};
use electro_photonic_bridge::{
    ClosedLoopConfig, ClosedLoopOptimizationReport, ClosedLoopVerifier, CoSimTraceRecorder,
    ConversionModel, CouplingMode, CrossDomainSignalRegistry, ElectroPhotonicBridge,
    MultiModeClosedLoopConfig, MultiModeClosedLoopReport, PhysicalMultiphysicsConfig,
    PhysicalMultiphysicsEngine, PhysicalMultiphysicsReport, ResearchEngine, ResearchSuiteReport,
    RtlCoSimDriver, TargetUnitaryPreset, UnifiedSignoffEngine, UnifiedSignoffReport,
};
use frontend::{CompilationOptions, SlangLoweringWorker, SourceFile};
use photon_eda_project::PhotonEdaProject;
use scheduler::{DeltaManager, StratifiedScheduler};
use sim_core::logic4::Logic4Val;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActiveWorkspaceView {
    Composite,
    HdlOnly,
    PhotonicOnly,
    PhysicalOnly,
    ResearchHud,
}

pub struct UnifiedWorkbench {
    pub project: PhotonEdaProject,
    pub bridge: ElectroPhotonicBridge,
    pub scheduler: StratifiedScheduler,
    pub rtl_driver: Option<RtlCoSimDriver>,
    pub trace_recorder: CoSimTraceRecorder,
    pub hdl_panel: HdlSimPanel,
    pub photonic_panel: PhotonicPanel,
    pub physical_panel: PhysicalLayoutPanel,
    pub active_view: ActiveWorkspaceView,
    pub selected_channel: usize,
    pub hovered_info: String,
    pub apply_thermal_feedback: bool,
    pub event_log: Vec<CrossDomainEvent>,
    pub last_optimization: Option<ClosedLoopOptimizationReport>,
    pub last_multimode_optimization: Option<MultiModeClosedLoopReport>,
    pub last_multiphysics: Option<PhysicalMultiphysicsReport>,
    pub last_signoff: Option<UnifiedSignoffReport>,
    pub last_research: Option<ResearchSuiteReport>,
    pub last_track_outputs: std::collections::BTreeMap<String, String>,
}

impl UnifiedWorkbench {
    /// Construct a default standalone unified workbench with 2-mode MZI bindings.
    pub fn new_default() -> Self {
        let mut proj = PhotonEdaProject::default();
        proj.project.name = "photon_eda_default".into();
        proj.hdl.top_module = "dac_driver_top".into();
        proj.photonic.num_modes = 2;

        let mut reg = CrossDomainSignalRegistry::new();
        let conv = ConversionModel::ThermoOpticDac {
            dac_bits: proj.photonic.dac_bits,
            v_ref: proj.photonic.dac_vref_v,
            resistance_ohm: proj.photonic.heater_resistance_ohm,
            p_pi_watts: proj.photonic.heater_p_pi_w,
        };
        reg.bind_hdl_to_photonic("dac_driver_top.heater_dac_0", 0, conv.clone());
        reg.bind_hdl_to_photonic("dac_driver_top.heater_dac_1", 1, conv);
        reg.bind_photonic_to_hdl(0, "dac_driver_top.det_out_0");

        let bridge = ElectroPhotonicBridge::new(reg, CouplingMode::EventDriven, 2);
        let hdl_panel = HdlSimPanel::new(&proj.hdl.top_module);
        let photonic_panel = PhotonicPanel::new(480, 320);
        let physical_panel = PhysicalLayoutPanel::new(&proj.photonic.pdk);

        Self {
            project: proj,
            bridge,
            scheduler: StratifiedScheduler::new(DeltaManager::default_limits()),
            rtl_driver: None,
            trace_recorder: CoSimTraceRecorder::new(512),
            hdl_panel,
            photonic_panel,
            physical_panel,
            active_view: ActiveWorkspaceView::Composite,
            selected_channel: 0,
            hovered_info: String::from("READY | HOVER OR CLICK PANELS TO INSPECT"),
            apply_thermal_feedback: false,
            event_log: Vec::new(),
            last_optimization: None,
            last_multimode_optimization: None,
            last_multiphysics: None,
            last_signoff: None,
            last_research: None,
            last_track_outputs: std::collections::BTreeMap::new(),
        }
    }

    /// Load a unified `photon_eda.toml` or `.json` manifest from disk.
    pub fn from_manifest(path: impl AsRef<Path>) -> Result<Self, String> {
        let proj = PhotonEdaProject::from_file(&path)?;
        let bridge = ElectroPhotonicBridge::from_project(&proj)?;
        let mut hdl_panel = HdlSimPanel::new(&proj.hdl.top_module);
        hdl_panel.registers.clear();
        for b in &proj.bridge.bindings {
            hdl_panel.set_register(&b.hdl_net, Logic4Val::from_u64(0));
        }

        // Resolve manifest HDL sources relative to manifest directory for live RTL driver
        let base_dir = path.as_ref().parent().unwrap_or_else(|| Path::new("."));
        let sources: Vec<SourceFile> = proj
            .hdl
            .sources
            .iter()
            .map(|s| SourceFile {
                path: base_dir.join(s),
                is_include: false,
            })
            .collect();
        let rtl_driver = if !sources.is_empty() {
            let mut worker = SlangLoweringWorker::new();
            let opts = CompilationOptions {
                top_module: proj.hdl.top_module.clone(),
                timescale: proj.hdl.timescale.clone(),
                defines: Vec::new(),
            };
            if let Ok((_, design)) = worker.compile_design_and_reclaim(&sources, &opts) {
                let mut loaded_texts = Vec::new();
                for sf in &sources {
                    if let Ok(txt) = fs::read_to_string(&sf.path) {
                        loaded_texts.push((sf.path.to_string_lossy().into_owned(), txt));
                    }
                }
                let drv = if !loaded_texts.is_empty() {
                    let borrowed: Vec<(&str, &str)> = loaded_texts
                        .iter()
                        .map(|(n, c)| (n.as_str(), c.as_str()))
                        .collect();
                    RtlCoSimDriver::from_sv_sources(&borrowed, design.clone())
                        .unwrap_or_else(|_| RtlCoSimDriver::from_design(design))
                } else {
                    RtlCoSimDriver::from_design(design)
                };
                for (net, val) in &drv.registers {
                    hdl_panel.set_register(net, *val);
                }
                Some(drv)
            } else {
                None
            }
        } else {
            None
        };

        let photonic_panel = PhotonicPanel::new(480, 320);
        let physical_panel = PhysicalLayoutPanel::new(&proj.photonic.pdk);
        let delta_mgr = DeltaManager::new(proj.hdl.max_active, proj.hdl.max_delta as u64);

        Ok(Self {
            project: proj,
            bridge,
            scheduler: StratifiedScheduler::new(delta_mgr),
            rtl_driver,
            trace_recorder: CoSimTraceRecorder::new(512),
            hdl_panel,
            photonic_panel,
            physical_panel,
            active_view: ActiveWorkspaceView::Composite,
            selected_channel: 0,
            hovered_info: String::from("READY | HOVER OR CLICK PANELS TO INSPECT"),
            apply_thermal_feedback: false,
            event_log: Vec::new(),
            last_optimization: None,
            last_multimode_optimization: None,
            last_multiphysics: None,
            last_signoff: None,
            last_research: None,
            last_track_outputs: std::collections::BTreeMap::new(),
        })
    }

    fn dispatch_event(&mut self, event: CrossDomainEvent) {
        self.hdl_panel.on_event(&event);
        self.photonic_panel.on_event(&event);
        self.physical_panel.on_event(&event);
        match &event {
            CrossDomainEvent::DacRegistersUpdated { hdl_net, code, .. } => {
                let v = Logic4Val::from_u64(*code as u64);
                if let Some(ref mut drv) = self.rtl_driver {
                    drv.registers.insert(hdl_net.clone(), v);
                    if let Some(ref proc_arc) = drv.proc_engine {
                        if let Ok(mut eng) = proc_arc.lock() {
                            let _ = eng.set_signal(hdl_net, v);
                        }
                    }
                }
            }
            CrossDomainEvent::OptimizationConverged { dac_codes, .. } => {
                let top = self.project.hdl.top_module.clone();
                if dac_codes.len() > self.bridge.num_heaters {
                    let est_modes = (((dac_codes.len() * 2) as f64).sqrt().ceil() as usize).max(4);
                    self.bridge
                        .resize_heater_bindings(&top, est_modes, dac_codes.len());
                }
                for (ch, &code) in dac_codes.iter().enumerate() {
                    let net = format!("{top}.heater_dac_{ch}");
                    let val = Logic4Val::from_u64(code as u64);
                    self.hdl_panel.set_register(&net, val);
                    if let Some(ref mut drv) = self.rtl_driver {
                        drv.registers.insert(net.clone(), val);
                        if let Some(ref proc_arc) = drv.proc_engine {
                            if let Ok(mut eng) = proc_arc.lock() {
                                let _ = eng.set_signal(&net, val);
                            }
                        }
                    }
                }
            }
            _ => {}
        }
        self.event_log.push(event);
    }

    /// Execute a cross-domain command across HDL, Photonic, Bridge, and Physical panels.
    pub fn execute_command(&mut self, cmd: &str) -> String {
        let trimmed = cmd.trim();
        if trimmed.is_empty() {
            return String::new();
        }
        let parts: Vec<&str> = trimmed.split_whitespace().collect();

        match parts[0].to_ascii_lowercase().as_str() {
            "help" => [
                "Photon-EDA Unified Commands:",
                "  status                  - Show HDL, Photonic, Bridge & Physical state",
                "  vlog                    - Elaborate HDL sources via frontend worker",
                "  set_dac <ch> <val>      - Set HDL DAC register (decimal or 0xHEX) & sync bridge",
                "  tune <delta>            - Adjust selected channel DAC by +/- delta LSB & refresh",
                "  step | run <N>ns        - Advance HDL/RTL scheduler & run co-simulation bridge",
                "  reset                   - Reset simulation time, traces & RTL driver registers",
                "  thermal [on|off]        - Run layout_sim Thermal+IR+PEX+LVS+DRC & toggle drift",
                "  sweep | tab <spec|mode|hom> - Switch photonic plot tab",
                "  view <composite|hdl|photonic|physical> - Switch active GUI viewport",
                "  optimize | verify_closed_loop - Run VJP optimization -> SV pkg -> HDL -> GDS/DRC",
                "  verify_qpu [qft4|hadamard4|bell|qft8|hadamard8|qft16|<unitary.json>] - Full QPU verify",
                "  qec                     - Evaluate GKP + 3D RHG lattice + MWPM/UF + Magic State QEC",
                "  cpo                     - Evaluate UCIe PHY + DWDM optical link + CPO thermal PID lock",
                "  onn                     - Evaluate PCM Sb2Se3 synapse + Optical Tensor Core ONN",
                "  signoff [preset]        - Execute full Phase 6 Tapeout Signoff (Gates G1-G8 + QEC/CPO/ONN)",
                "  research [r1|r2|r3|r4|all] - Run Phase 7 R&D tracks (Cryo, SMT, Curvilinear ILT, QEM+GBS)",
                "  drc                     - Run PDK DRC check on synthesized QPU layout",
                "  export_gds <path>       - Write fabrication-ready GDSII stream to disk",
                "  export_vcd <path>       - Write mixed-signal IEEE 1364 VCD trace to disk",
                "  export_csv <path>       - Write synchronized CSV time-series trace to disk",
                "  render <path.bmp>       - Render unified 3-panel composite dashboard BMP",
            ]
            .join("\n"),

            "status" => {
                let drc_ok = self
                    .physical_panel
                    .last_drc
                    .as_ref()
                    .map(|r| r.is_clean)
                    .unwrap_or(false);
                let syncs = self.bridge.coupler.sync_count;
                let bar_t = self
                    .photonic_panel
                    .last_snapshot
                    .as_ref()
                    .map(|s| s.transmission_matrix.get(0, 0).norm_sqr())
                    .unwrap_or(0.0);
                format!(
                    "Project: {} | Top: {} | Time: {} ns | Bridge Syncs: {} | Bar T: {:.4} | DRC Clean: {}",
                    self.project.project.name,
                    self.project.hdl.top_module,
                    self.hdl_panel.current_time_fs / 1_000_000,
                    syncs,
                    bar_t,
                    drc_ok
                )
            }

            "vlog" => {
                let sources: Vec<SourceFile> = if self.project.hdl.sources.is_empty() {
                    vec![SourceFile {
                        path: PathBuf::from("fifo_controller.sv"),
                        is_include: false,
                    }]
                } else {
                    self.project
                        .hdl
                        .sources
                        .iter()
                        .map(|s| SourceFile {
                            path: PathBuf::from(s),
                            is_include: false,
                        })
                        .collect()
                };
                let mut worker = SlangLoweringWorker::new();
                let opts = CompilationOptions {
                    top_module: self.project.hdl.top_module.clone(),
                    timescale: self.project.hdl.timescale.clone(),
                    defines: Vec::new(),
                };
                match worker.compile_and_reclaim(&sources, &opts) {
                    Ok(ir) => format!(
                        "[vlog] Elaborated '{}' ({} nets, {} processes, memory_reclaimed={})",
                        ir.top_name,
                        ir.nets.len(),
                        ir.process_count,
                        worker.memory_reclaimed
                    ),
                    Err(e) => format!("[vlog ERROR] {e}"),
                }
            }

            "set_dac" => {
                if parts.len() < 3 {
                    return "Usage: set_dac <channel_idx> <value_or_0xHEX>".into();
                }
                let ch: usize = match parts[1].parse() {
                    Ok(v) => v,
                    Err(_) => return format!("Invalid channel '{}'", parts[1]),
                };
                let val_u16: u16 = if let Some(hex) = parts[2].strip_prefix("0x").or_else(|| parts[2].strip_prefix("0X")) {
                    u16::from_str_radix(hex, 16).unwrap_or(0)
                } else {
                    parts[2].parse().unwrap_or(0)
                };
                let net_name = format!("{}.heater_dac_{}", self.project.hdl.top_module, ch);
                self.dispatch_event(CrossDomainEvent::DacRegistersUpdated {
                    channel: ch,
                    hdl_net: net_name.clone(),
                    code: val_u16,
                });
                self.sync_bridge_step(false)
            }

            "tune" | "wheel" => {
                let delta: i32 = parts.get(1).and_then(|s| s.parse().ok()).unwrap_or(256);
                let ch = self.selected_channel;
                let net_name = format!("{}.heater_dac_{}", self.project.hdl.top_module, ch);
                let cur = self
                    .hdl_panel
                    .registers
                    .get(&net_name)
                    .map(|v| if v.is_2state() { v.aval as i32 } else { 0 })
                    .unwrap_or(0);
                let next_u16 = (cur + delta).clamp(0, 65535) as u16;
                self.dispatch_event(CrossDomainEvent::DacRegistersUpdated {
                    channel: ch,
                    hdl_net: net_name.clone(),
                    code: next_u16,
                });
                let msg = self.sync_bridge_step(true);
                if self.apply_thermal_feedback {
                    let _ = self.run_multiphysics_pass();
                }
                format!("[tune ch{ch} -> 0x{next_u16:04X}] {msg}")
            }

            "step" => {
                if let Some(ref mut drv) = self.rtl_driver {
                    let wl_m = self.project.photonic.target_wavelength_nm * 1e-9;
                    let mut input_fock = vec![0usize; self.bridge.num_modes.max(2)];
                    input_fock[0] = 1;
                    if input_fock.len() > 1 {
                        input_fock[1] = 1;
                    }
                    let step_out = drv.step_cycle(
                        &mut self.scheduler,
                        &mut self.bridge,
                        &mut self.trace_recorder,
                        wl_m,
                        &input_fock,
                        0.5,
                    );
                    self.hdl_panel.current_time_fs = drv.cycle * drv.clk_period_fs;
                    for (k, v) in &drv.registers {
                        self.hdl_panel.set_register(k, *v);
                    }
                    self.hdl_panel.trace_history = self.trace_recorder.samples.iter().cloned().collect();
                    if let Some(out) = step_out {
                        self.photonic_panel.update_from_cosim(&out);
                        let t_bar = out.snapshot.transmission_matrix.get(0, 0).norm_sqr();
                        format!(
                            "[rtl-step cyc={}] @{}ns | Bar T={:.4} | Traces={}",
                            drv.cycle,
                            self.hdl_panel.current_time_fs / 1_000_000,
                            t_bar,
                            self.trace_recorder.len()
                        )
                    } else {
                        format!("[rtl-step cyc={}] @{}ns", drv.cycle, self.hdl_panel.current_time_fs / 1_000_000)
                    }
                } else {
                    self.hdl_panel.current_time_fs += 1_000_000;
                    let _ = self.scheduler.step_region();
                    self.dispatch_event(CrossDomainEvent::WaveformTimeChanged {
                        time_fs: self.hdl_panel.current_time_fs,
                    });
                    self.sync_bridge_step(true)
                }
            }

            "run" => {
                let ns: u64 = parts
                    .get(1)
                    .map(|s| s.trim_end_matches("ns").parse().unwrap_or(10))
                    .unwrap_or(10);
                if let Some(ref mut drv) = self.rtl_driver {
                    let cycles = (ns / 10).max(1);
                    let wl_m = self.project.photonic.target_wavelength_nm * 1e-9;
                    let mut input_fock = vec![0usize; self.bridge.num_modes.max(2)];
                    input_fock[0] = 1;
                    if input_fock.len() > 1 {
                        input_fock[1] = 1;
                    }
                    for _ in 0..cycles {
                        if let Some(out) = drv.step_cycle(
                            &mut self.scheduler,
                            &mut self.bridge,
                            &mut self.trace_recorder,
                            wl_m,
                            &input_fock,
                            0.5,
                        ) {
                            self.photonic_panel.update_from_cosim(&out);
                        }
                    }
                    self.hdl_panel.current_time_fs = drv.cycle * drv.clk_period_fs;
                    for (k, v) in &drv.registers {
                        self.hdl_panel.set_register(k, *v);
                    }
                    self.hdl_panel.trace_history = self.trace_recorder.samples.iter().cloned().collect();
                    let bar_t = self
                        .photonic_panel
                        .last_snapshot
                        .as_ref()
                        .map(|s| s.transmission_matrix.get(0, 0).norm_sqr())
                        .unwrap_or(0.0);
                    format!(
                        "[rtl-run {cycles} cyc] @{}ns | Bar T={:.4} | Traces={}",
                        self.hdl_panel.current_time_fs / 1_000_000,
                        bar_t,
                        self.trace_recorder.len()
                    )
                } else {
                    self.hdl_panel.current_time_fs += ns * 1_000_000;
                    for _ in 0..17 {
                        let _ = self.scheduler.step_region();
                    }
                    self.dispatch_event(CrossDomainEvent::WaveformTimeChanged {
                        time_fs: self.hdl_panel.current_time_fs,
                    });
                    self.sync_bridge_step(true)
                }
            }

            "reset" => {
                self.trace_recorder.clear();
                self.hdl_panel.trace_history.clear();
                self.hdl_panel.scrubbed_time_fs = None;
                self.hdl_panel.current_time_fs = 0;
                if let Some(ref mut drv) = self.rtl_driver {
                    drv.reset();
                    for (k, v) in &drv.registers {
                        self.hdl_panel.set_register(k, *v);
                    }
                }
                self.bridge.set_physical_thermal_drift(Vec::new(), false);
                self.apply_thermal_feedback = false;
                let msg = self.sync_bridge_step(true);
                format!("[shell] Reset complete | {msg}")
            }

            "thermal" => {
                if let Some(arg) = parts.get(1) {
                    self.apply_thermal_feedback = !arg.eq_ignore_ascii_case("off");
                } else {
                    self.apply_thermal_feedback = true;
                }
                let mp = self.run_multiphysics_pass();
                if self.apply_thermal_feedback {
                    self.bridge
                        .set_physical_thermal_drift(mp.per_cell_phase_drift_rad.clone(), true);
                } else {
                    self.bridge.set_physical_thermal_drift(Vec::new(), false);
                }
                let sync_msg = self.sync_bridge_step(true);
                format!(
                    "[multiphysics thermal={}] PeakT={:.1}C | IR-Drop={:.2}mV | PEX={:.1}ps | LVS={} | {}",
                    self.apply_thermal_feedback,
                    mp.peak_temp_c,
                    mp.max_ir_drop_mv,
                    mp.pex_elmore_delay_ps,
                    mp.lvs_matched,
                    sync_msg
                )
            }

            "sweep" | "tab" => {
                let events = self.photonic_panel.on_command(trimmed);
                for ev in events {
                    self.dispatch_event(ev);
                }
                format!("[photonic] Active view: {:?}", self.photonic_panel.inner.active_tab)
            }

            "view" => {
                let target = parts.get(1).copied().unwrap_or("composite").to_ascii_lowercase();
                self.active_view = match target.as_str() {
                    "hdl" => ActiveWorkspaceView::HdlOnly,
                    "photonic" | "quantum" => ActiveWorkspaceView::PhotonicOnly,
                    "physical" | "layout" | "pdk" => ActiveWorkspaceView::PhysicalOnly,
                    "research" | "hud" | "signoff" => ActiveWorkspaceView::ResearchHud,
                    _ => ActiveWorkspaceView::Composite,
                };
                format!("[shell] Active workspace view: {:?}", self.active_view)
            }

            "optimize" | "verify_closed_loop" => {
                let cfg = ClosedLoopConfig {
                    wavelength_m: self.project.photonic.target_wavelength_nm * 1e-9,
                    p_pi_watts: self.project.photonic.heater_p_pi_w,
                    resistance_ohm: self.project.photonic.heater_resistance_ohm,
                    dac_bits: self.project.photonic.dac_bits,
                    dac_vref_v: self.project.photonic.dac_vref_v,
                    ..ClosedLoopConfig::default()
                };
                match ClosedLoopVerifier::run_mzi_closed_loop(&cfg) {
                    Ok(rep) => {
                        let summary = format!(
                            "[closed-loop] Passed={} | Iters={} | Bar T: {:.4} -> {:.4} (HDL verified: {:.4}) | DAC={:?} | DRC Clean={} | GDS={} B",
                            rep.closed_loop_passed,
                            rep.iterations_run,
                            rep.initial_bar_transmission,
                            rep.optimized_bar_transmission,
                            rep.verified_hdl_bar_transmission,
                            rep.dac_codes,
                            rep.drc_report.is_clean,
                            rep.gds_byte_len,
                        );
                        let dac_codes = rep.dac_codes.clone();
                        let top = self.project.hdl.top_module.clone();
                        self.bridge.resize_heater_bindings(&top, 2, dac_codes.len());
                        self.dispatch_event(CrossDomainEvent::OptimizationConverged {
                            verified_transmission: rep.verified_hdl_bar_transmission,
                            dac_codes,
                        });
                        let _ = self.sync_bridge_step(true);
                        self.last_optimization = Some(rep);
                        summary
                    }
                    Err(e) => format!("[closed-loop ERROR] {e}"),
                }
            }

            "verify_qpu" => {
                let arg = parts.get(1).copied().unwrap_or("qft4");
                let (preset, custom_unitary_json) = if arg.ends_with(".json") {
                    match fs::read_to_string(arg) {
                        Ok(txt) => (TargetUnitaryPreset::Qft4, Some(txt)),
                        Err(e) => return format!("[phase2-qpu ERROR] Failed to read '{arg}': {e}"),
                    }
                } else {
                    (
                        TargetUnitaryPreset::from_str_loose(arg)
                            .unwrap_or(TargetUnitaryPreset::Qft4),
                        None,
                    )
                };
                let cfg = MultiModeClosedLoopConfig {
                    preset,
                    thermal_crosstalk_coeff: self.project.bridge.thermal_crosstalk_coeff,
                    p_pi_watts: self.project.photonic.heater_p_pi_w,
                    resistance_ohm: self.project.photonic.heater_resistance_ohm,
                    dac_bits: self.project.photonic.dac_bits,
                    dac_vref_v: self.project.photonic.dac_vref_v,
                    custom_unitary_json,
                    ..MultiModeClosedLoopConfig::default()
                };
                match ClosedLoopVerifier::run_multimode_closed_loop(&cfg) {
                    Ok(rep) => {
                        let summary = format!(
                            "[phase2-qpu] Passed={} | Modes={} | Heaters={} | Fidelity: {:.4} -> {:.4} (HDL={:.4}, CornerMin={:.4}) | Power={:.1}mW | Settle={} cyc ({:.1}us) | SVA={}/{} | DRC={} | GDS={} B",
                            rep.closed_loop_passed,
                            rep.num_modes,
                            rep.num_heaters,
                            rep.uncalibrated_fidelity,
                            rep.calibrated_fidelity,
                            rep.verified_hdl_fidelity,
                            rep.worst_corner_fidelity,
                            rep.total_heater_power_mw,
                            rep.hdl_settling_cycles,
                            rep.thermal_settling_time_us,
                            rep.sva_assertions_passed,
                            rep.sva_assertions_failed,
                            rep.drc_report.is_clean,
                            rep.gds_byte_len,
                        );
                        if let Some(ref mp) = rep.multiphysics_report {
                            self.physical_panel.multiphysics = Some(mp.clone());
                            self.last_multiphysics = Some(mp.clone());
                        }
                        self.physical_panel.cell_count = rep.num_mzi_cells;
                        self.physical_panel.last_gds_bytes = rep.gds_byte_len;
                        self.physical_panel.last_drc = Some(rep.drc_report.clone());
                        let top = self.project.hdl.top_module.clone();
                        self.bridge
                            .resize_heater_bindings(&top, rep.num_modes, rep.num_heaters.max(rep.dac_codes.len()));
                        self.dispatch_event(CrossDomainEvent::OptimizationConverged {
                            verified_transmission: rep.verified_hdl_fidelity,
                            dac_codes: rep.dac_codes.clone(),
                        });
                        let _ = self.sync_bridge_step(true);
                        self.last_multimode_optimization = Some(rep);
                        summary
                    }
                    Err(e) => format!("[phase2-qpu ERROR] {e}"),
                }
            }

            "drc" => {
                let events = self.physical_panel.on_command("drc");
                for ev in events {
                    self.dispatch_event(ev);
                }
                let mp = self.run_multiphysics_pass();
                let clean = self
                    .physical_panel
                    .last_drc
                    .as_ref()
                    .map(|r| r.is_clean)
                    .unwrap_or(false);
                format!(
                    "[physical] PDK DRC clean={clean}, cells={}, PeakT={:.1}C, LVS={}, IR={:.2}mV",
                    self.physical_panel.cell_count,
                    mp.peak_temp_c,
                    mp.lvs_matched,
                    mp.max_ir_drop_mv
                )
            }

            "qec" => {
                let q = UnifiedSignoffEngine::evaluate_qec(12.0, 5, 0.002);
                format!(
                    "[qec] GKP <S_q,S_p>=({:.3},{:.3}) | RHG Defects={} | MWPM={} ({} pairs) | UF={} | Distill Err={:.2e} -> Logical={:.2e}",
                    q.gkp_stabilizer_q,
                    q.gkp_stabilizer_p,
                    q.rhg_defect_count,
                    q.mwpm_success,
                    q.mwpm_matched_pairs,
                    q.union_find_success,
                    q.magic_distilled_error,
                    q.logical_error_rate
                )
            }

            "cpo" => {
                let c = UnifiedSignoffEngine::evaluate_cpo(64.0, 32, 1200.0);
                format!(
                    "[cpo] UCIe={:.2} Tbps (Eye={:.1}mV, BER={:.2e}) | DWDM Ch={} Margin={:.2}dB OSNR={:.1}dB Viable={} | CPO Temp={:.1}C PID={:.1}mW Locked={}",
                    c.ucie_bandwidth_tbps,
                    c.ucie_eye_height_mv,
                    c.ucie_ber,
                    c.dwdm_channels,
                    c.dwdm_margin_db,
                    c.dwdm_osnr_db,
                    c.dwdm_viable,
                    c.cpo_temp_c,
                    c.cpo_pid_power_mw,
                    c.cpo_locked
                )
            }

            "onn" => {
                let n = UnifiedSignoffEngine::evaluate_neuromorphic(4, 0.005);
                format!(
                    "[onn] Dim={} PCM={} T={:.3} dPhi={:.3}rad | MVM Norm={:.3} | Loss {:.4}->{:.4} Reduced={}",
                    n.dimension,
                    n.pcm_material,
                    n.pcm_transmittance,
                    n.pcm_phase_shift_rad,
                    n.mvm_output_norm,
                    n.initial_loss,
                    n.final_loss,
                    n.loss_reduced
                )
            }

            "signoff" => {
                let preset = parts
                    .get(1)
                    .and_then(|s| TargetUnitaryPreset::from_str_loose(s).ok())
                    .unwrap_or(TargetUnitaryPreset::Qft4);
                match UnifiedSignoffEngine::run_full_signoff(preset, Some(&self.trace_recorder)) {
                    Ok(rep) => {
                        let summary = format!(
                            "[signoff] Approved={} | Tapeout(G1-G8)={} | ToggleCov={:.1}% | QPU HDL={:.4} | QEC MWPM={} | CPO Locked={} Viable={} | ONN LossReduced={}",
                            rep.overall_signoff_passed,
                            rep.pre_silicon_signoff.tapeout_approved,
                            rep.ucis_toggle_coverage_pct,
                            rep.qpu_report.verified_hdl_fidelity,
                            rep.qec.mwpm_success,
                            rep.cpo.cpo_locked,
                            rep.cpo.dwdm_viable,
                            rep.neuromorphic.loss_reduced,
                        );
                        if let Some(ref mp) = rep.qpu_report.multiphysics_report {
                            self.physical_panel.multiphysics = Some(mp.clone());
                            self.last_multiphysics = Some(mp.clone());
                        }
                        self.last_signoff = Some(rep);
                        summary
                    }
                    Err(e) => format!("[signoff ERROR] {e}"),
                }
            }

            "research" => {
                let mode = parts.get(1).copied().unwrap_or("all").to_ascii_lowercase();
                let out_txt = match mode.as_str() {
                    "r1" | "cryo" => {
                        let r1 = ResearchEngine::evaluate_cryo_superconducting_r1();
                        let s = format!(
                            "[research-R1] T={:.1}K | Delay={:.2}ps (+{:.1}% speedup) | Nb Z0={:.1}Ohm Lk={:.1}% QuenchSafe={} | Cryo EO BarT={:.4} SpecOK={}",
                            r1.cryo_temp_k, r1.cryo_delay_ps, r1.speedup_vs_300k_pct,
                            r1.nb_cpw_z0_ohms, r1.nb_kinetic_inductance_pct, r1.is_quench_safe,
                            r1.cryo_eo_bar_transmission, r1.satisfies_cryo_spec
                        );
                        self.last_track_outputs.insert("R1".into(), s.clone());
                        s
                    }
                    "r2" | "smt" => match ResearchEngine::evaluate_formal_smt_safety_r2(125.0) {
                        Ok(r2) => {
                            let s = format!(
                                "[research-R2] Tier={} | DAC=({}, {}) | BarT={:.4} | PeakT={:.1}C (Margin={:.1}C) | Safe={}",
                                r2.solver_tier, r2.synthesized_dac0, r2.synthesized_dac1,
                                r2.verified_bar_transmission, r2.physical_peak_temp_c,
                                r2.thermal_safety_margin_c, r2.formal_safety_passed
                            );
                            self.last_track_outputs.insert("R2".into(), s.clone());
                            s
                        }
                        Err(e) => format!("[research-R2 ERROR] {e}"),
                    },
                    "r3" | "ilt" => {
                        let r3 = ResearchEngine::evaluate_litho_to_unitary_r3();
                        let s = format!(
                            "[research-R3] EPE {:.2}nm -> {:.2}nm ({:.1}% imp) | n_eff nom={:.4} man={:.4} ilt={:.4} | QFT4 Fid {:.4} -> {:.4} Recovered={}",
                            r3.baseline_manhattan_epe_nm, r3.curvilinear_ilt_epe_nm, r3.epe_improvement_pct,
                            r3.nominal_neff, r3.manhattan_neff, r3.curvilinear_neff,
                            r3.manhattan_unitary_fidelity, r3.curvilinear_unitary_fidelity, r3.fidelity_recovered
                        );
                        self.last_track_outputs.insert("R3".into(), s.clone());
                        s
                    }
                    "r4" | "qem" | "gbs" => {
                        let r4 = ResearchEngine::evaluate_nisq_qem_vibronic_r4();
                        let s = format!(
                            "[research-R4] Raw={:.4} -> ZNE={:.4} ({:.1}x err red) VD={:.4} | MLE Purity={:.3} | {} Peaks={} Passed={}",
                            r4.unmitigated_expectation, r4.zne_richardson_mitigated,
                            r4.zne_error_reduction_factor, r4.vd_purified_expectation,
                            r4.tomography_mle_purity, r4.vibronic_molecule,
                            r4.vibronic_peaks_count, r4.qem_passed
                        );
                        self.last_track_outputs.insert("R4".into(), s.clone());
                        s
                    }
                    "r6" | "uvm" => match ResearchEngine::evaluate_uvm_photonic_r6() {
                        Ok(r6) => {
                            let s = format!(
                                "[research-R6] Test={} | Phases={} | Tx={} Scoreboard={}/{} | XVerif={} Passed={}",
                                r6.uvm_test_name, r6.phases_executed, r6.transactions_checked,
                                r6.scoreboard_passes, r6.scoreboard_failures, r6.x_propagation_verified, r6.uvm_passed
                            );
                            self.last_track_outputs.insert("R6".into(), s.clone());
                            s
                        }
                        Err(e) => format!("[research-R6 ERROR] {e}"),
                    },
                    "r7" | "3dic" => {
                        let r7 = ResearchEngine::evaluate_advanced_3dic_r7();
                        let s = format!(
                            "[research-R7] Cooling={} (T_j={:.1}C, h={:.0}W/m2K) | Bond={} ({:.2}mOhm) | SSTA Yield={:.1}% | NEGF Ion/Ioff={:.1e} Passed={}",
                            r7.is_cooling_adequate, r7.microfluidic_peak_junction_temp_c, r7.microfluidic_h_conv_w_m2_k,
                            r7.is_bond_compliant, r7.hybrid_bond_resistance_mohm, r7.ssta_timing_yield_pct,
                            r7.negf_ion_ioff_ratio, r7.track_passed
                        );
                        self.last_track_outputs.insert("R7".into(), s.clone());
                        s
                    }
                    "r8" | "dpi" => match ResearchEngine::evaluate_ffi_dpi_r8() {
                        Ok(r8) => {
                            let s = format!(
                                "[research-R8] Scope={} | aval={} BarT={:.4} | XDet={} FirewallClean={} Passed={}",
                                r8.dpi_scope_name, r8.calibrated_vec_aval, r8.calibrated_bar_transmission,
                                r8.x_injection_detected, r8.panic_firewall_clean, r8.ffi_dpi_passed
                            );
                            self.last_track_outputs.insert("R8".into(), s.clone());
                            s
                        }
                        Err(e) => format!("[research-R8 ERROR] {e}"),
                    },
                    "r9" | "ultra" => match ResearchEngine::evaluate_ultra_sim_r9() {
                        Ok(r9) => {
                            let s = format!(
                                "[research-R9] FIFO rdata={} | SimTime={}ps Ev={} NBA={} | Line={:.1}% FSM={:.1}% | SoA={:.1} Mops/s ({:.2}x) PDES={:.2}x Wheel={:.2} Mevents/s | Passed={}",
                                r9.fifo_rdata_hex, r9.sim_time_ps, r9.events_executed, r9.nba_commits,
                                r9.ucis_line_pct, r9.ucis_fsm_state_pct,
                                r9.soa_parallel_and_mops, r9.soa_speedup_x, r9.pdes_speedup_x,
                                r9.slotted_wheel_mevents_per_sec, r9.procedural_passed
                            );
                            self.last_track_outputs.insert("R9".into(), s.clone());
                            s
                        }
                        Err(e) => format!("[research-R9 ERROR] {e}"),
                    },
                    _ => match ResearchEngine::run_all_research_tracks() {
                        Ok(rep) => {
                            let r6_ok = rep.r6_uvm.as_ref().map(|x| x.uvm_passed).unwrap_or(false);
                            let r7_ok = rep.r7_3dic.as_ref().map(|x| x.track_passed).unwrap_or(false);
                            let r8_ok = rep.r8_ffi_dpi.as_ref().map(|x| x.ffi_dpi_passed).unwrap_or(false);
                            let r9_ok = rep.r9_ultra_sim.as_ref().map(|x| x.procedural_passed).unwrap_or(false);
                            let summary = format!(
                                "[research-ALL] Passed={} | R1 Cryo={} ({:.1}% speed, EO T={:.3}) | R2 SMT={} (PeakT={:.1}C) | R3 ILT={} (Fid {:.4}->{:.4}) | R4 QEM={} (ZNE {:.1}x, Purity={:.3}) | R6 UVM={} | R7 3DIC={} | R8 DPI={} | R9 Ultra={}",
                                rep.all_tracks_passed,
                                rep.r1_cryo.satisfies_cryo_spec, rep.r1_cryo.speedup_vs_300k_pct, rep.r1_cryo.cryo_eo_bar_transmission,
                                rep.r2_formal_smt.formal_safety_passed, rep.r2_formal_smt.physical_peak_temp_c,
                                rep.r3_litho_unitary.fidelity_recovered, rep.r3_litho_unitary.manhattan_unitary_fidelity, rep.r3_litho_unitary.curvilinear_unitary_fidelity,
                                rep.r4_qem_vibronic.qem_passed, rep.r4_qem_vibronic.zne_error_reduction_factor, rep.r4_qem_vibronic.tomography_mle_purity,
                                r6_ok, r7_ok, r8_ok, r9_ok,
                            );
                            self.last_track_outputs.insert("ALL".into(), summary.clone());
                            self.last_research = Some(rep);
                            summary
                        }
                        Err(e) => format!("[research-ALL ERROR] {e}"),
                    },
                };
                out_txt
            }

            "export_vcd" => {
                let out_path = parts.get(1).copied().unwrap_or("photon_eda_trace.vcd");
                let vcd = self.trace_recorder.to_vcd(&self.project.hdl.top_module);
                match fs::write(out_path, &vcd) {
                    Ok(()) => format!("[trace] Exported VCD ({} samples, {} bytes) to {}", self.trace_recorder.len(), vcd.len(), out_path),
                    Err(e) => format!("[trace ERROR] Failed to write '{}': {e}", out_path),
                }
            }

            "export_csv" => {
                let out_path = parts.get(1).copied().unwrap_or("photon_eda_trace.csv");
                let csv = self.trace_recorder.to_csv();
                match fs::write(out_path, &csv) {
                    Ok(()) => format!("[trace] Exported CSV ({} samples, {} bytes) to {}", self.trace_recorder.len(), csv.len(), out_path),
                    Err(e) => format!("[trace ERROR] Failed to write '{}': {e}", out_path),
                }
            }

            "export_gds" => {
                let out_path = parts
                    .get(1)
                    .copied()
                    .filter(|s| !s.is_empty())
                    .unwrap_or_else(|| {
                        if self.project.physical.gdsii_output.is_empty() {
                            "photon_eda_out.gds"
                        } else {
                            self.project.physical.gdsii_output.as_str()
                        }
                    });
                let bytes = self.physical_panel.synthesize_and_check();
                if let Some(parent) = Path::new(out_path).parent() {
                    if !parent.as_os_str().is_empty() {
                        let _ = fs::create_dir_all(parent);
                    }
                }
                match fs::write(out_path, &bytes) {
                    Ok(()) => format!("[physical] Exported {} bytes GDSII to {}", bytes.len(), out_path),
                    Err(e) => format!("[physical ERROR] Failed to write '{}': {e}", out_path),
                }
            }

            "ultra" => {
                let out_dir = parts.get(1).copied().unwrap_or("work/ultra_evidence");
                match ultra_sim::UltraEvidenceSuite::run_and_emit(out_dir, true) {
                    Ok(rep) => format!(
                        "[ultra] Passed={} | FIFO rdata={} | DAC {}->{} | SoA={:.1} Mops/s ({:.2}x) | PDES={:.2}x | Wheel={:.2} Mevents/s | Artifacts={} | Ledger={}/ultra_evidence_ledger.json",
                        rep.all_evidence_passed,
                        rep.proofs.fifo_rdata_hex,
                        rep.proofs.dac_driver_initial_hex,
                        rep.proofs.dac_driver_feedback_hex,
                        rep.benchmark.soa_parallel_and_mops,
                        rep.benchmark.soa_speedup_x,
                        rep.benchmark.pdes_speedup_x,
                        rep.benchmark.slotted_wheel_mevents_per_sec,
                        rep.artifacts.len(),
                        out_dir,
                    ),
                    Err(e) => format!("[ultra ERROR] {e}"),
                }
            }

            "render" => {
                let out_path = parts.get(1).copied().unwrap_or("photon_eda_dashboard.bmp");
                let buf = self.render_composite_dashboard(1024, 640);
                let bmp = buf.to_bmp_bytes();
                match fs::write(out_path, &bmp) {
                    Ok(()) => format!("[shell] Rendered unified 3-panel dashboard ({} bytes) to {}", bmp.len(), out_path),
                    Err(e) => format!("[shell ERROR] Failed to write '{}': {e}", out_path),
                }
            }

            _ => format!("Unknown command '{}'. Type 'help' for available commands.", parts[0]),
        }
    }

    fn sync_bridge_step(&mut self, is_end: bool) -> String {
        let wl_m = self.project.photonic.target_wavelength_nm * 1e-9;
        let mut input_fock = vec![0usize; self.bridge.num_modes.max(2)];
        input_fock[0] = 1;
        if input_fock.len() > 1 {
            input_fock[1] = 1;
        }

        if let Some(out) = self.bridge.step_co_sim(
            self.hdl_panel.current_time_fs,
            &self.hdl_panel.registers,
            wl_m,
            &input_fock,
            0.5,
            is_end,
        ) {
            self.trace_recorder.record_step(&self.hdl_panel.registers, &out);
            self.hdl_panel.trace_history = self.trace_recorder.samples.iter().cloned().collect();
            self.photonic_panel.update_from_cosim(&out);
            for (det_net, val) in &out.detector_digital_outputs {
                self.hdl_panel.set_register(det_net, *val);
            }
            let t_bar = out.snapshot.transmission_matrix.get(0, 0).norm_sqr();
            let t_cross = out.snapshot.transmission_matrix.get(1, 0).norm_sqr();
            self.dispatch_event(CrossDomainEvent::PhotonStateChanged {
                fock_state: input_fock,
                bar_transmission: t_bar,
                cross_transmission: t_cross,
            });
            format!(
                "[bridge] Synced @ {}ns | Phases={:?} | Bar T={:.4} | Cross T={:.4} | X-unknown={}",
                out.time_fs / 1_000_000,
                out.snapshot.phase_angles_rad,
                t_bar,
                t_cross,
                out.snapshot.is_unknown_x
            )
        } else {
            "[bridge] No dirty DAC registers (skipped under EventDriven coupling)".into()
        }
    }

    fn run_multiphysics_pass(&mut self) -> PhysicalMultiphysicsReport {
        let count = self.physical_panel.cell_count.max(self.bridge.num_heaters).max(1);
        let r_ohm = self.bridge.default_resistance_ohm.max(1e-6);
        let mut powers = vec![0.0; count];
        if let Some(ref snap) = self.photonic_panel.last_snapshot {
            for (i, &v) in snap.heater_voltages_v.iter().enumerate() {
                if i < count && v.is_finite() {
                    powers[i] = (v * v) / r_ohm;
                }
            }
        }
        let phys_cfg = PhysicalMultiphysicsConfig {
            nominal_vdd_v: self.bridge.default_v_ref,
            ..PhysicalMultiphysicsConfig::default()
        };
        let wl_m = self.project.photonic.target_wavelength_nm * 1e-9;
        let report = PhysicalMultiphysicsEngine::evaluate_chip(count, &powers, wl_m, &phys_cfg);
        self.physical_panel.multiphysics = Some(report.clone());
        self.last_multiphysics = Some(report.clone());
        report
    }

    /// Composite all three domain panels (`HdlSimPanel`, `PhotonicPanel`, `PhysicalLayoutPanel`)
    /// plus the live bottom hover/selection status bar into one RGBA `PixelBuffer`.
    pub fn render_composite_dashboard(&self, width: usize, height: usize) -> PixelBuffer {
        let mut master = PixelBuffer::new(width, height, Rgba::DARK_BG);
        let top_bar_h = 28;
        let bot_bar_h = 20usize;
        master.draw_rect(
            0,
            0,
            width as i32,
            top_bar_h,
            Rgba::GRID_LINE,
            Some(Rgba::ELEVATED_BG),
        );
        master.draw_text(
            12,
            10,
            &format!(
                "PHOTON-EDA WORKBENCH [{}] CH:{} THERM:{}",
                self.project.project.name.to_uppercase(),
                self.selected_channel,
                if self.apply_thermal_feedback { "ON" } else { "OFF" }
            ),
            Rgba::WHITE,
        );

        let body_h = height.saturating_sub(top_bar_h as usize + bot_bar_h + 2);
        let left_w = width / 2;
        let right_w = width - left_w;
        let half_h = body_h / 2;

        // Top-Left: HDL Panel
        let mut hdl_buf = PixelBuffer::new(left_w, half_h, Rgba::DARK_BG);
        self.hdl_panel.render_panel(&mut hdl_buf);
        blit_subbuffer(&mut master, &hdl_buf, 0, top_bar_h as usize);

        // Bottom-Left: Physical Layout Panel
        let mut phys_buf = PixelBuffer::new(left_w, body_h - half_h, Rgba::DARK_BG);
        self.physical_panel.render_panel(&mut phys_buf);
        blit_subbuffer(&mut master, &phys_buf, 0, top_bar_h as usize + half_h);

        // Right Half: Photonic Quantum Panel
        let mut pho_buf = PixelBuffer::new(right_w, body_h, Rgba::DARK_BG);
        self.photonic_panel.render_panel(&mut pho_buf);
        blit_subbuffer(&mut master, &pho_buf, left_w, top_bar_h as usize);

        // Bottom Interactive Status Bar
        let status_y = height.saturating_sub(bot_bar_h) as i32;
        master.draw_rect(0, status_y, width as i32, bot_bar_h as i32, Rgba::GRID_LINE, Some(Rgba::ELEVATED_BG));
        master.draw_text(8, status_y + 6, &self.hovered_info, Rgba::YELLOW);

        master
    }

    /// Render interactive Research & Tapeout Signoff Telemetry HUD (`ActiveWorkspaceView::ResearchHud`).
    pub fn render_research_hud(&self, width: usize, height: usize) -> PixelBuffer {
        let mut buf = PixelBuffer::new(width, height, Rgba::DARK_BG);
        buf.draw_rect(0, 0, width as i32, 28, Rgba::GRID_LINE, Some(Rgba::ELEVATED_BG));
        buf.draw_text(12, 10, "PHOTON-EDA RESEARCH & SIGNOFF TELEMETRY HUD (R1-R9 / G1-G8)", Rgba::CYAN);

        let mut rows: Vec<(String, bool)> = Vec::new();
        if let Some(ref s) = self.last_signoff {
            rows.push((
                format!(
                    "SIGNOFF G1-G8: APPROVED={} TOGGLE={:.1}% QEC={} CPO={} ONN={}",
                    s.pre_silicon_signoff.tapeout_approved,
                    s.ucis_toggle_coverage_pct,
                    s.qec.mwpm_success,
                    s.cpo.cpo_locked && s.cpo.dwdm_viable,
                    s.neuromorphic.loss_reduced
                ),
                s.overall_signoff_passed,
            ));
        } else {
            rows.push(("SIGNOFF G1-G8: RUN 'signoff' OR CLICK SIGNOFF BUTTON".into(), false));
        }

        if let Some(ref r) = self.last_research {
            rows.push((
                format!(
                    "R1 CRYO-4.2K: SPEEDUP=+{:.1}% NB_QUENCH_SAFE={} EO_BAR={:.4}",
                    r.r1_cryo.speedup_vs_300k_pct, r.r1_cryo.is_quench_safe, r.r1_cryo.cryo_eo_bar_transmission
                ),
                r.r1_cryo.satisfies_cryo_spec,
            ));
            rows.push((
                format!(
                    "R2 FORMAL SMT: TIER={} DAC=({},{}) PEAK_T={:.1}C",
                    r.r2_formal_smt.solver_tier, r.r2_formal_smt.synthesized_dac0,
                    r.r2_formal_smt.synthesized_dac1, r.r2_formal_smt.physical_peak_temp_c
                ),
                r.r2_formal_smt.formal_safety_passed,
            ));
            rows.push((
                format!(
                    "R3 LITHO->UNITARY: EPE_IMP={:.1}% FID {:.3}->{:.3}",
                    r.r3_litho_unitary.epe_improvement_pct,
                    r.r3_litho_unitary.manhattan_unitary_fidelity,
                    r.r3_litho_unitary.curvilinear_unitary_fidelity
                ),
                r.r3_litho_unitary.fidelity_recovered,
            ));
            rows.push((
                format!(
                    "R4 NISQ QEM+GBS: ZNE={:.1}X PURITY={:.3} PEAKS={}",
                    r.r4_qem_vibronic.zne_error_reduction_factor,
                    r.r4_qem_vibronic.tomography_mle_purity,
                    r.r4_qem_vibronic.vibronic_peaks_count
                ),
                r.r4_qem_vibronic.qem_passed,
            ));
            if let Some(ref r6) = r.r6_uvm {
                rows.push((
                    format!(
                        "R6 UVM 1.2: PHASES={} TX={} SB_PASS={} X_VERIF={}",
                        r6.phases_executed, r6.transactions_checked, r6.scoreboard_passes, r6.x_propagation_verified
                    ),
                    r6.uvm_passed,
                ));
            }
            if let Some(ref r7) = r.r7_3dic {
                rows.push((
                    format!(
                        "R7 3DIC+NEGF: T_J={:.1}C BOND={:.1}MOHM SSTA={:.1}% ION_IOFF={:.0E}",
                        r7.microfluidic_peak_junction_temp_c, r7.hybrid_bond_resistance_mohm,
                        r7.ssta_timing_yield_pct, r7.negf_ion_ioff_ratio
                    ),
                    r7.track_passed,
                ));
            }
            if let Some(ref r8) = r.r8_ffi_dpi {
                rows.push((
                    format!(
                        "R8 FFI DPI-C: SCOPE={} BART={:.4} X_DET={} FW_CLEAN={}",
                        r8.dpi_scope_name, r8.calibrated_bar_transmission,
                        r8.x_injection_detected, r8.panic_firewall_clean
                    ),
                    r8.ffi_dpi_passed,
                ));
            }
            if let Some(ref r9) = r.r9_ultra_sim {
                rows.push((
                    format!(
                        "R9 ULTRA SIM: FIFO={} LINE={:.1}% SOA={:.0}MOPS PDES={:.2}X",
                        r9.fifo_rdata_hex, r9.ucis_line_pct, r9.soa_parallel_and_mops, r9.pdes_speedup_x
                    ),
                    r9.procedural_passed,
                ));
            }
        } else {
            rows.push(("RESEARCH R1-R7: RUN 'research all' TO POPULATE BENCHMARKS".into(), false));
        }

        let mut y = 44;
        for (text, ok) in rows {
            if y + 36 > height as i32 {
                break;
            }
            let border = if ok { Rgba::GREEN } else { Rgba::YELLOW };
            let bg = if ok { Rgba::new(15, 61, 46, 255) } else { Rgba::PANEL_BG };
            buf.draw_rect(16, y, width as i32 - 32, 32, border, Some(bg));
            buf.draw_text(26, y + 11, &text, if ok { Rgba::GREEN } else { Rgba::YELLOW });
            y += 40;
        }
        buf
    }

    /// Render whichever view (`Composite`, `HdlOnly`, `PhotonicOnly`, `PhysicalOnly`, `ResearchHud`) is active.
    pub fn render_active_view(&self, width: usize, height: usize) -> PixelBuffer {
        let w = width.max(320);
        let h = height.max(240);
        match self.active_view {
            ActiveWorkspaceView::Composite => self.render_composite_dashboard(w, h),
            ActiveWorkspaceView::HdlOnly => {
                let mut buf = PixelBuffer::new(w, h, Rgba::DARK_BG);
                self.hdl_panel.render_panel(&mut buf);
                buf
            }
            ActiveWorkspaceView::PhotonicOnly => {
                let mut buf = PixelBuffer::new(w, h, Rgba::DARK_BG);
                self.photonic_panel.render_panel(&mut buf);
                buf
            }
            ActiveWorkspaceView::PhysicalOnly => {
                let mut buf = PixelBuffer::new(w, h, Rgba::DARK_BG);
                self.physical_panel.render_panel(&mut buf);
                buf
            }
            ActiveWorkspaceView::ResearchHud => self.render_research_hud(w, h),
        }
    }

    /// Update live hover readout string based on cursor coordinates in active view.
    pub fn handle_canvas_hover(
        &mut self,
        x: usize,
        y: usize,
        width: usize,
        height: usize,
    ) -> String {
        let top_bar_h = 28usize;
        let bot_bar_h = 20usize;
        let body_h = height.saturating_sub(top_bar_h + bot_bar_h + 2);
        let left_w = width / 2;
        let half_h = body_h / 2;

        let info = match self.active_view {
            ActiveWorkspaceView::Composite => {
                if y < top_bar_h {
                    format!("HEADER | CH={} | WHEEL=TUNE DAC | SPACE=STEP", self.selected_channel)
                } else if x < left_w && y < top_bar_h + half_h {
                    let hy = y - top_bar_h;
                    let scope_start = if half_h >= 200 { (half_h / 2).max(96) } else { half_h };
                    if hy >= scope_start && !self.hdl_panel.trace_history.is_empty() {
                        let frac = ((x as f64 - 16.0) / (left_w as f64 - 32.0).max(1.0)).clamp(0.0, 1.0);
                        let idx = ((frac * (self.hdl_panel.trace_history.len() - 1) as f64).round() as usize)
                            .min(self.hdl_panel.trace_history.len() - 1);
                        let s = &self.hdl_panel.trace_history[idx];
                        format!("WAVE @{}NS | BAR={:.4} CROSS={:.4} (CLICK TO SCRUB)", s.time_fs / 1_000_000, s.bar_transmission, s.cross_transmission)
                    } else {
                        format!("HDL PANEL ({}, {}) | CLICK REG TO SELECT CH", x, hy)
                    }
                } else if x < left_w {
                    let py = y - (top_bar_h + half_h);
                    let cols = 4usize;
                    let cell_w = ((left_w as i32 - 40) / cols as i32).max(30) as usize;
                    if x >= 20 && py >= 40 {
                        let col = (x - 20) / (cell_w + 6);
                        let row = (py - 40) / (36 + 12);
                        let idx = row * cols + col;
                        if col < cols && idx < self.physical_panel.cell_count {
                            let t = self
                                .physical_panel
                                .multiphysics
                                .as_ref()
                                .and_then(|mp| mp.per_cell_temp_c.get(idx).copied())
                                .unwrap_or(25.0);
                            format!("PHYSICAL MZI_{idx} | TEMP={t:.1}C | CLICK TO FOCUS HEATER")
                        } else {
                            format!("PHYSICAL LAYOUT ({x}, {py})")
                        }
                    } else {
                        format!("PHYSICAL LAYOUT ({x}, {py})")
                    }
                } else {
                    let px = x - left_w;
                    let right_w = (width - left_w).max(1);
                    let wl_nm = 1520.0 + (px as f64 / right_w as f64) * 60.0;
                    format!("PHOTONIC TAB:{:?} | WL~{wl_nm:.1}NM | CLICK TO CYCLE TAB", self.photonic_panel.inner.active_tab)
                }
            }
            other => format!("VIEW:{:?} CURSOR=({x},{y}) CH={}", other, self.selected_channel),
        };
        self.hovered_info = info.clone();
        info
    }

    /// Handle interactive mouse clicks inside ALL active domains (HDL register/waveform,
    /// Physical MZI cell, and Photonic plot view) to trigger cross-domain events.
    pub fn handle_canvas_click(
        &mut self,
        x: usize,
        y: usize,
        width: usize,
        height: usize,
    ) -> Option<String> {
        let top_bar_h = 28usize;
        let bot_bar_h = 20usize;
        let body_h = height.saturating_sub(top_bar_h + bot_bar_h + 2);
        let left_w = width / 2;
        let half_h = body_h / 2;

        // 1. Check HDL Panel click (registers or waveform scrub)
        let hdl_hit = match self.active_view {
            ActiveWorkspaceView::Composite if x < left_w && y >= top_bar_h && y < top_bar_h + half_h => {
                Some((x, y - top_bar_h, left_w, half_h))
            }
            ActiveWorkspaceView::HdlOnly => Some((x, y, width, height)),
            _ => None,
        };
        if let Some((hx, hy, hw, hh)) = hdl_hit {
            let scope_start = if hh >= 200 { (hh / 2).max(96) } else { hh };
            if hy >= scope_start && !self.hdl_panel.trace_history.is_empty() {
                let frac = ((hx as f64 - 16.0) / (hw as f64 - 32.0).max(1.0)).clamp(0.0, 1.0);
                let idx = ((frac * (self.hdl_panel.trace_history.len() - 1) as f64).round() as usize)
                    .min(self.hdl_panel.trace_history.len() - 1);
                let t_fs = self.hdl_panel.trace_history[idx].time_fs;
                let bar = self.hdl_panel.trace_history[idx].bar_transmission;
                self.hdl_panel.scrubbed_time_fs = Some(t_fs);
                self.dispatch_event(CrossDomainEvent::WaveformTimeChanged { time_fs: t_fs });
                return Some(format!(
                    "[cross-domain] Scrubbed waveform to {} ns (Bar T={:.4})",
                    t_fs / 1_000_000,
                    bar
                ));
            }
            if hy >= 34 {
                let row = (hy - 34) / 22;
                let keys = self.hdl_panel.sorted_register_keys();
                if let Some(reg_name) = keys.get(row).cloned() {
                    self.hdl_panel.selected_register = Some(reg_name.clone());
                    let ch = reg_name
                        .rsplit('_')
                        .next()
                        .and_then(|s| s.parse::<usize>().ok())
                        .unwrap_or(row % self.bridge.num_heaters.max(1));
                    self.selected_channel = ch;
                    let mzi_name = format!("mzi_{ch}");
                    self.dispatch_event(CrossDomainEvent::GdsiiCellSelected {
                        cell_name: mzi_name.clone(),
                    });
                    return Some(format!(
                        "[cross-domain] Selected HDL register '{reg_name}' (ch {ch}) -> highlighted '{mzi_name}'"
                    ));
                }
            }
            return None;
        }

        // 2. Check Photonic Panel click (cycle active view tab)
        let pho_hit = match self.active_view {
            ActiveWorkspaceView::Composite if x >= left_w && y >= top_bar_h => true,
            ActiveWorkspaceView::PhotonicOnly => true,
            _ => false,
        };
        if pho_hit {
            let next_cmd = match format!("{:?}", self.photonic_panel.inner.active_tab).as_str() {
                "CircuitSpectrum" => "tab mode",
                "ModeProfile" => "tab hom",
                _ => "tab spectrum",
            };
            self.photonic_panel.on_command(next_cmd);
            return Some(format!(
                "[photonic] Switched tab to {:?}",
                self.photonic_panel.inner.active_tab
            ));
        }

        // 3. Check Physical Layout grid cell click
        let (phys_x, phys_y, phys_w) = match self.active_view {
            ActiveWorkspaceView::Composite => {
                let py_start = top_bar_h + half_h;
                if x < left_w && y >= py_start {
                    (x, y - py_start, left_w)
                } else {
                    return None;
                }
            }
            ActiveWorkspaceView::PhysicalOnly => (x, y, width),
            _ => return None,
        };

        // Match grid drawn in `PhysicalLayoutPanel::render_panel`
        let cols = 4usize;
        let cell_w = ((phys_w as i32 - 40) / cols as i32).max(30) as usize;
        let cell_h = 36usize;
        if phys_x >= 20 && phys_y >= 40 {
            let col = (phys_x - 20) / (cell_w + 6);
            let row = (phys_y - 40) / (cell_h + 12);
            if col < cols {
                let cell_idx = row * cols + col;
                if cell_idx < self.physical_panel.cell_count {
                    self.selected_channel = cell_idx % self.bridge.num_heaters.max(1);
                    let reg_net = format!("{}.heater_dac_{}", self.project.hdl.top_module, self.selected_channel);
                    if self.hdl_panel.registers.contains_key(&reg_net) {
                        self.hdl_panel.selected_register = Some(reg_net);
                    }
                    let cell_name = format!("mzi_{cell_idx}");
                    self.dispatch_event(CrossDomainEvent::GdsiiCellSelected {
                        cell_name: cell_name.clone(),
                    });
                    return Some(format!(
                        "[cross-domain] Selected physical cell '{cell_name}' -> highlighted in Photonic & HDL panels"
                    ));
                }
            }
        }
        None
    }
}

fn blit_subbuffer(dst: &mut PixelBuffer, src: &PixelBuffer, ox: usize, oy: usize) {
    for y in 0..src.height {
        let dy = oy + y;
        if dy >= dst.height {
            break;
        }
        for x in 0..src.width {
            let dx = ox + x;
            if dx >= dst.width {
                break;
            }
            dst.pixels[dy * dst.width + dx] = src.pixels[y * src.width + x];
        }
    }
}
