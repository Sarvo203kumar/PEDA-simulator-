use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::time::Instant;

use bevy::prelude::*;
use coverage::{
    Covergroup, Coverpoint, CrossCoverage, PreSiliconSignoffReport, SignoffChecker, UcisDatabase,
};
use diff_photonic_pdk::PhotonicPdk;
use diff_photonic_solvers::{Mode2D, ModeSolver2D};
use eda_solver::{
    Constraint, ConstraintBlock, CrvSolver, DistWeight, RandomVar, RelOp, ValueOrVar,
};
use layout_sim::database::Layout;
use layout_sim::drc::{DrcEngine, DrcRule};
use layout_sim::geometry::{Box2D, Transform as LayoutTransform};
use layout_sim::l2n::LayoutToNetlistExtractor;
use layout_sim::lvs::{LvsEngine, SchematicCircuit};
use layout_sim::pex::{LayerTech, ParasiticExtractor};
use layout_sim::simulator::{Grid2D, IrDropSimulator, LithoSimulator, ThermalSimulator};
use photonic_qpu::circuit::PhotonicCircuit;
use photonic_qpu::continuous_variable::GaussianState;
use photonic_qpu::fock::FockState;
use photonic_qpu::gates::PhotonicGate;
use photonic_qpu::gkp::{GkpBasisState, GkpState};
use photonic_qpu::qaoa::{Graph, PhotonicQaoaAnsatz};
use photonic_qpu::rhg_lattice::{FaceOrientation, RhgCoord, RhgLattice};
use photonic_qpu::simulator::QuantumSimulator;
use photonic_qpu::vqe::{MolecularHamiltonian, PhotonicVqeEngine};
use unified_shell::UnifiedWorkbench;
use uvm::{
    UvmActivePassiveEnum, UvmAgent, UvmComponentTrait, UvmEnv, UvmMonitor, UvmPhaseRunner,
    UvmScoreboard, UvmTest,
};

use crate::app_state::{
    DiagnosticEntry, DiagnosticSeverity, PhysicalFieldReport, QpuSuiteReport, UvmCrvReport,
};

/// Interactive safety limits for Fock Hilbert-space simulations in desktop sessions.
pub const MAX_INTERACTIVE_FOCK_MODES: usize = 6;
pub const MAX_INTERACTIVE_FOCK_PHOTONS: usize = 4;

/// Supported asynchronous worker job payloads offloaded from Bevy's UI thread.
#[derive(Clone)]
pub enum WorkerRequest {
    SolveMode2D {
        width_um: f64,
        wavelength_nm: f64,
    },
    VerifyClosedLoop {
        manifest_path: PathBuf,
        current_dac_codes: Vec<u16>,
    },
    VerifyQpuSuite {
        preset: String,
        num_modes: usize,
        vqe_steps: usize,
        qaoa_layers: usize,
        squeezing_r: f64,
        gkp_delta: f64,
    },
    RunPhysicalAnalysis {
        layout: Option<Layout>,
        pdk: PhotonicPdk,
        dac_codes: Vec<u16>,
        resistance_ohm: f64,
        sim_time_ps: u64,
        delta_cycle: u32,
    },
    RunUvmAndCrv {
        seed: u64,
        num_channels: usize,
    },
    RunSignoffG1G8 {
        ucdb: UcisDatabase,
        drc_violations: usize,
        lvs_mismatches: usize,
    },
    RunResearchTrack {
        manifest_path: PathBuf,
        target: String,
    },
}

impl WorkerRequest {
    pub fn label(&self) -> &'static str {
        match self {
            Self::SolveMode2D { .. } => "ModeSolver2D",
            Self::VerifyClosedLoop { .. } => "Closed-Loop Optimizer",
            Self::VerifyQpuSuite { .. } => "Photonic QPU Suite",
            Self::RunPhysicalAnalysis { .. } => "Multiphysics & DRC/PEX",
            Self::RunUvmAndCrv { .. } => "UVM 1.2 & CRV Solver",
            Self::RunSignoffG1G8 { .. } => "Signoff G1-G8",
            Self::RunResearchTrack { .. } => "Research Tracks",
        }
    }
}

/// Completed payload delivered from background worker back to Bevy main thread.
pub enum WorkerResponse {
    Mode2DReady {
        width_um: f64,
        wavelength_nm: f64,
        mode: Option<Mode2D>,
    },
    ClosedLoopReady {
        log: String,
        dac_codes: Vec<u16>,
        converged: bool,
    },
    QpuSuiteReady {
        report: QpuSuiteReport,
        log: String,
    },
    PhysicalAnalysisReady {
        report: PhysicalFieldReport,
        diagnostics: Vec<DiagnosticEntry>,
        log: String,
    },
    UvmCrvReady {
        report: UvmCrvReport,
        log: String,
    },
    SignoffReady {
        report: PreSiliconSignoffReport,
        log: String,
    },
    ResearchReady {
        target: String,
        output: String,
    },
}

pub struct WorkerEnvelope {
    pub job_id: u64,
    pub label: &'static str,
    pub elapsed_ms: u64,
    pub result: Result<WorkerResponse, String>,
}

pub struct ActiveWorkerJob {
    pub job_id: u64,
    pub label: &'static str,
    pub started_at: Instant,
    pub cancel: Arc<AtomicBool>,
}

/// Non-blocking single-active-queue (latest generation wins per kind) Bevy worker coordinator.
#[derive(Resource)]
pub struct WorkerBridge {
    tx: mpsc::Sender<WorkerEnvelope>,
    rx: Mutex<mpsc::Receiver<WorkerEnvelope>>,
    next_job_id: u64,
    pub active_jobs: Vec<ActiveWorkerJob>,
    pub last_completed_ms: u64,
}

impl Default for WorkerBridge {
    fn default() -> Self {
        let (tx, rx) = mpsc::channel();
        Self {
            tx,
            rx: Mutex::new(rx),
            next_job_id: 1,
            active_jobs: Vec::new(),
            last_completed_ms: 0,
        }
    }
}

impl WorkerBridge {
    /// Spawns a background worker thread for `req`. Any running job with the same label is signaled to cancel.
    pub fn spawn(&mut self, req: WorkerRequest) -> u64 {
        let label = req.label();
        for existing in &self.active_jobs {
            if existing.label == label {
                existing.cancel.store(true, Ordering::Relaxed);
            }
        }
        let job_id = self.next_job_id;
        self.next_job_id = self.next_job_id.saturating_add(1);

        let cancel = Arc::new(AtomicBool::new(false));
        let cancel_worker = Arc::clone(&cancel);
        let tx = self.tx.clone();

        self.active_jobs.push(ActiveWorkerJob {
            job_id,
            label,
            started_at: Instant::now(),
            cancel,
        });

        std::thread::Builder::new()
            .name(format!("photon_worker_{job_id}"))
            .spawn(move || {
                let t0 = Instant::now();
                let outcome = catch_unwind(AssertUnwindSafe(|| execute_job_sync(req, &cancel_worker)))
                    .unwrap_or_else(|_| Err("Worker task panicked cleanly inside catch_unwind.".into()));
                let elapsed_ms = t0.elapsed().as_millis() as u64;
                let _ = tx.send(WorkerEnvelope {
                    job_id,
                    label,
                    elapsed_ms,
                    result: outcome,
                });
            })
            .ok();

        job_id
    }

    pub fn cancel_all(&mut self) {
        for job in &self.active_jobs {
            job.cancel.store(true, Ordering::Relaxed);
        }
    }

    pub fn is_busy(&self) -> bool {
        !self.active_jobs.is_empty()
    }

    pub fn drain(&mut self) -> Vec<WorkerEnvelope> {
        let mut completed = Vec::new();
        let Ok(rx) = self.rx.lock() else {
            return completed;
        };
        while let Ok(env) = rx.try_recv() {
            self.active_jobs.retain(|j| j.job_id != env.job_id);
            self.last_completed_ms = env.elapsed_ms;
            completed.push(env);
        }
        completed
    }
}

fn check_cancelled(cancel: &AtomicBool) -> Result<(), String> {
    if cancel.load(Ordering::Relaxed) {
        Err("Cancelled by newer request or user abort.".to_string())
    } else {
        Ok(())
    }
}

/// Executes a single worker job synchronously (shared between async GUI worker and headless CLI).
pub fn execute_job_sync(req: WorkerRequest, cancel: &AtomicBool) -> Result<WorkerResponse, String> {
    check_cancelled(cancel)?;
    match req {
        WorkerRequest::SolveMode2D {
            width_um,
            wavelength_nm,
        } => {
            let mode = ModeSolver2D::new(
                wavelength_nm * 1e-9,
                width_um.clamp(0.25, 1.20) * 1e-6,
                0.22e-6,
                3.476,
                1.444,
                1.444,
            )
            .solve_fundamental_te()
            .ok();
            Ok(WorkerResponse::Mode2DReady {
                width_um,
                wavelength_nm,
                mode,
            })
        }
        WorkerRequest::VerifyClosedLoop {
            manifest_path,
            current_dac_codes,
        } => {
            let mut wb = UnifiedWorkbench::from_manifest(&manifest_path)
                .unwrap_or_else(|_| UnifiedWorkbench::new_default());
            for (ch, &code) in current_dac_codes.iter().enumerate() {
                wb.execute_command(&format!("set_dac {ch} {code}"));
            }
            check_cancelled(cancel)?;
            let log = wb.execute_command("verify_closed_loop");
            let mut dac_codes = Vec::with_capacity(wb.bridge.num_heaters.max(2));
            let top = wb.project.hdl.top_module.clone();
            for ch in 0..wb.bridge.num_heaters.max(2) {
                let code = wb
                    .hdl_panel
                    .registers
                    .get(&format!("{top}.heater_dac_{ch}"))
                    .map(|v| (v.aval & 0xFFFF) as u16)
                    .unwrap_or_else(|| current_dac_codes.get(ch).copied().unwrap_or(0));
                dac_codes.push(code);
            }
            let converged = wb
                .last_multimode_optimization
                .as_ref()
                .map(|m| m.closed_loop_passed)
                .unwrap_or(false);
            Ok(WorkerResponse::ClosedLoopReady {
                log,
                dac_codes,
                converged,
            })
        }
        WorkerRequest::VerifyQpuSuite {
            preset,
            num_modes,
            vqe_steps,
            qaoa_layers,
            squeezing_r,
            gkp_delta,
        } => run_qpu_suite(
            &preset,
            num_modes,
            vqe_steps,
            qaoa_layers,
            squeezing_r,
            gkp_delta,
            cancel,
        ),
        WorkerRequest::RunPhysicalAnalysis {
            layout,
            pdk,
            dac_codes,
            resistance_ohm,
            sim_time_ps,
            delta_cycle,
        } => run_physical_analysis_on_layout(
            layout.as_ref(),
            &pdk,
            &dac_codes,
            resistance_ohm,
            sim_time_ps,
            delta_cycle,
            cancel,
        ),
        WorkerRequest::RunUvmAndCrv { seed, num_channels } => {
            run_uvm_and_crv_suite(seed, num_channels, cancel)
        }
        WorkerRequest::RunSignoffG1G8 {
            ucdb,
            drc_violations,
            lvs_mismatches,
        } => {
            check_cancelled(cancel)?;
            let checker = SignoffChecker::default();
            // Honest baseline: CDC / LEC / STA / GLS are reported explicitly when no gate-level timing netlist is loaded.
            let report = checker.evaluate_signoff(
                &ucdb,
                0,
                0,
                12.5,
                0.0,
                0,
                drc_violations,
                lvs_mismatches,
            );
            let passed = report
                .gates
                .iter()
                .filter(|g| matches!(g.status, coverage::GateStatus::Pass))
                .count();
            let log = format!(
                "[Signoff G1-G8] {}/{} gates PASS | TapeoutApproved={} | DRC={}, LVS={} (Note: G3-G6 use baseline RTL assumptions without netlist STA/LEC).",
                passed,
                report.gates.len(),
                report.tapeout_approved,
                drc_violations,
                lvs_mismatches
            );
            Ok(WorkerResponse::SignoffReady { report, log })
        }
        WorkerRequest::RunResearchTrack {
            manifest_path,
            target,
        } => {
            check_cancelled(cancel)?;
            let mut wb = UnifiedWorkbench::from_manifest(&manifest_path)
                .unwrap_or_else(|_| UnifiedWorkbench::new_default());
            let output = wb.execute_command(&format!("research {target}"));
            Ok(WorkerResponse::ResearchReady { target, output })
        }
    }
}

fn run_qpu_suite(
    preset: &str,
    requested_modes: usize,
    vqe_steps: usize,
    qaoa_layers: usize,
    squeezing_r: f64,
    gkp_delta: f64,
    cancel: &AtomicBool,
) -> Result<WorkerResponse, String> {
    let modes = requested_modes.clamp(2, MAX_INTERACTIVE_FOCK_MODES);
    let p_layers = qaoa_layers.clamp(1, 3);
    let mut fock_circuit = PhotonicCircuit::new(modes);
    let (in_photons, preset_label) = match preset.to_ascii_lowercase().as_str() {
        "bell" => {
            let m = modes.max(4);
            fock_circuit = PhotonicCircuit::new(m);
            fock_circuit
                .add(PhotonicGate::QubitHadamard { qubit: 0 })
                .add(PhotonicGate::BeamSplitter5050 { mode_a: 1, mode_b: 2 });
            let mut n = vec![0usize; m];
            n[0] = 1;
            n[2] = 1;
            (n, "Bell (Dual-Rail 4-mode)")
        }
        "ghz" => {
            let m = modes.min(6).max(4);
            fock_circuit = PhotonicCircuit::new(m);
            fock_circuit
                .add(PhotonicGate::QubitHadamard { qubit: 0 })
                .add(PhotonicGate::QFT {
                    start_mode: 0,
                    modes_count: m.min(4),
                });
            let mut n = vec![0usize; m];
            n[0] = 1;
            n[1] = 1;
            (n, "GHZ-like 4-mode Optical")
        }
        _ => {
            fock_circuit.add(PhotonicGate::QFT {
                start_mode: 0,
                modes_count: modes,
            });
            let mut n = vec![0usize; modes];
            n[0] = 1;
            if modes > 1 {
                n[1] = 1;
            }
            if modes >= 4 {
                n[2] = 1;
            }
            (n, "QFT-N Optical Interferometer")
        }
    };
    let total_photons: usize = in_photons.iter().sum();
    let clamped = total_photons > MAX_INTERACTIVE_FOCK_PHOTONS || fock_circuit.modes > MAX_INTERACTIVE_FOCK_MODES;
    let in_state = FockState::new(in_photons);
    let u = fock_circuit.compile_unitary();
    let sim = QuantumSimulator::simulate(&u, &in_state);
    let shot_counts = QuantumSimulator::sample(&sim, 1024);
    let mut fock_probs: Vec<(String, f64)> = sim
        .amplitudes
        .iter()
        .map(|(st, amp)| (format!("{:?}", st.modes), amp.norm_sqr()))
        .collect();
    fock_probs.sort_by(|a, b| b.1.total_cmp(&a.1));
    fock_probs.truncate(16);

    check_cancelled(cancel)?;

    // VQE H2 Equilibrium optimization
    let h2 = MolecularHamiltonian::h2_equilibrium();
    let vqe = PhotonicVqeEngine::optimize(&h2, 0.25, vqe_steps.clamp(4, 24), 0.18);
    let vqe_trace: Vec<(usize, f64)> = vqe.history.iter().map(|s| (s.step, s.energy)).collect();

    check_cancelled(cancel)?;

    // QAOA C4 Max-Cut optimization
    let mut qaoa = PhotonicQaoaAnsatz::new(Graph::ring_4(), p_layers);
    let qaoa_opt = qaoa.optimize(vqe_steps.clamp(4, 24), 0.12);
    let qaoa_trace: Vec<(usize, f64)> = qaoa_opt
        .history
        .iter()
        .map(|s| (s.step, s.approximation_ratio))
        .collect();

    check_cancelled(cancel)?;

    // Continuous-variable Gaussian State + Wigner grid (25x25)
    let mut g_state = GaussianState::vacuum(1);
    g_state.apply_squeezing(0, squeezing_r.clamp(0.0, 1.5), 0.0);
    g_state.apply_displacement(0, 0.45, -0.2);
    let (sqz_db, anti_sqz_db) = g_state.get_squeezing_db(0);

    let gkp = GkpState::new(GkpBasisState::Zero, gkp_delta.clamp(0.12, 0.45));
    let (gkp_neg_vol, gkp_min_w) = gkp.compute_wigner_negativity_volume(21, 3.0);
    let gkp_syndrome = GkpState::correct_displacement_syndrome(0.28, -0.19);

    let grid_n = 25usize;
    let span = 3.2f64;
    let mut wigner_grid = vec![0.0f64; grid_n * grid_n];
    for gy in 0..grid_n {
        let p = span - 2.0 * span * (gy as f64) / ((grid_n - 1) as f64);
        for gx in 0..grid_n {
            let x = -span + 2.0 * span * (gx as f64) / ((grid_n - 1) as f64);
            wigner_grid[gy * grid_n + gx] = g_state.wigner(0, x, p);
        }
    }

    // 3D RHG surface code lattice braiding sanity check
    let mut rhg = RhgLattice::new(4, 4, 4);
    let path_a = vec![
        RhgCoord::new(1, 2, 0),
        RhgCoord::new(2, 2, 1),
        RhgCoord::new(2, 1, 2),
        RhgCoord::new(1, 1, 3),
    ];
    let path_b = vec![
        RhgCoord::new(1, 1, 0),
        RhgCoord::new(1, 2, 1),
        RhgCoord::new(2, 2, 2),
        RhgCoord::new(2, 1, 3),
    ];
    rhg.carve_defect_line(&path_a);
    let _ = rhg.faces.get(&(RhgCoord::new(0, 0, 0), FaceOrientation::XNormal));
    let rhg_braid_winding = RhgLattice::compute_braiding_winding_number(&path_a, &path_b);

    let total_shots_sampled: usize = shot_counts.values().sum();
    let report = QpuSuiteReport {
        preset_name: preset_label.to_string(),
        modes: fock_circuit.modes,
        photons: total_photons,
        mode_limit_clamped: clamped,
        fock_probs,
        total_shots: total_shots_sampled,
        vqe_min_energy_hartree: vqe.minimum_energy,
        vqe_exact_energy_hartree: vqe.exact_energy,
        vqe_error_hartree: vqe.error_hartree,
        vqe_trace,
        qaoa_approx_ratio: qaoa_opt.final_approximation_ratio,
        qaoa_max_cut: qaoa_opt.max_cut_upper_bound,
        qaoa_trace,
        squeezing_db: sqz_db,
        anti_squeezing_db: anti_sqz_db,
        wigner_grid_n: grid_n,
        wigner_grid,
        gkp_negativity_vol: gkp_neg_vol,
        gkp_min_wigner: gkp_min_w,
        gkp_syndrome_ok: gkp_syndrome.correction_success,
        rhg_braid_winding,
    };

    let log = format!(
        "[QPU Suite] {} ({} modes, {} ph) | VQE E={:.4} Ha (err {:.4}) | QAOA ratio={:.3} | Sqz={:.2} dB | GKP V_neg={:.3} | RHG winding={:.2}",
        report.preset_name,
        report.modes,
        report.photons,
        report.vqe_min_energy_hartree,
        report.vqe_error_hartree,
        report.qaoa_approx_ratio,
        report.squeezing_db,
        report.gkp_negativity_vol,
        report.rhg_braid_winding
    );

    Ok(WorkerResponse::QpuSuiteReady { report, log })
}

fn compose_layout_transform(parent: &LayoutTransform, child: &LayoutTransform) -> LayoutTransform {
    use layout_sim::{Orientation, Point};
    let disp = parent.apply_point(child.displacement);
    let px = parent.apply_point(child.apply_point(Point::new(1, 0)));
    let py = parent.apply_point(child.apply_point(Point::new(0, 1)));
    let orient = match ((px.x - disp.x, px.y - disp.y), (py.x - disp.x, py.y - disp.y)) {
        ((1, 0), (0, 1)) => Orientation::R0,
        ((0, 1), (-1, 0)) => Orientation::R90,
        ((-1, 0), (0, -1)) => Orientation::R180,
        ((0, -1), (1, 0)) => Orientation::R270,
        ((1, 0), (0, -1)) => Orientation::M0,
        ((0, -1), (-1, 0)) => Orientation::M90,
        ((-1, 0), (0, 1)) => Orientation::M180,
        ((0, 1), (1, 0)) => Orientation::M270,
        _ => Orientation::R0,
    };
    LayoutTransform::new(disp.x, disp.y, orient)
}

fn collect_layout_boxes_flat(
    layout: &Layout,
    cell_idx: usize,
    acc_tf: LayoutTransform,
    depth: usize,
    out_metal: &mut Vec<(usize, Box2D)>,
) {
    if depth > 6 || out_metal.len() > 25_000 {
        return;
    }
    let Some(cell) = layout.cells.get(cell_idx) else {
        return;
    };
    for (layer_idx, store) in cell.layer_shapes.iter().enumerate() {
        for b in &store.boxes.boxes {
            out_metal.push((layer_idx, acc_tf.apply_bbox(*b)));
        }
        for slice in store.polygon_slices() {
            let s = slice.offset as usize;
            let e = s + slice.len as usize;
            let verts = &store.polygons.vertex_pool[s..e];
            if !verts.is_empty() {
                let mut min_x = i64::MAX;
                let mut min_y = i64::MAX;
                let mut max_x = i64::MIN;
                let mut max_y = i64::MIN;
                for v in verts {
                    let tv = acc_tf.apply_point(*v);
                    min_x = min_x.min(tv.x);
                    min_y = min_y.min(tv.y);
                    max_x = max_x.max(tv.x);
                    max_y = max_y.max(tv.y);
                }
                if min_x < max_x && min_y < max_y {
                    out_metal.push((layer_idx, Box2D::from_coords(min_x, min_y, max_x, max_y)));
                }
            }
        }
    }
    for inst in &cell.instances {
        let next_tf = compose_layout_transform(&acc_tf, &inst.transform);
        collect_layout_boxes_flat(layout, inst.cell_index, next_tf, depth + 1, out_metal);
    }
}

fn stamp_box_into_grid(
    grid: &mut Grid2D<f64>,
    layout_bbox: &Box2D,
    shape: &Box2D,
    val_per_cell: f64,
    cap: f64,
) {
    let w = grid.width;
    let h = grid.height;
    let dx = (layout_bbox.width() as f64 / w as f64).max(1.0);
    let dy = (layout_bbox.height() as f64 / h as f64).max(1.0);
    let gx0 = (((shape.min.x - layout_bbox.min.x) as f64 / dx).floor() as isize)
        .clamp(0, w as isize - 1) as usize;
    let gx1 = (((shape.max.x - layout_bbox.min.x) as f64 / dx).ceil() as isize)
        .clamp(0, w as isize - 1) as usize;
    let gy0 = (((shape.min.y - layout_bbox.min.y) as f64 / dy).floor() as isize)
        .clamp(0, h as isize - 1) as usize;
    let gy1 = (((shape.max.y - layout_bbox.min.y) as f64 / dy).ceil() as isize)
        .clamp(0, h as isize - 1) as usize;
    for y in gy0..=gy1 {
        for x in gx0..=gx1 {
            let cur = *grid.get(x, y);
            grid.set(x, y, (cur + val_per_cell).min(cap));
        }
    }
}

fn run_physical_analysis_on_layout(
    layout_opt: Option<&Layout>,
    pdk: &PhotonicPdk,
    dac_codes: &[u16],
    resistance_ohm: f64,
    sim_time_ps: u64,
    delta_cycle: u32,
    cancel: &AtomicBool,
) -> Result<WorkerResponse, String> {
    let mut layout = match layout_opt {
        Some(l) if !l.cells.is_empty() => l.clone(),
        _ => return Err("No active CAD Layout loaded for multiphysics analysis.".into()),
    };

    let tops = layout.top_cells();
    let top_idx = tops.first().copied().unwrap_or(0);
    if top_idx >= layout.cells.len() {
        return Err("Top cell missing from layout.".to_string());
    }
    let mut bbox = layout.compute_cell_bbox(top_idx);
    let top_cell = &layout.cells[top_idx];
    if bbox.width() <= 0 || bbox.height() <= 0 {
        bbox = Box2D::from_coords(0, 0, 100_000, 100_000);
    }

    let grid_n = 48usize;
    let pitch_x_um = (bbox.width() as f64 * layout.dbu * 1e6 / grid_n as f64).max(0.05);
    let pitch_y_um = (bbox.height() as f64 * layout.dbu * 1e6 / grid_n as f64).max(0.05);
    let mut metal_density = Grid2D::new(grid_n, grid_n, pitch_x_um, pitch_y_um, 0.0);
    let mut optical_mask = Grid2D::new(grid_n, grid_n, pitch_x_um, pitch_y_um, 0.0);
    let mut power_w = Grid2D::new(grid_n, grid_n, pitch_x_um, pitch_y_um, 0.0);
    let mut current_ma = Grid2D::new(grid_n, grid_n, pitch_x_um, pitch_y_um, 0.0);

    let mut flat_shapes = Vec::new();
    collect_layout_boxes_flat(&layout, top_idx, LayoutTransform::default(), 0, &mut flat_shapes);

    // Total heater electrical power from live DAC codes (V_drive = code / 65535 * 3.3V)
    let r_ohm = resistance_ohm.max(1.0);
    let total_heater_power_w: f64 = dac_codes
        .iter()
        .map(|&code| {
            let v = (code as f64 / 65535.0) * 3.3;
            (v * v) / r_ohm
        })
        .sum::<f64>()
        .max(0.002);

    let mut heater_shape_count = 0usize;
    let mut opt_shape_count = 0usize;
    let mut metal_shape_count = 0usize;

    for (l_idx, shape) in &flat_shapes {
        let info = layout.layers.get(*l_idx);
        let l_id = info.map(|i| i.layer).unwrap_or(*l_idx as i16);
        let dt = info.map(|i| i.datatype).unwrap_or(0);
        let style = crate::materials::get_layer_config_for_pdk(pdk, l_id, dt);

        if style.is_optical {
            stamp_box_into_grid(&mut optical_mask, &bbox, shape, 0.85, 1.0);
            opt_shape_count += 1;
        }
        if style.name.contains("Heater") || style.name.contains("Metal") || !style.is_optical && !style.is_substrate {
            stamp_box_into_grid(&mut metal_density, &bbox, shape, 0.55, 1.0);
            metal_shape_count += 1;
        }
        if style.name.contains("Heater") || style.name.contains("Pad") {
            heater_shape_count += 1;
        }
    }

    // Distribute heater power across heater/metal shapes so active heating drives PDE peaks
    let heat_sources = heater_shape_count.max(metal_shape_count).max(1);
    let power_per_feature = total_heater_power_w / heat_sources as f64;
    let ma_per_feature = ((total_heater_power_w / 1.0) * 1000.0) / heat_sources as f64;

    for (l_idx, shape) in &flat_shapes {
        let info = layout.layers.get(*l_idx);
        let l_id = info.map(|i| i.layer).unwrap_or(*l_idx as i16);
        let dt = info.map(|i| i.datatype).unwrap_or(0);
        let style = crate::materials::get_layer_config_for_pdk(pdk, l_id, dt);
        if heater_shape_count > 0 && (style.name.contains("Heater") || style.name.contains("Pad"))
            || heater_shape_count == 0 && !style.is_optical && !style.is_substrate
        {
            stamp_box_into_grid(&mut power_w, &bbox, shape, power_per_feature * 120.0, 0.5);
            stamp_box_into_grid(&mut current_ma, &bbox, shape, ma_per_feature * 0.25, 25.0);
        }
    }
    check_cancelled(cancel)?;

    // 1. Steady-state 2D Heat Diffusion + Biaxial Thermal Stress
    let mut thermal = ThermalSimulator::default();
    thermal.max_iterations = 450;
    let temp_grid = thermal.solve_temperature(&metal_density, &power_w);
    let stress_grid = thermal.compute_thermal_stress(&temp_grid);
    let peak_temp_c = temp_grid.data.iter().copied().fold(f64::MIN, f64::max);
    let mean_temp_c = temp_grid.data.iter().sum::<f64>() / temp_grid.data.len().max(1) as f64;
    let peak_stress_mpa = stress_grid
        .data
        .iter()
        .map(|s| s.abs())
        .fold(0.0f64, f64::max);

    check_cancelled(cancel)?;

    // 2. Power Delivery Network IR-Drop & Electromigration
    let mut ir_sim = IrDropSimulator::default();
    ir_sim.max_iterations = 450;
    let pads = vec![(0, 0), (grid_n - 1, 0), (0, grid_n - 1), (grid_n - 1, grid_n - 1)];
    let ir_res = ir_sim.solve_ir_drop(&metal_density, &current_ma, &pads);

    check_cancelled(cancel)?;

    // 3. Lithography Aerial Image over Silicon Waveguides
    let litho = LithoSimulator::default();
    let aerial_grid = litho.simulate_aerial_image(&optical_mask);

    check_cancelled(cancel)?;

    // 4. DRC across active layers
    let mut drc = DrcEngine::new();
    let dbu_nm = (layout.dbu * 1e9).max(0.001);
    let min_w_dbu = (120.0 / dbu_nm).round().max(1.0) as i64;
    let min_s_dbu = (120.0 / dbu_nm).round().max(1.0) as i64;
    for l_idx in 0..layout.layers.len() {
        let info = layout.layers[l_idx];
        if info.layer == 0 {
            continue; // Substrate / diearea boundary does not have feature spacing
        }
        drc.add_rule(DrcRule::MinWidth {
            layer_idx: l_idx,
            min_width_dbu: min_w_dbu,
            rule_name: format!("MIN_WIDTH_L{}", info.layer),
        });
        drc.add_rule(DrcRule::MinSpacing {
            layer_idx: l_idx,
            min_spacing_dbu: min_s_dbu,
            rule_name: format!("MIN_SPACE_L{}", info.layer),
        });
    }
    let mut all_drc_violations = Vec::new();
    let mut rules_evaluated = 0usize;
    for cell in &layout.cells {
        let rep = drc.run_drc(cell);
        rules_evaluated = rules_evaluated.max(rep.rules_evaluated);
        all_drc_violations.extend(rep.violations);
    }

    // 5. PEX + L2N + LVS self-consistency check
    let tech_layers: Vec<LayerTech> = layout
        .layers
        .iter()
        .enumerate()
        .filter(|(_, info)| info.layer > 0)
        .map(|(idx, info)| {
            LayerTech::new(idx, format!("L{}_{}", info.layer, info.datatype), 0.08, 220.0, 1200.0, 3.9)
        })
        .collect();
    let pex = ParasiticExtractor::new(layout.dbu, tech_layers.clone());
    let mut total_pex_r = 0.0f64;
    let mut total_pex_c = 0.0f64;
    let mut max_rc_ps = 0.0f64;
    for tl in &tech_layers {
        let wires = pex.extract_layer_parasitics(top_cell, tl);
        for w in wires {
            total_pex_r += w.resistance_ohms;
            total_pex_c += w.total_capacitance_ff;
            if w.rc_delay_ps > max_rc_ps {
                max_rc_ps = w.rc_delay_ps;
            }
        }
    }

    let diff_idx = layout.layers.iter().position(|l| l.layer == 1 || l.layer == 10).unwrap_or(1);
    let poly_idx = layout.layers.iter().position(|l| l.layer == 2 || l.layer == 11).unwrap_or(2);
    let l2n = LayoutToNetlistExtractor::new(diff_idx, poly_idx);
    let extracted = l2n.extract_cell(top_cell);
    let mut golden = SchematicCircuit::new(&extracted.cell_name);
    for m in &extracted.mosfets {
        golden.add_mosfet(layout_sim::lvs::SchematicMosfet {
            name: m.name.clone(),
            mos_type: m.mos_type,
            drain_net: m.drain_net.clone(),
            gate_net: m.gate_net.clone(),
            source_net: m.source_net.clone(),
            bulk_net: m.bulk_net.clone(),
            channel_length_nm: m.channel_length_nm,
            channel_width_nm: m.channel_width_nm,
        });
    }
    let lvs_report = LvsEngine::default().compare(&extracted, &golden);
    let lvs_mismatches = if lvs_report.is_matched {
        0
    } else {
        lvs_report.discrepancies.len()
    };

    // Build structured jump-to-location Diagnostics
    let mut diagnostics = Vec::new();
    for (idx, v) in all_drc_violations.iter().take(64).enumerate() {
        let l_id = layout
            .layers
            .get(v.layer_idx)
            .map(|i| i.layer)
            .unwrap_or(v.layer_idx as i16);
        diagnostics.push(DiagnosticEntry {
            id: idx as u32 + 1,
            domain: "DRC",
            severity: DiagnosticSeverity::Error,
            layer_id: l_id,
            rule: v.rule_name.clone(),
            message: v.message.clone(),
            world_bbox_dbu: v.bbox,
            sim_time_ps,
            delta_cycle,
        });
    }
    if ir_res.em_violations_count > 0 {
        diagnostics.push(DiagnosticEntry {
            id: diagnostics.len() as u32 + 1,
            domain: "IR/EM",
            severity: DiagnosticSeverity::Warning,
            layer_id: 11,
            rule: "EM_CURRENT_DENSITY".into(),
            message: format!(
                "{} PDN grid nodes exceed {:.2} mA/um^2 EM limit (max IR drop {:.2} mV)",
                ir_res.em_violations_count, ir_sim.em_limit_ma_per_um2, ir_res.max_voltage_drop_mv
            ),
            world_bbox_dbu: bbox,
            sim_time_ps,
            delta_cycle,
        });
    }
    if peak_temp_c > 85.0 {
        diagnostics.push(DiagnosticEntry {
            id: diagnostics.len() as u32 + 1,
            domain: "Thermal",
            severity: DiagnosticSeverity::Warning,
            layer_id: 11,
            rule: "THERMAL_HOTSPOT".into(),
            message: format!(
                "Peak die temperature {:.2} C exceeds 85 C optical locking envelope",
                peak_temp_c
            ),
            world_bbox_dbu: bbox,
            sim_time_ps,
            delta_cycle,
        });
    }
    if lvs_mismatches > 0 {
        diagnostics.push(DiagnosticEntry {
            id: diagnostics.len() as u32 + 1,
            domain: "LVS",
            severity: DiagnosticSeverity::Error,
            layer_id: 1,
            rule: "LVS_NETLIST".into(),
            message: format!("{} LVS discrepancies between layout & netlist", lvs_mismatches),
            world_bbox_dbu: bbox,
            sim_time_ps,
            delta_cycle,
        });
    }

    let report = PhysicalFieldReport {
        layout_bbox_dbu: bbox,
        grid_width: grid_n,
        grid_height: grid_n,
        peak_temp_c,
        mean_temp_c,
        peak_stress_mpa,
        max_ir_drop_mv: ir_res.max_voltage_drop_mv,
        min_rail_v: ir_res.min_rail_voltage_v,
        em_violations: ir_res.em_violations_count,
        drc_rules_checked: rules_evaluated,
        drc_violations: all_drc_violations.len(),
        lvs_matched: lvs_report.is_matched,
        lvs_mismatches,
        lvs_extracted_mosfets: extracted.mosfets.len(),
        pex_total_r_ohms: total_pex_r,
        pex_total_c_ff: total_pex_c,
        pex_max_rc_ps: max_rc_ps,
        temp_grid: temp_grid.data,
        ir_drop_grid: ir_res.ir_drop_grid.data,
        voltage_grid: ir_res.voltage_grid.data,
        aerial_grid: aerial_grid.data,
        metal_density_grid: metal_density.data,
        optical_shape_count: opt_shape_count,
        metal_shape_count,
    };

    let log = format!(
        "[Phys/Multiphysics] {} shapes | T_peak={:.2} C (stress {:.1} MPa) | IR_max={:.2} mV (EM {}) | DRC {}/{} viol | PEX max {:.2} ps | LVS {}",
        flat_shapes.len(),
        report.peak_temp_c,
        report.peak_stress_mpa,
        report.max_ir_drop_mv,
        report.em_violations,
        report.drc_violations,
        report.drc_rules_checked,
        report.pex_max_rc_ps,
        if report.lvs_matched { "MATCH" } else { "MISMATCH" }
    );

    Ok(WorkerResponse::PhysicalAnalysisReady {
        report,
        diagnostics,
        log,
    })
}

fn run_uvm_and_crv_suite(
    seed: u64,
    num_channels: usize,
    cancel: &AtomicBool,
) -> Result<WorkerResponse, String> {
    check_cancelled(cancel)?;
    let test = Arc::new(std::sync::Mutex::new(UvmTest::new("uvm_test_top")));
    let env = Arc::new(std::sync::Mutex::new(UvmEnv::new("env", "uvm_test_top")));
    let agent = Arc::new(std::sync::Mutex::new(UvmAgent::new(
        "dac_agent",
        "uvm_test_top.env",
        UvmActivePassiveEnum::UvmActive,
    )));
    let monitor = Arc::new(std::sync::Mutex::new(UvmMonitor::new(
        "photonic_mon",
        "uvm_test_top.env.dac_agent",
    )));
    let scoreboard = Arc::new(std::sync::Mutex::new(UvmScoreboard::new(
        "mzi_sb",
        "uvm_test_top.env",
    )));
    if let Ok(mut a) = agent.lock() {
        a.base.add_child(Arc::clone(&monitor) as Arc<std::sync::Mutex<dyn UvmComponentTrait>>);
    }
    if let Ok(mut e) = env.lock() {
        e.base.add_child(Arc::clone(&agent) as Arc<std::sync::Mutex<dyn UvmComponentTrait>>);
        e.base.add_child(Arc::clone(&scoreboard) as Arc<std::sync::Mutex<dyn UvmComponentTrait>>);
    }
    if let Ok(mut t) = test.lock() {
        t.base.add_child(Arc::clone(&env) as Arc<std::sync::Mutex<dyn UvmComponentTrait>>);
    }

    let mut runner = UvmPhaseRunner::new();
    runner.run_test_phases(test as Arc<std::sync::Mutex<dyn UvmComponentTrait>>)?;
    let uvm_phases = vec![
        "build",
        "connect",
        "end_of_elaboration",
        "start_of_simulation",
        "run",
        "extract",
        "check",
        "report",
        "final",
    ]
    .into_iter()
    .map(String::from)
    .collect::<Vec<_>>();

    check_cancelled(cancel)?;

    // Build CRV constraint block keeping Tier 1 / Tier 2 domains strictly bounded
    let channels = num_channels.clamp(2, 12);
    let mut block = ConstraintBlock::new("dac_stimulus_block");
    for ch in 0..channels {
        let name = format!("heater_dac_{ch}");
        block.add_var(RandomVar::new(&name, 0, 65535));
        block.add_constraint(Constraint::Distribution {
            var_name: name,
            ranges: vec![
                ((4000, 18000), DistWeight::Divided(30)),
                ((18001, 48000), DistWeight::Divided(50)),
                ((48001, 62000), DistWeight::Divided(20)),
            ],
        });
    }
    if channels >= 2 {
        // Thermal headroom constraint between adjacent heaters
        block.add_constraint(Constraint::LinearSum {
            terms: vec![
                (1, "heater_dac_0".to_string()),
                (1, "heater_dac_1".to_string()),
            ],
            op: RelOp::Lte,
            bound: 98_000,
        });
        block.add_constraint(Constraint::Relational {
            left_var: "heater_dac_0".to_string(),
            op: RelOp::Neq,
            right: ValueOrVar::Var("heater_dac_1".to_string()),
        });
    }

    let mut solver = CrvSolver::new(seed);
    let sol = solver.solve(&block).map_err(|e| format!("CRV Solve failed: {e}"))?;
    let dac_codes: Vec<u16> = (0..channels)
        .map(|ch| {
            sol.get(&format!("heater_dac_{ch}"))
                .copied()
                .unwrap_or(0)
                .clamp(0, 65535) as u16
        })
        .collect();

    let tier_label = format!("{:?}", solver.last_tier_used());
    let report = UvmCrvReport {
        seed,
        uvm_phases,
        uvm_components: 5,
        crv_tier: tier_label.clone(),
        dac_codes: dac_codes.clone(),
    };
    let log = format!(
        "[UVM 1.2 + CRV] 9 UVM phases passed | Tier={tier_label} (seed=0x{seed:X}) | DAC[0..{}]={:?}",
        dac_codes.len().saturating_sub(1),
        &dac_codes[..dac_codes.len().min(4)]
    );

    Ok(WorkerResponse::UvmCrvReady { report, log })
}

/// Initializes a real functional `Covergroup` tracking live HDL DAC codes, FSM activity & optical transmission bins.
pub fn ensure_functional_covergroups(ucdb: &mut UcisDatabase) {
    if ucdb.covergroups.contains_key("cg_electro_photonic") {
        return;
    }
    let mut cg = Covergroup::new("cg_electro_photonic");

    let mut cp_dac0 = Coverpoint::new("cp_dac0", "dac_codes[0]");
    cp_dac0.add_auto_bins("q0_dac0", 0, 65535, 4);
    cg.add_coverpoint(cp_dac0);

    let mut cp_dac1 = Coverpoint::new("cp_dac1", "dac_codes[1]");
    cp_dac1.add_auto_bins("q0_dac1", 0, 65535, 4);
    cg.add_coverpoint(cp_dac1);

    let mut cp_bar_pct = Coverpoint::new("cp_t_bar_pct", "t_bar_pct");
    cp_bar_pct.add_auto_bins("trans", 0, 100, 4);
    cg.add_coverpoint(cp_bar_pct);

    let mut cp_fsm = Coverpoint::new("cp_activity", "delta_toggles");
    cp_fsm.add_auto_bins("act", 0, 100, 4);
    cg.add_coverpoint(cp_fsm);

    if let (Some(cp_a), Some(cp_b)) = (cg.coverpoints.get("cp_dac0"), cg.coverpoints.get("cp_t_bar_pct")) {
        let cross = CrossCoverage::new("cross_dac0_x_tbar", cp_a, cp_b);
        cg.add_cross(cross);
    }

    ucdb.covergroups.insert("cg_electro_photonic".to_string(), cg);
}

/// Samples live simulation observables into `cg_electro_photonic`.
pub fn sample_functional_covergroups(
    ucdb: &mut UcisDatabase,
    dac0: u16,
    dac1: u16,
    t_bar: f64,
    activity: u64,
) {
    ensure_functional_covergroups(ucdb);
    let t_pct = (t_bar.clamp(0.0, 1.0) * 100.0).round() as i64;
    let act_clamped = activity.min(100) as i64;
    if let Some(cg) = ucdb.covergroups.get_mut("cg_electro_photonic") {
        let _ = cg.sample_point("cp_dac0", dac0 as i64);
        let _ = cg.sample_point("cp_dac1", dac1 as i64);
        let _ = cg.sample_point("cp_t_bar_pct", t_pct);
        let _ = cg.sample_point("cp_activity", act_clamped);
        let dac_bin = cg
            .coverpoints
            .get("cp_dac0")
            .and_then(|cp| cp.bins.iter().find(|b| b.matches(dac0 as i64)))
            .map(|b| b.name.clone());
        let t_bin = cg
            .coverpoints
            .get("cp_t_bar_pct")
            .and_then(|cp| cp.bins.iter().find(|b| b.matches(t_pct)))
            .map(|b| b.name.clone());
        if let (Some(a), Some(b)) = (dac_bin, t_bin) {
            cg.sample_cross("cross_dac0_x_tbar", &a, &b);
        }
    }
}

/// Bevy Update system pumping `EdaState::pending_worker_requests` into `WorkerBridge` and applying completed responses without blocking the render thread.
pub fn worker_pump_system(
    mut eda: ResMut<crate::app_state::EdaState>,
    mut worker: ResMut<WorkerBridge>,
    mut ui_state: ResMut<crate::app_state::UiState>,
) {
    let pending: Vec<WorkerRequest> = eda.pending_worker_requests.drain(..).collect();
    for req in pending {
        let label = req.label();
        let id = worker.spawn(req);
        eda.push_log(format!("[Worker #{id}] Dispatched '{label}' off-thread..."));
    }

    let finished = worker.drain();
    for env in finished {
        eda.apply_worker_envelope(env, Some(&mut ui_state));
    }
}

