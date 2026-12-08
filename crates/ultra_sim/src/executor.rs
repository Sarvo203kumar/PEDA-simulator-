//! Ultra IEEE 1800 Procedural Execution Kernel (`UltraSimEngine`)
//!
//! Executes compiled `frontend::CompiledSystem` hierarchical SystemVerilog designs across
//! the 17-region stratified simulation cycle backed by `sim_core::StagedNetlistEngine`,
//! `scheduler::SlottedTimingWheel`, `scheduler::DeltaManager`, `scheduler::ParallelScheduler`,
//! `scheduler::TimingCheckEngine`, `sva::SvaEngine`, and live `coverage::UcisDatabase`.

use coverage::branch_coverage::{BranchPoint, FileBranchCoverage};
use coverage::fsm_coverage::FsmCoverageInstance;
use coverage::line_coverage::FileLineCoverage;
use coverage::ucis::UcisDatabase;
use frontend::procedural::{
    AssignTarget, BinaryOp, CallableArg, CallableDecl, ClassDef, CompiledSystem, EdgeKind,
    ForkJoinKind, ProcExpr, ProcProcess, ProcStmt, ProceduralCompiler, UnaryOp,
};
use rayon::prelude::*;
use scheduler::{
    DeltaManager, ParallelScheduler, SimulatorFatalError, SlottedTimingWheel, StratifiedScheduler,
    TimingCheckEngine,
};
use serde::{Deserialize, Serialize};
use sim_core::logic4::Logic4Val;
use sim_core::netlist_engine::{FlatNetId, StagedNetlistEngine};
use sim_core::wide_logic4::WideLogic4Val;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::hash::BuildHasherDefault;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use sva::SvaEngine;

#[derive(Default)]
struct FastHasher(u64);

impl std::hash::Hasher for FastHasher {
    #[inline]
    fn write(&mut self, bytes: &[u8]) {
        let mut h = self.0;
        let mut chunks = bytes.chunks_exact(8);
        for c in &mut chunks {
            let k = u64::from_ne_bytes(c.try_into().unwrap());
            h = (h.rotate_left(5) ^ k).wrapping_mul(0x517c_c1b7_2722_0a95);
        }
        for &b in chunks.remainder() {
            h = (h.rotate_left(5) ^ (b as u64)).wrapping_mul(0x517c_c1b7_2722_0a95);
        }
        self.0 = h;
    }

    #[inline]
    fn write_u32(&mut self, i: u32) {
        self.0 = (self.0.rotate_left(5) ^ (i as u64)).wrapping_mul(0x517c_c1b7_2722_0a95);
    }

    #[inline]
    fn write_usize(&mut self, i: usize) {
        self.0 = (self.0.rotate_left(5) ^ (i as u64)).wrapping_mul(0x517c_c1b7_2722_0a95);
    }

    #[inline]
    fn finish(&self) -> u64 {
        self.0
    }
}

type FastHashMap<K, V> = HashMap<K, V, BuildHasherDefault<FastHasher>>;
type FastHashSet<K> = HashSet<K, BuildHasherDefault<FastHasher>>;

fn collect_case_fsm_arms(stmts: &[ProcStmt], out: &mut BTreeMap<String, Vec<i64>>) {
    for stmt in stmts {
        match stmt {
            ProcStmt::IfElse {
                then_body,
                else_body,
                ..
            } => {
                collect_case_fsm_arms(then_body, out);
                collect_case_fsm_arms(else_body, out);
            }
            ProcStmt::Case { expr, arms, .. } => {
                if let ProcExpr::Ident(sig_name) = expr {
                    let mut vals = Vec::new();
                    for (arm_expr, _) in arms {
                        if let Some(ProcExpr::Literal { aval, bval: 0, .. }) = arm_expr {
                            vals.push(*aval as i64);
                        }
                    }
                    {
                        let entry = out.entry(sig_name.clone()).or_default();
                        for val in vals {
                            if !entry.contains(&val) {
                                entry.push(val);
                            }
                        }
                    }
                    for (_, arm_body) in arms {
                        collect_case_fsm_arms(arm_body, out);
                    }
                } else {
                    for (_, arm_body) in arms {
                        collect_case_fsm_arms(arm_body, out);
                    }
                }
            }
            ProcStmt::ForLoop { body, .. }
            | ProcStmt::Repeat { body, .. }
            | ProcStmt::WhileWait { body, .. } => {
                collect_case_fsm_arms(body, out);
            }
            _ => {}
        }
    }
}

fn infer_param_fsm_labels(
    sig_name: &str,
    vals: &[i64],
    params: &BTreeMap<String, i64>,
) -> Option<Vec<(String, i64)>> {
    if vals.len() < 2 || vals.len() > 32 {
        return None;
    }
    let mut param_hits = 0usize;
    let mut labels = Vec::with_capacity(vals.len());
    for &v in vals {
        let matched = params
            .iter()
            .filter(|(k, &pv)| {
                pv == v && {
                    let up = k.to_ascii_uppercase();
                    !up.ends_with("_WIDTH")
                        && !up.ends_with("_DEPTH")
                        && !up.ends_with("_SIZE")
                        && !up.ends_with("_BITS")
                        && !up.ends_with("_TIMEOUT")
                        && !up.ends_with("_PERIOD")
                        && !up.ends_with("_BASE")
                        && !up.ends_with("_ADDR")
                        && up != "DATA_WIDTH"
                        && up != "ADDR_WIDTH"
                }
            })
            .min_by_key(|(k, _)| (k.len(), k.as_str()))
            .map(|(k, _)| k.clone());
        let label = match matched {
            Some(name) => {
                param_hits += 1;
                name
            }
            None => format!("S{v}"),
        };
        if labels.iter().any(|(existing, _)| existing == &label) {
            labels.push((format!("{label}_{v}"), v));
        } else {
            labels.push((label, v));
        }
    }
    let lower = sig_name.to_ascii_lowercase();
    let looks_like_state =
        lower.contains("state") || lower.contains("fsm") || lower == "st" || lower.ends_with("_st");
    if param_hits >= 2 || (looks_like_state && vals.len() >= 2) {
        Some(labels)
    } else {
        None
    }
}

#[derive(Debug, Clone)]
struct CallableFrame {
    vars: HashMap<String, (Logic4Val, u32, bool)>,
    arrays: HashMap<String, (Vec<Logic4Val>, u32, bool)>,
    class_vars: HashMap<String, String>,
    real_vars: HashSet<String>,
    returned: bool,
    ret_val: Logic4Val,
    ret_str: Option<String>,
    ret_darray: Option<Vec<Logic4Val>>,
}

#[derive(Debug, Clone)]
struct ClassInstance {
    class_name: String,
    fields: HashMap<String, (Logic4Val, u32, bool, bool)>,
    strings: HashMap<String, String>,
    arrays: HashMap<String, (ArrayMeta, Vec<Logic4Val>)>,
}

#[derive(Debug, Default)]
struct ClassHeap {
    next_handle: u64,
    objects: HashMap<u64, ClassInstance>,
    /// Stack of `(object_handle, active_class_scope)` for active methods/constructors.
    /// Handle `0` indicates a non-method call barrier so outer `this` does not leak.
    obj_stack: Vec<(u64, String)>,
    static_fields: HashMap<(String, String), (Logic4Val, u32, bool, bool)>,
    static_strings: HashMap<(String, String), String>,
}

#[inline]
fn sign_extend_i64(aval: u64, w: u32) -> i64 {
    if w == 0 || w >= 64 {
        aval as i64
    } else {
        let shift = 64 - w;
        ((aval << shift) as i64) >> shift
    }
}

fn expr_to_assign_target(expr: &ProcExpr) -> Option<AssignTarget> {
    match expr {
        ProcExpr::Ident(n) => Some(AssignTarget::Signal(n.clone())),
        ProcExpr::BitSelect { name, index } => Some(AssignTarget::BitSelect {
            name: name.clone(),
            index: index.clone(),
        }),
        ProcExpr::PartSelect { name, msb, lsb } => Some(AssignTarget::PartSelect {
            name: name.clone(),
            msb: *msb,
            lsb: *lsb,
        }),
        ProcExpr::IndexedPartSelect {
            name,
            base,
            width,
            ascending,
        } => Some(AssignTarget::IndexedPartSelect {
            name: name.clone(),
            base: base.clone(),
            width: width.clone(),
            ascending: *ascending,
        }),
        ProcExpr::ArrayIndex {
            name,
            index,
            index2,
        } => Some(AssignTarget::ArrayIndex {
            name: name.clone(),
            index: index.clone(),
            index2: index2.clone(),
        }),
        ProcExpr::Concat(parts) => {
            let mut out = Vec::with_capacity(parts.len());
            for p in parts {
                out.push(expr_to_assign_target(p)?);
            }
            Some(AssignTarget::Concat(out))
        }
        _ => None,
    }
}

fn logic4_case_match(
    kind: frontend::procedural::CaseKind,
    sel: Logic4Val,
    arm: Logic4Val,
    w: u32,
) -> bool {
    let mask = width_mask(w);
    match kind {
        frontend::procedural::CaseKind::Normal => {
            (sel.aval & mask) == (arm.aval & mask) && (sel.bval & mask) == (arm.bval & mask)
        }
        frontend::procedural::CaseKind::Casez => {
            // '?' / 'z' has bval=1, aval=0
            let sel_z = sel.bval & !sel.aval & mask;
            let arm_z = arm.bval & !arm.aval & mask;
            let dc = sel_z | arm_z;
            ((sel.aval ^ arm.aval) & mask & !dc) == 0 && ((sel.bval ^ arm.bval) & mask & !dc) == 0
        }
        frontend::procedural::CaseKind::Casex => {
            // Both 'x' and 'z'/'?' have bval=1
            let dc = (sel.bval | arm.bval) & mask;
            ((sel.aval ^ arm.aval) & mask & !dc) == 0
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct ResolvedPortLink {
    src_id: FlatNetId,
    dst_id: FlatNetId,
    src_w: u32,
    src_real: bool,
    src_signed: bool,
    dst_w: u32,
    dst_real: bool,
    dst_two_state: bool,
}

#[derive(Debug, Clone)]
enum FastExpr {
    Lit {
        val: Logic4Val,
        width: u32,
        is_signed: bool,
    },
    Net {
        id: FlatNetId,
        width: u32,
        is_signed: bool,
    },
    BitSelect {
        id: FlatNetId,
        idx: Box<FastExpr>,
    },
    PartSelect {
        id: FlatNetId,
        lo: u32,
        mask: u64,
        width: u32,
    },
    Unary {
        op: UnaryOp,
        expr: Box<FastExpr>,
        width: u32,
        is_signed: bool,
    },
    Binary {
        op: BinaryOp,
        lhs: Box<FastExpr>,
        rhs: Box<FastExpr>,
        lw: u32,
        rw: u32,
        both_signed: bool,
        width: u32,
        is_signed: bool,
    },
    Ternary {
        cond: Box<FastExpr>,
        cond_w: u32,
        t: Box<FastExpr>,
        f: Box<FastExpr>,
        width: u32,
        is_signed: bool,
    },
}

impl FastExpr {
    fn width(&self) -> u32 {
        match self {
            FastExpr::Lit { width, .. }
            | FastExpr::Net { width, .. }
            | FastExpr::PartSelect { width, .. }
            | FastExpr::Unary { width, .. }
            | FastExpr::Binary { width, .. }
            | FastExpr::Ternary { width, .. } => *width,
            FastExpr::BitSelect { .. } => 1,
        }
    }

    fn is_signed(&self) -> bool {
        match self {
            FastExpr::Lit { is_signed, .. }
            | FastExpr::Net { is_signed, .. }
            | FastExpr::Unary { is_signed, .. }
            | FastExpr::Binary { is_signed, .. }
            | FastExpr::Ternary { is_signed, .. } => *is_signed,
            FastExpr::BitSelect { .. } | FastExpr::PartSelect { .. } => false,
        }
    }
}

#[derive(Debug, Clone)]
struct FastAssign {
    dst: FlatNetId,
    dst_w: u32,
    dst_two_state: bool,
    expr: FastExpr,
}

#[derive(Debug, Clone)]
enum FastStmt {
    Blocking(FastAssign),
    NonBlocking(FastAssign),
    If {
        cond: FastExpr,
        cond_w: u32,
        then_body: Vec<FastStmt>,
        else_body: Vec<FastStmt>,
    },
}

#[derive(Debug, Clone)]
struct InstanceNode {
    path: String,
    module_name: String,
    mod_idx: usize,
    file_idx: Option<usize>,
    port_links: Vec<(String, String)>, // (child_full_sig, parent_full_sig)
    resolved_port_links: Vec<ResolvedPortLink>,
    array_port_links: Vec<(String, String, bool)>, // (parent_arr_full, child_arr_full, is_output)
    expr_port_links: Vec<(FlatNetId, ProcExpr)>,
    output_expr_links: Vec<(FlatNetId, AssignTarget)>,
    comb_indices: Vec<usize>,
    assign_indices: Vec<usize>,
    ff_indices: Vec<(Vec<(String, EdgeKind)>, usize)>,
    fast_assigns: FastHashMap<usize, FastAssign>,
    fast_combs: FastHashMap<usize, Vec<FastStmt>>,
    fast_ffs: FastHashMap<usize, Vec<FastStmt>>,
    resolved_ff_sens: FastHashMap<usize, Vec<(usize, EdgeKind)>>,
}

#[derive(Debug, Clone)]
enum ExecFrame {
    Seq {
        stmts: Arc<Vec<ProcStmt>>,
        pc: usize,
    },
    RepeatLoop {
        remaining: usize,
        body: Arc<Vec<ProcStmt>>,
    },
    WhileLoop {
        cond: Arc<ProcExpr>,
        body: Arc<Vec<ProcStmt>>,
        yielded_once: bool,
    },
    ForLoop {
        var: Arc<str>,
        cond: Arc<ProcExpr>,
        step: i64,
        step_expr: Option<Arc<ProcExpr>>,
        body: Arc<Vec<ProcStmt>>,
        need_cond: bool,
        local_var: bool,
    },
}

#[derive(Debug, Clone)]
struct ThreadState {
    inst_path: Arc<str>,
    mod_name: Arc<str>,
    mod_idx: usize,
    file_idx: Option<usize>,
    scale: u64,
    locals: HashMap<String, i64>,
    stack: Vec<ExecFrame>,
    waiting_event: Option<Vec<(String, EdgeKind)>>,
    terminated: bool,
    parent_tid: Option<usize>,
    children: Vec<usize>,
    waiting_fork_join: Option<usize>,
}

#[derive(Debug, Clone)]
enum WheelPayload {
    WakeThread(usize),
    PeriodicTick {
        inst_path: Arc<str>,
        delay_ps: u64,
        body: Arc<Vec<ProcStmt>>,
    },
    DelayedNetUpdate {
        net_id: FlatNetId,
        val: Logic4Val,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SaifNetStats {
    pub signal_path: String,
    pub width: u32,
    pub t0_ps: u64,
    pub t1_ps: u64,
    pub tx_ps: u64,
    pub tc_toggles: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UltraSimSummary {
    pub top_module: String,
    pub finished_by_stmt: bool,
    #[serde(default)]
    pub tb_failed: bool,
    pub sim_time_ps: u64,
    pub delta_cycles: u64,
    pub events_executed: u64,
    pub nba_commits: u64,
    pub active_evaluations: u64,
    pub sequential_pdes_batches: u64,
    pub parallel_pdes_batches: u64,
    pub sva_assertions_total: usize,
    pub sva_assertions_passed: usize,
    pub sva_assertions_failed: usize,
    pub ucis_line_pct: f64,
    pub ucis_branch_pct: f64,
    pub ucis_toggle_pct: f64,
    pub ucis_fsm_state_pct: f64,
    pub ucis_overall_pct: f64,
    pub timing_violations: usize,
    pub display_lines: usize,
    pub vcd_changes_recorded: usize,
}

#[derive(Debug, Clone, Copy)]
struct ArrayMeta {
    lo1: i64,
    depth1: usize,
    is_dynamic: bool,
    lo2: i64,
    depth2: usize,
    elem_width: u32,
    is_signed: bool,
    is_real: bool,
    is_queue: bool,
    max_len: Option<usize>,
    is_string: bool,
    left_idx: i64,
    right_idx: i64,
    is_two_state: bool,
}

pub struct UltraSimEngine {
    pub system: CompiledSystem,
    pub net_ids: BTreeMap<String, FlatNetId>,
    pub id_to_name: Vec<String>,
    pub net_widths: Vec<u32>,
    /// Per-net flag: true for 2-state types (`bit`, `byte`, `shortint`, `int`,
    /// `longint`) whose X/Z values are coerced to 0.
    pub net_two_state: Vec<bool>,
    /// Per-net signedness flag for assignment/port-link widening conversions.
    pub net_signed: Vec<bool>,
    /// Nets currently held by `force`; their other drivers are ignored until
    /// the matching `release`.
    forced_nets: std::collections::HashSet<u32>,
    /// Set while a `force` write is being applied, so the forced-net guard is
    /// bypassed for that one write.
    in_force: bool,
    pub netlist: StagedNetlistEngine,
    pub prev_values: Vec<Logic4Val>,
    pub toggle_counts: Vec<u64>,
    pub arrays: HashMap<String, Vec<Logic4Val>>,
    pub saif_t0_ps: Vec<u64>,
    pub saif_t1_ps: Vec<u64>,
    pub saif_tx_ps: Vec<u64>,
    last_saif_time_ps: u64,

    instances: Vec<Arc<InstanceNode>>,
    threads: Vec<ThreadState>,
    final_blocks: Vec<(String, Vec<ProcStmt>)>,
    final_blocks_executed: bool,
    wheel: SlottedTimingWheel<WheelPayload>,
    pub scheduler: StratifiedScheduler,
    pub parallel_sched: ParallelScheduler,
    pub sva_engine: SvaEngine,
    pub timing_engine: TimingCheckEngine,
    pub ucdb: UcisDatabase,

    // Fast lookup tables populated at elaboration to avoid per-statement allocations
    scoped_net_ids: FastHashMap<String, FastHashMap<String, FlatNetId>>,
    inst_to_mod: FastHashMap<String, String>,
    inst_to_scale: FastHashMap<String, u64>,
    inst_to_file_idx: FastHashMap<String, usize>,
    mod_file_names: FastHashMap<String, String>,
    mod_file_idx: FastHashMap<String, usize>,
    mod_processes: FastHashMap<String, Arc<Vec<ProcProcess>>>,
    mod_procs_by_idx: Vec<Arc<Vec<ProcProcess>>>,
    file_names_by_idx: Vec<String>,
    file_line_hits: Vec<Vec<u64>>,
    file_line_extra: Vec<FastHashMap<u32, u64>>,
    file_branch_hits: Vec<FastHashMap<(u32, usize), u64>>,
    toggle_points: Vec<Option<coverage::toggle_coverage::SignalTogglePoint>>,
    has_any_port_links: bool,
    edges_scratch: Vec<(usize, EdgeKind)>,
    wake_threads_scratch: Vec<usize>,
    periodic_tasks_scratch: Vec<(Arc<str>, u64, Arc<Vec<ProcStmt>>)>,
    comb_locals_scratch: HashMap<String, i64>,
    has_classes: bool,
    has_real_params: bool,
    fn_call_depth: AtomicUsize,
    fn_string_args_active: AtomicUsize,
    fn_static_overrides_active: AtomicUsize,

    // Enum decoding map per instance.signal -> (val -> state_name)
    fsm_value_maps: HashMap<String, HashMap<i64, String>>,
    // VCD tracking
    pub vcd_dump_file: Option<String>,
    vcd_body: String,
    vcd_header_written: bool,
    vcd_syms: Vec<String>,
    vcd_last_time: Option<u64>,
    pub vcd_changes: usize,

    pub sim_time_ps: u64,
    pub total_delta_cycles: u64,
    pub total_events_executed: u64,
    pub total_nba_commits: u64,
    pub total_active_evals: u64,
    pub finished: bool,
    pub tb_failed: bool,
    t0_comb_settled: bool,
    array_meta: FastHashMap<String, ArrayMeta>,
    signal_ranges: FastHashMap<String, (i64, i64)>,
    call_frames: Vec<CallableFrame>,
    fn_call_frames: std::sync::Mutex<Vec<CallableFrame>>,
    fn_ret_darray: std::sync::Mutex<Option<Vec<Logic4Val>>>,
    /// Storage for `string` variables, keyed by `instance::variable`.
    string_vars: FastHashMap<String, String>,
    /// Fully-qualified names of variables declared with type `string`.
    string_nets: FastHashSet<String>,
    /// Fully-qualified names of variables/nets declared as `real`/`realtime`.
    real_nets: FastHashSet<String>,
    /// Element storage for arrays of strings, keyed by `instance::array`.
    string_arrays: FastHashMap<String, HashMap<usize, String>>,
    /// String arguments of the function currently being evaluated, keyed like
    /// ordinary string variables so the function body sees the text.
    fn_string_args: std::sync::Mutex<HashMap<String, String>>,
    fn_static_overrides: std::sync::Mutex<HashMap<u32, Logic4Val>>,
    /// Reference-counted/heap-allocated SystemVerilog class instances and static properties.
    class_heap: std::sync::Mutex<ClassHeap>,
    pub display_logs: Vec<String>,
    pub timing_violations_log: Vec<String>,
}

impl std::fmt::Debug for UltraSimEngine {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("UltraSimEngine")
            .field("top_module", &self.system.top_module)
            .field("sim_time_ps", &self.sim_time_ps)
            .field("nets", &self.id_to_name.len())
            .finish()
    }
}

impl UltraSimEngine {
    /// Compile raw SystemVerilog `(filename, source)` files and initialize the simulation kernel.
    pub fn from_sources(
        sources: &[(&str, &str)],
        defines: &[&str],
        explicit_top: Option<&str>,
    ) -> Result<Self, String> {
        Self::from_sources_with_incdirs(sources, defines, &[], explicit_top)
    }

    /// Compile SystemVerilog sources with explicit include search directories (`-I` / `+incdir+`).
    pub fn from_sources_with_incdirs(
        sources: &[(&str, &str)],
        defines: &[&str],
        incdirs: &[&str],
        explicit_top: Option<&str>,
    ) -> Result<Self, String> {
        Self::from_sources_with_options(sources, defines, incdirs, &[], explicit_top)
    }

    /// Compile SystemVerilog sources with explicit include search directories and `-P` parameter overrides.
    pub fn from_sources_with_options(
        sources: &[(&str, &str)],
        defines: &[&str],
        incdirs: &[&str],
        param_overrides: &[&str],
        explicit_top: Option<&str>,
    ) -> Result<Self, String> {
        let sys = ProceduralCompiler::compile_sources_with_options(
            sources,
            defines,
            incdirs,
            param_overrides,
            explicit_top,
        )?;
        let mut engine = Self::from_compiled_system(sys)?;
        for (_, src) in sources {
            for d in sva::SvaParser::parse_file(src) {
                engine.sva_engine.add_directive(d);
            }
        }
        Ok(engine)
    }

    /// Build a live simulation kernel from an already-compiled `CompiledSystem`.
    pub fn from_compiled_system(system: CompiledSystem) -> Result<Self, String> {
        let mut net_ids = BTreeMap::new();
        let mut id_to_name = Vec::new();
        let mut net_widths = Vec::new();
        let mut net_two_state = Vec::new();
        let mut net_is_wire = Vec::new();
        let mut arrays = HashMap::new();
        let mut instances = Vec::new();
        let mut threads = Vec::new();
        let mut wheel = SlottedTimingWheel::new(1);
        let mut ucdb = UcisDatabase::new(&system.top_module, 1);
        let mut fsm_value_maps = HashMap::new();
        let mut string_nets: FastHashSet<String> = FastHashSet::default();

        let mut mod_name_to_idx: FastHashMap<String, usize> = FastHashMap::default();
        let mut mod_file_names: FastHashMap<String, String> = FastHashMap::default();
        let mut mod_file_idx: FastHashMap<String, usize> = FastHashMap::default();
        let mut mod_processes: FastHashMap<String, Arc<Vec<ProcProcess>>> = FastHashMap::default();
        let mut mod_procs_by_idx: Vec<Arc<Vec<ProcProcess>>> =
            Vec::with_capacity(system.modules.len());
        let mut file_name_to_idx: FastHashMap<String, usize> = FastHashMap::default();
        let mut file_names_by_idx: Vec<String> = Vec::new();
        let mut file_max_line: Vec<usize> = Vec::new();

        for (mname, m) in &system.modules {
            let midx = mod_procs_by_idx.len();
            mod_name_to_idx.insert(mname.clone(), midx);
            let procs_arc = Arc::new(m.processes.clone());
            mod_procs_by_idx.push(Arc::clone(&procs_arc));
            mod_processes.insert(mname.clone(), procs_arc);
            mod_file_names.insert(mname.clone(), m.file_name.clone());
            let fidx = if let Some(&existing) = file_name_to_idx.get(&m.file_name) {
                existing
            } else {
                let idx = file_names_by_idx.len();
                file_name_to_idx.insert(m.file_name.clone(), idx);
                file_names_by_idx.push(m.file_name.clone());
                file_max_line.push(0);
                idx
            };
            mod_file_idx.insert(mname.clone(), fidx);
            if let Some(&max_ln) = m.executable_lines.keys().max() {
                let ln_usize = max_ln as usize;
                if ln_usize > file_max_line[fidx] {
                    file_max_line[fidx] = ln_usize;
                }
            }
        }
        let file_line_hits: Vec<Vec<u64>> = file_max_line
            .iter()
            .map(|&m| vec![0u64; (m + 1).min(65_536)])
            .collect();
        let file_line_extra: Vec<FastHashMap<u32, u64>> =
            (0..file_names_by_idx.len()).map(|_| FastHashMap::default()).collect();
        let file_branch_hits: Vec<FastHashMap<(u32, usize), u64>> =
            (0..file_names_by_idx.len()).map(|_| FastHashMap::default()).collect();

        fn instantiate_recursive(
            sys: &CompiledSystem,
            mod_name: &str,
            inst_path: &str,
            mod_name_to_idx: &FastHashMap<String, usize>,
            mod_file_idx: &FastHashMap<String, usize>,
            net_ids: &mut BTreeMap<String, FlatNetId>,
            id_to_name: &mut Vec<String>,
            net_widths: &mut Vec<u32>,
            net_two_state: &mut Vec<bool>,
            net_is_wire: &mut Vec<bool>,
            arrays: &mut HashMap<String, Vec<Logic4Val>>,
            instances: &mut Vec<InstanceNode>,
            threads: &mut Vec<ThreadState>,
            wheel: &mut SlottedTimingWheel<WheelPayload>,
            ucdb: &mut UcisDatabase,
            fsm_value_maps: &mut HashMap<String, HashMap<i64, String>>,
            string_nets: &mut FastHashSet<String>,
            parent_port_links: Vec<(String, String)>,
            pending_expr_ports: &mut Vec<(String, String, ProcExpr, bool)>,
        ) -> Result<(), String> {
            let m = sys
                .modules
                .get(mod_name)
                .ok_or_else(|| format!("Undefined module '{mod_name}'"))?;
            let mod_idx = mod_name_to_idx.get(mod_name).copied().unwrap_or(0);
            let file_idx = mod_file_idx.get(mod_name).copied();
            let inst_arc: Arc<str> = Arc::from(inst_path);
            let mod_arc: Arc<str> = Arc::from(mod_name);

            // Register signals & coverage metadata
            let line_cov = ucdb
                .file_lines
                .entry(m.file_name.clone())
                .or_insert_with(|| FileLineCoverage::new(&m.file_name));
            for (&ln, text) in &m.executable_lines {
                line_cov.register_line(ln, text);
            }
            let branch_cov = ucdb
                .file_branches
                .entry(m.file_name.clone())
                .or_insert_with(|| FileBranchCoverage::new(&m.file_name));
            for bd in &m.branch_decls {
                let arm_refs: Vec<&str> = bd.arm_names.iter().map(|s| s.as_str()).collect();
                let bp = if arm_refs == ["TRUE", "FALSE"] {
                    BranchPoint::new_binary(bd.id, &m.file_name, bd.line as u32, &bd.expression)
                } else {
                    BranchPoint::new_case(
                        bd.id,
                        &m.file_name,
                        bd.line as u32,
                        &bd.expression,
                        &arm_refs,
                    )
                };
                branch_cov.add_branch(bp);
            }

            for sig in &m.signals {
                let full = format!("{inst_path}.{}", sig.name);
                if sig.type_name == "string" {
                    string_nets.insert(full.clone());
                }
                if !net_ids.contains_key(&full) {
                    let id = FlatNetId(id_to_name.len() as u32);
                    net_ids.insert(full.clone(), id);
                    id_to_name.push(full.clone());
                    net_widths.push(sig.width.max(1));
                    // `bit` and the integral 2-state types (`byte`,
                    // `shortint`, `int`, `longint`) initialise to 0; four-state
                    // types (`logic`, `reg`, `integer`, `time`) initialise to X.
                    let base_ty = sig.type_name.split(' ').next().unwrap_or("");
                    let enum_two_state = m.enums.get(base_ty).map(|e| e.is_two_state).unwrap_or(false);
                    let is_2s = sig.is_two_state
                        || enum_two_state
                        || matches!(
                            base_ty,
                            "bit" | "byte" | "shortint" | "int" | "longint" | "real" | "realtime"
                        );
                    net_two_state.push(is_2s);
                    let is_w = !is_2s
                        && !sig.is_input
                        && !sig.is_output
                        && (m.wire_signals.contains(&sig.name)
                            || matches!(
                                base_ty,
                                "wire" | "tri" | "wand" | "wor" | "uwire"
                            ));
                    net_is_wire.push(is_w);
                    ucdb.toggle_db.register_signal(&full, sig.width.max(1));
                }
                if let Some(en) = m.enums.get(&sig.type_name) {
                    let mut val_map = HashMap::new();
                    let state_names: Vec<&str> = en.variants.keys().map(|s| s.as_str()).collect();
                    let mut pairs = Vec::new();
                    for &s1 in &state_names {
                        for &s2 in &state_names {
                            if s1 != s2 {
                                pairs.push((s1, s2));
                            }
                        }
                    }
                    let mut fsm = FsmCoverageInstance::new(&full, &state_names, &pairs);
                    for (sname, &sval) in &en.variants {
                        val_map.insert(sval, sname.clone());
                    }
                    if let Some(first) = state_names.first() {
                        fsm.set_initial_state(first);
                    }
                    ucdb.fsm_db.register_fsm(fsm);
                    fsm_value_maps.insert(full, val_map);
                }
            }

            // Also auto-detect classic localparam/parameter `case (state)` FSMs when not `typedef enum`.
            let mut case_fsm_arms: BTreeMap<String, Vec<i64>> = BTreeMap::new();
            for proc_item in &m.processes {
                match proc_item {
                    ProcProcess::AlwaysComb { body, .. }
                    | ProcProcess::AlwaysFf { body, .. }
                    | ProcProcess::Initial { body, .. } => {
                        collect_case_fsm_arms(body, &mut case_fsm_arms);
                    }
                    _ => {}
                }
            }
            for sig in &m.signals {
                let full = format!("{inst_path}.{}", sig.name);
                if fsm_value_maps.contains_key(&full) {
                    continue;
                }
                if let Some(vals) = case_fsm_arms.get(&sig.name) {
                    if let Some(labeled) = infer_param_fsm_labels(&sig.name, vals, &m.parameters) {
                        let mut val_map = HashMap::new();
                        let state_names: Vec<&str> =
                            labeled.iter().map(|(s, _)| s.as_str()).collect();
                        let mut pairs = Vec::new();
                        for &s1 in &state_names {
                            for &s2 in &state_names {
                                if s1 != s2 {
                                    pairs.push((s1, s2));
                                }
                            }
                        }
                        let mut fsm = FsmCoverageInstance::new(&full, &state_names, &pairs);
                        for (sname, sval) in &labeled {
                            val_map.insert(*sval, sname.clone());
                        }
                        if let Some(first) = state_names.first() {
                            fsm.set_initial_state(first);
                        }
                        ucdb.fsm_db.register_fsm(fsm);
                        fsm_value_maps.insert(full, val_map);
                    }
                }
            }

            for arr in &m.arrays {
                let total = if arr.is_dynamic {
                    0
                } else {
                    arr.depth
                        .max(1)
                        .saturating_mul(arr.dim2_depth.max(1))
                        .min(1_048_576)
                };
                arrays.insert(
                    format!("{inst_path}.{}", arr.name),
                    vec![Logic4Val::ZERO; total],
                );
            }

            let mut comb_indices = Vec::new();
            let mut assign_indices = Vec::new();
            let mut ff_indices = Vec::new();
            let scale_ps = m.timescale_unit_ps.max(1);

            for (idx, proc_item) in m.processes.iter().enumerate() {
                match proc_item {
                    ProcProcess::ContinuousAssign { .. } => assign_indices.push(idx),
                    ProcProcess::AlwaysComb { .. } => comb_indices.push(idx),
                    ProcProcess::AlwaysFf { sensitivity, .. } => {
                        ff_indices.push((sensitivity.clone(), idx));
                    }
                    ProcProcess::AlwaysPeriodic {
                        delay_ticks, body, ..
                    } => {
                        let d_ps = delay_ticks.saturating_mul(scale_ps).max(1);
                        wheel.schedule_event(
                            d_ps,
                            WheelPayload::PeriodicTick {
                                inst_path: Arc::clone(&inst_arc),
                                delay_ps: d_ps,
                                body: Arc::new(body.clone()),
                            },
                        );
                    }
                    ProcProcess::Initial { body, .. } => {
                        let tid = threads.len();
                        threads.push(ThreadState {
                            inst_path: Arc::clone(&inst_arc),
                            mod_name: Arc::clone(&mod_arc),
                            mod_idx,
                            file_idx,
                            scale: scale_ps,
                            locals: HashMap::new(),
                            stack: vec![ExecFrame::Seq {
                                stmts: Arc::new(body.clone()),
                                pc: 0,
                            }],
                            waiting_event: None,
                            terminated: false,
                            parent_tid: None,
                            children: Vec::new(),
                            waiting_fork_join: None,
                        });
                        wheel.schedule_event(0, WheelPayload::WakeThread(tid));
                    }
                    ProcProcess::Final { .. } | ProcProcess::VarInit { .. } => {}
                }
            }

            // Child instances
            for child in &m.instances {
                let child_path = format!("{inst_path}.{}", child.instance_name);
                let mut links = Vec::new();
                let mut connected_ports = HashSet::new();
                for uport in &child.unconnected_ports {
                    connected_ports.insert(uport.clone());
                }
                let child_mod_opt = sys.modules.get(&child.module_type);
                for (p_port, parent_sig) in &child.port_connections {
                    if let Some(child_mod) = child_mod_opt {
                        if !child_mod
                            .signals
                            .iter()
                            .any(|s| (s.is_input || s.is_output) && s.name == *p_port)
                        {
                            return Err(format!(
                                "Unknown port '{}' on module '{}'",
                                p_port, child_mod.name
                            ));
                        }
                    }
                    connected_ports.insert(p_port.clone());
                    if let (Some(child_mod), Some((elem_idx, count))) =
                        (child_mod_opt, child.array_slice)
                    {
                        if count > 1 {
                            if let (Some(csig), Some(psig)) = (
                                child_mod.signals.iter().find(|s| s.name == *p_port),
                                m.signals.iter().find(|s| s.name == *parent_sig),
                            ) {
                                let pw = csig.width.max(1) as usize;
                                let par_w = psig.width.max(1) as usize;
                                if par_w == pw * count {
                                    let lsb = elem_idx * pw;
                                    let msb = lsb + pw - 1;
                                    let c_full = format!("{child_path}.{p_port}");
                                    let is_out = csig.is_output && !csig.is_input;
                                    pending_expr_ports.push((
                                        inst_path.to_string(),
                                        c_full,
                                        ProcExpr::PartSelect {
                                            name: parent_sig.clone(),
                                            msb,
                                            lsb,
                                        },
                                        is_out,
                                    ));
                                    continue;
                                }
                            }
                        }
                    }
                    let c_full = format!("{child_path}.{p_port}");
                    let p_full = format!("{inst_path}.{parent_sig}");
                    if !net_ids.contains_key(&p_full) {
                        let pid = FlatNetId(id_to_name.len() as u32);
                        net_ids.insert(p_full.clone(), pid);
                        id_to_name.push(p_full.clone());
                        net_widths.push(32);
                        net_two_state.push(false);
                        net_is_wire.push(false);
                    }
                    links.push((c_full, p_full));
                }
                if let Some(child_mod) = child_mod_opt {
                    for (p_port, expr) in &child.expr_port_connections {
                        connected_ports.insert(p_port.clone());
                        let c_full = format!("{child_path}.{p_port}");
                        let is_out = child_mod
                            .signals
                            .iter()
                            .find(|s| s.name == *p_port)
                            .map(|s| s.is_output && !s.is_input)
                            .unwrap_or(false);
                        pending_expr_ports.push((inst_path.to_string(), c_full, expr.clone(), is_out));
                    }
                    if !child.positional_ports.is_empty() {
                        let port_list: Vec<_> = if child_mod.port_count > 0 {
                            child_mod
                                .signals
                                .iter()
                                .take(child_mod.port_count)
                                .cloned()
                                .collect()
                        } else {
                            child_mod
                                .signals
                                .iter()
                                .filter(|s| s.is_input || s.is_output)
                                .cloned()
                                .collect()
                        };
                        for (idx, opt_expr) in child.positional_ports.iter().enumerate() {
                            let Some(expr) = opt_expr else {
                                continue;
                            };
                            let Some(port_sig) = port_list.get(idx) else {
                                continue;
                            };
                            connected_ports.insert(port_sig.name.clone());
                            let c_full = format!("{child_path}.{}", port_sig.name);
                            let is_out = port_sig.is_output && !port_sig.is_input;
                            if let ProcExpr::Ident(parent_sig) = expr {
                                let p_full = format!("{inst_path}.{parent_sig}");
                                if !net_ids.contains_key(&p_full) {
                                    let pid = FlatNetId(id_to_name.len() as u32);
                                    net_ids.insert(p_full.clone(), pid);
                                    id_to_name.push(p_full.clone());
                                    net_widths.push(port_sig.width);
                                    net_two_state.push(false);
                                    net_is_wire.push(false);
                                }
                                links.push((c_full, p_full));
                            } else {
                                pending_expr_ports.push((
                                    inst_path.to_string(),
                                    c_full,
                                    expr.clone(),
                                    is_out,
                                ));
                            }
                        }
                    }
                    if child.wildcard_ports {
                        let port_list: Vec<_> = if child_mod.port_count > 0 {
                            child_mod
                                .signals
                                .iter()
                                .take(child_mod.port_count)
                                .cloned()
                                .collect()
                        } else {
                            child_mod
                                .signals
                                .iter()
                                .filter(|s| s.is_input || s.is_output)
                                .cloned()
                                .collect()
                        };
                        for port_sig in &port_list {
                            if connected_ports.contains(&port_sig.name) {
                                continue;
                            }
                            let p_full = format!("{inst_path}.{}", port_sig.name);
                            if net_ids.contains_key(&p_full)
                                || m.signals.iter().any(|s| s.name == port_sig.name)
                            {
                                connected_ports.insert(port_sig.name.clone());
                                if !net_ids.contains_key(&p_full) {
                                    let pid = FlatNetId(id_to_name.len() as u32);
                                    net_ids.insert(p_full.clone(), pid);
                                    id_to_name.push(p_full.clone());
                                    net_widths.push(port_sig.width);
                                    net_two_state.push(port_sig.is_two_state);
                                    net_is_wire.push(false);
                                }
                                let c_full = format!("{child_path}.{}", port_sig.name);
                                links.push((c_full, p_full));
                            }
                        }
                    }
                    for port_sig in &child_mod.signals {
                        if port_sig.is_input && !connected_ports.contains(&port_sig.name) {
                            if let Some(ref def_expr) = port_sig.default_expr {
                                let c_full = format!("{child_path}.{}", port_sig.name);
                                pending_expr_ports.push((
                                    child_path.clone(),
                                    c_full,
                                    def_expr.clone(),
                                    false,
                                ));
                            }
                        }
                    }
                }
                if sys.modules.contains_key(&child.module_type) {
                    instantiate_recursive(
                        sys,
                        &child.module_type,
                        &child_path,
                        mod_name_to_idx,
                        mod_file_idx,
                        net_ids,
                        id_to_name,
                        net_widths,
                        net_two_state,
                        net_is_wire,
                        arrays,
                        instances,
                        threads,
                        wheel,
                        ucdb,
                        fsm_value_maps,
                        string_nets,
                        links,
                        pending_expr_ports,
                    )?;
                }
            }

            instances.push(InstanceNode {
                path: inst_path.to_string(),
                module_name: mod_name.to_string(),
                mod_idx,
                file_idx,
                port_links: parent_port_links,
                resolved_port_links: Vec::new(),
                array_port_links: Vec::new(),
                expr_port_links: Vec::new(),
                output_expr_links: Vec::new(),
                comb_indices,
                assign_indices,
                ff_indices,
                fast_assigns: FastHashMap::default(),
                fast_combs: FastHashMap::default(),
                fast_ffs: FastHashMap::default(),
                resolved_ff_sens: FastHashMap::default(),
            });
            Ok(())
        }

        let roots: Vec<String> = if system.root_modules.is_empty() {
            vec![system.top_module.clone()]
        } else {
            system.root_modules.clone()
        };
        let mut pending_expr_ports = Vec::new();
        for root_name in &roots {
            instantiate_recursive(
                &system,
                root_name,
                root_name,
                &mod_name_to_idx,
                &mod_file_idx,
                &mut net_ids,
                &mut id_to_name,
                &mut net_widths,
                &mut net_two_state,
                &mut net_is_wire,
                &mut arrays,
                &mut instances,
                &mut threads,
                &mut wheel,
                &mut ucdb,
                &mut fsm_value_maps,
                &mut string_nets,
                Vec::new(),
                &mut pending_expr_ports,
            )?;
        }

        for (parent_path, c_full, expr, is_out) in pending_expr_ports {
            if let Some(&cid) = net_ids.get(&c_full) {
                if let Some(inst) = instances.iter_mut().find(|i| i.path == parent_path) {
                    if is_out {
                        if let Some(tgt) = expr_to_assign_target(&expr) {
                            inst.output_expr_links.push((cid, tgt));
                        }
                    } else {
                        inst.expr_port_links.push((cid, expr));
                    }
                }
            }
        }

        let final_blocks = instances
            .iter()
            .filter_map(|instance| {
                let module = system.modules.get(&instance.module_name)?;
                Some(
                    module
                        .processes
                        .iter()
                        .filter_map(|process| match process {
                            ProcProcess::Final { body, .. } => {
                                Some((instance.path.clone(), body.clone()))
                            }
                            _ => None,
                        })
                        .collect::<Vec<_>>(),
                )
            })
            .flatten()
            .collect::<Vec<_>>();

        let mut array_meta: FastHashMap<String, ArrayMeta> = FastHashMap::default();
        let mut real_nets: FastHashSet<String> = FastHashSet::default();
        let mut net_signed = vec![false; id_to_name.len().max(1)];
        for inst in &instances {
            if let Some(m) = system.modules.get(&inst.module_name) {
                for sig in &m.signals {
                    let base_ty = sig.type_name.split(' ').next().unwrap_or("");
                    let full = format!("{}.{}", inst.path, sig.name);
                    if matches!(base_ty, "real" | "realtime") {
                        real_nets.insert(full.clone());
                    }
                    let enum_signed = m.enums.get(base_ty).map(|e| e.is_signed).unwrap_or(false);
                    if let Some(&id) = net_ids.get(&full) {
                        if let Some(slot) = net_signed.get_mut(id.0 as usize) {
                            *slot = sig.is_signed || enum_signed;
                        }
                    }
                }
                for arr in &m.arrays {
                    array_meta.insert(
                        format!("{}.{}", inst.path, arr.name),
                        ArrayMeta {
                            lo1: arr.lo_idx,
                            depth1: arr.depth.max(1),
                            is_dynamic: arr.is_dynamic,
                            lo2: arr.dim2_lo,
                            depth2: arr.dim2_depth,
                            elem_width: arr.elem_width.clamp(1, 64),
                            is_signed: arr.is_signed,
                            is_real: arr.is_real,
                            is_queue: arr.is_queue,
                            max_len: arr.max_len,
                            is_string: arr.is_string,
                            left_idx: arr.left_idx,
                            right_idx: arr.right_idx,
                            is_two_state: arr.is_two_state,
                        },
                    );
                }
            }
        }

        let mut has_any_port_links = false;
        for inst in &mut instances {
            if let Some(module_def) = system.modules.get(&inst.module_name) {
                for (c_full, p_full) in &inst.port_links {
                    let short_c = c_full.rsplit('.').next().unwrap_or(c_full);
                    let is_output = module_def
                        .signals
                        .iter()
                        .find(|s| s.name == short_c)
                        .map(|s| s.is_output && !s.is_input)
                        .unwrap_or(false);
                    if let (Some(&cid), Some(&pid)) = (net_ids.get(c_full), net_ids.get(p_full)) {
                        let (src_id, dst_id, src_name, dst_name) = if is_output {
                            (cid, pid, c_full.as_str(), p_full.as_str())
                        } else {
                            (pid, cid, p_full.as_str(), c_full.as_str())
                        };
                        let sidx = src_id.0 as usize;
                        let didx = dst_id.0 as usize;
                        inst.resolved_port_links.push(ResolvedPortLink {
                            src_id,
                            dst_id,
                            src_w: net_widths.get(sidx).copied().unwrap_or(1),
                            src_real: !real_nets.is_empty() && real_nets.contains(src_name),
                            src_signed: net_signed.get(sidx).copied().unwrap_or(false),
                            dst_w: net_widths.get(didx).copied().unwrap_or(1),
                            dst_real: !real_nets.is_empty() && real_nets.contains(dst_name),
                            dst_two_state: net_two_state.get(didx).copied().unwrap_or(false),
                        });
                    }
                    if arrays.contains_key(c_full) && arrays.contains_key(p_full) {
                        inst.array_port_links
                            .push((p_full.clone(), c_full.clone(), is_output));
                    }
                }
            }
            if !inst.resolved_port_links.is_empty()
                || !inst.array_port_links.is_empty()
                || !inst.expr_port_links.is_empty()
                || !inst.output_expr_links.is_empty()
            {
                has_any_port_links = true;
            }
        }

        let num_nets = id_to_name.len().max(1);
        let netlist = StagedNetlistEngine::new(num_nets);
        let mut prev_values = net_two_state
            .iter()
            .zip(net_is_wire.iter())
            .map(|(&is_two_state, &is_w)| {
                if is_two_state {
                    Logic4Val::ZERO
                } else if is_w {
                    Logic4Val::Z
                } else {
                    Logic4Val::X
                }
            })
            .collect::<Vec<_>>();
        prev_values.resize(num_nets, Logic4Val::X);
        let mut vcd_syms = Vec::with_capacity(num_nets);
        for i in 0..num_nets {
            vcd_syms.push(vcd_symbol_for_id(i));
        }

        let mut toggle_points = vec![None; num_nets];
        for (full, &id) in &net_ids {
            let idx = id.0 as usize;
            if idx < num_nets {
                if let Some(sig_cov) = ucdb.toggle_db.signals.get(full) {
                    toggle_points[idx] = Some(coverage::toggle_coverage::SignalTogglePoint::new(
                        full,
                        sig_cov.width,
                    ));
                }
            }
        }

        let mut scoped_net_ids: FastHashMap<String, FastHashMap<String, FlatNetId>> =
            FastHashMap::default();
        for (full, &id) in &net_ids {
            if let Some((scope, short)) = full.rsplit_once('.') {
                scoped_net_ids
                    .entry(scope.to_string())
                    .or_default()
                    .insert(short.to_string(), id);
            }
        }

        // Pre-lower simple combinational assigns and always_comb blocks to FlatNetId fast IR.
        for inst in &mut instances {
            if let Some(scope_map) = scoped_net_ids.get(&inst.path) {
                let procs = &mod_procs_by_idx[inst.mod_idx];
                let can_resolve_net = |name: &str| -> Option<(FlatNetId, u32, bool, bool)> {
                    if name.contains('.') {
                        return None;
                    }
                    let id = scope_map.get(name).copied()?;
                    let full = &id_to_name[id.0 as usize];
                    if real_nets.contains(full)
                        || string_nets.contains(full)
                        || arrays.contains_key(full)
                    {
                        return None;
                    }
                    let w = net_widths.get(id.0 as usize).copied().unwrap_or(1).clamp(1, 64);
                    let s = net_signed.get(id.0 as usize).copied().unwrap_or(false);
                    let ts = net_two_state.get(id.0 as usize).copied().unwrap_or(false);
                    Some((id, w, s, ts))
                };
                for &p_idx in &inst.assign_indices {
                    if let ProcProcess::ContinuousAssign { target, expr, .. } = &procs[p_idx] {
                        if let Some(fa) = try_lower_fast_assign(target, expr, &can_resolve_net) {
                            inst.fast_assigns.insert(p_idx, fa);
                        }
                    }
                }
                for &p_idx in &inst.comb_indices {
                    if let ProcProcess::AlwaysComb { body, .. } = &procs[p_idx] {
                        if let Some(fs) = try_lower_fast_stmts(body, &can_resolve_net) {
                            inst.fast_combs.insert(p_idx, fs);
                        }
                    }
                }
                for (sens, p_idx) in &inst.ff_indices {
                    let mut rs = Vec::with_capacity(sens.len());
                    let mut all_ok = !sens.is_empty();
                    for (sig, kind) in sens {
                        if let Some(nid) = scope_map.get(sig).copied() {
                            rs.push((nid.0 as usize, *kind));
                        } else {
                            all_ok = false;
                            break;
                        }
                    }
                    if all_ok {
                        inst.resolved_ff_sens.insert(*p_idx, rs);
                    }
                    if let ProcProcess::AlwaysFf { body, .. } = &procs[*p_idx] {
                        if let Some(fs) = try_lower_fast_stmts(body, &can_resolve_net) {
                            inst.fast_ffs.insert(*p_idx, fs);
                        }
                    }
                }
            }
        }
        let mut inst_to_mod: FastHashMap<String, String> = FastHashMap::default();
        let mut inst_to_scale: FastHashMap<String, u64> = FastHashMap::default();
        let mut inst_to_file_idx: FastHashMap<String, usize> = FastHashMap::default();
        for inst in &instances {
            inst_to_mod.insert(inst.path.clone(), inst.module_name.clone());
            let scale = system
                .modules
                .get(&inst.module_name)
                .map(|m| m.timescale_unit_ps.max(1))
                .unwrap_or(1000);
            inst_to_scale.insert(inst.path.clone(), scale);
            if let Some(fidx) = inst.file_idx {
                inst_to_file_idx.insert(inst.path.clone(), fidx);
            }
        }
        let mut has_classes = false;
        let mut has_real_params = false;
        for m in system.modules.values() {
            if !m.classes.is_empty() {
                has_classes = true;
            }
            if !m.real_parameters.is_empty() {
                has_real_params = true;
            }
        }
        let mut signal_ranges = FastHashMap::default();
        for inst in &instances {
            if let Some(m) = system.modules.get(&inst.module_name) {
                for (sig_n, &(l, r)) in &m.signal_ranges {
                    signal_ranges.insert(format!("{}.{}", inst.path, sig_n), (l, r));
                }
            }
        }
        let instances: Vec<Arc<InstanceNode>> = instances.into_iter().map(Arc::new).collect();

        let mut string_arrays = FastHashMap::default();
        for (k, m) in &array_meta {
            if m.is_string {
                string_arrays.insert(k.clone(), HashMap::new());
            }
        }
        let mut engine = Self {
            system,
            net_ids,
            id_to_name,
            net_widths,
            net_two_state,
            net_signed,
            forced_nets: std::collections::HashSet::new(),
            in_force: false,
            netlist,
            prev_values,
            toggle_counts: vec![0; num_nets],
            arrays,
            saif_t0_ps: vec![0; num_nets],
            saif_t1_ps: vec![0; num_nets],
            saif_tx_ps: vec![0; num_nets],
            last_saif_time_ps: 0,
            instances,
            threads,
            final_blocks,
            final_blocks_executed: false,
            wheel,
            scheduler: StratifiedScheduler::new(DeltaManager::default_limits()),
            parallel_sched: ParallelScheduler::default(),
            sva_engine: SvaEngine::new(),
            timing_engine: TimingCheckEngine::new(),
            ucdb,
            scoped_net_ids,
            inst_to_mod,
            inst_to_scale,
            inst_to_file_idx,
            mod_file_names,
            mod_file_idx,
            mod_processes,
            mod_procs_by_idx,
            file_names_by_idx,
            file_line_hits,
            file_line_extra,
            file_branch_hits,
            toggle_points,
            has_any_port_links,
            edges_scratch: Vec::new(),
            wake_threads_scratch: Vec::new(),
            periodic_tasks_scratch: Vec::new(),
            comb_locals_scratch: HashMap::new(),
            has_classes,
            has_real_params,
            fn_call_depth: AtomicUsize::new(0),
            fn_string_args_active: AtomicUsize::new(0),
            fn_static_overrides_active: AtomicUsize::new(0),
            fsm_value_maps,
            vcd_dump_file: None,
            vcd_body: String::new(),
            vcd_header_written: false,
            vcd_syms,
            vcd_last_time: None,
            vcd_changes: 0,
            sim_time_ps: 0,
            total_delta_cycles: 0,
            total_events_executed: 0,
            total_nba_commits: 0,
            total_active_evals: 0,
            finished: false,
            tb_failed: false,
            t0_comb_settled: false,
            array_meta,
            signal_ranges,
            call_frames: Vec::new(),
            fn_call_frames: std::sync::Mutex::new(Vec::new()),
            fn_ret_darray: std::sync::Mutex::new(None),
            string_vars: FastHashMap::default(),
            string_nets,
            real_nets,
            string_arrays,
            fn_string_args: std::sync::Mutex::new(HashMap::new()),
            fn_static_overrides: std::sync::Mutex::new(HashMap::new()),
            class_heap: std::sync::Mutex::new(ClassHeap {
                next_handle: 1,
                ..ClassHeap::default()
            }),
            display_logs: Vec::new(),
            timing_violations_log: Vec::new(),
        };

        // SystemVerilog four-state variables begin as X; two-state `bit` variables begin as 0.
        for i in 0..engine.prev_values.len() {
            engine
                .netlist
                .set_active_direct(FlatNetId(i as u32), engine.prev_values[i]);
        }

        // Seed static class properties and evaluate static initializers before `VarInit`.
        let top_inst = engine
            .instances
            .first()
            .map(|i| i.path.as_str())
            .unwrap_or("top")
            .to_string();
        {
            let mut heap = engine.class_heap.lock().unwrap();
            for m in engine.system.modules.values() {
                for (cname, cdef) in &m.classes {
                    for f in &cdef.fields {
                        if !f.is_static {
                            continue;
                        }
                        let def_v = if f.is_two_state {
                            Logic4Val::ZERO
                        } else {
                            mask_to_width(Logic4Val::X, f.width.clamp(1, 64))
                        };
                        if f.is_string {
                            heap.static_strings
                                .entry((cname.clone(), f.name.clone()))
                                .or_insert_with(String::new);
                        } else {
                            heap.static_fields
                                .entry((cname.clone(), f.name.clone()))
                                .or_insert((def_v, f.width.clamp(1, 64), f.is_two_state, f.is_signed));
                        }
                    }
                }
            }
        }
        let static_inits: Vec<(String, String, frontend::procedural::ClassFieldDecl)> = engine
            .system
            .modules
            .values()
            .flat_map(|m| {
                m.classes.iter().flat_map(|(cname, cdef)| {
                    cdef.fields
                        .iter()
                        .filter(|f| f.is_static && f.init_expr.is_some())
                        .map(|f| (cname.clone(), m.name.clone(), f.clone()))
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        for (cname, _mname, f) in static_inits {
            if let Some(ref ie) = f.init_expr {
                let empty_locals = HashMap::new();
                if f.is_string {
                    let s = engine.eval_string(&top_inst, &empty_locals, ie);
                    if let Ok(mut heap) = engine.class_heap.lock() {
                        heap.static_strings.insert((cname, f.name), s);
                    }
                } else {
                    let v = engine.eval_expr(&top_inst, &empty_locals, ie);
                    if let Ok(mut heap) = engine.class_heap.lock() {
                        let w = f.width.clamp(1, 64);
                        heap.static_fields.insert(
                            (cname, f.name),
                            (mask_to_width(v, w), w, f.is_two_state, f.is_signed),
                        );
                    }
                }
            }
        }

        // Apply module-level and static variable declaration initializers before
        // any `always` / `initial` processes begin or `prev_values` is captured.
        let var_inits: Vec<(String, Vec<ProcStmt>)> = engine
            .instances
            .iter()
            .filter_map(|instance| {
                engine.system.modules.get(&instance.module_name).map(|m| {
                    m.processes
                        .iter()
                        .filter_map(|process| match process {
                            ProcProcess::VarInit { body, .. } => {
                                Some((instance.path.clone(), body.clone()))
                            }
                            _ => None,
                        })
                        .collect::<Vec<_>>()
                })
            })
            .flatten()
            .collect();
        for (inst_path, body) in var_inits {
            let mut empty_locals = HashMap::new();
            let _ = engine.exec_stmt_list(&inst_path, &mut empty_locals, &body);
        }
        engine.prev_values = engine.netlist.current_values().to_vec();
        Ok(engine)
    }

    /// Enable internal VCD capture from live signal transitions.
    pub fn enable_vcd_capture(&mut self, file_label: &str) {
        self.vcd_dump_file = Some(file_label.to_string());
    }

    /// Directly set any net (e.g., interactive force or cross-domain photonic detector feedback).
    pub fn set_signal(&mut self, name_or_path: &str, val: Logic4Val) -> bool {
        if let Some(id) = self.resolve_net_id(name_or_path) {
            self.netlist.set_active_direct(id, val);
            true
        } else {
            false
        }
    }

    /// Schedule a delayed net update on the slotted timing wheel (for SDF transport/interconnect delays).
    pub fn schedule_net_update_after(
        &mut self,
        name_or_path: &str,
        delay_ps: u64,
        val: Logic4Val,
    ) -> bool {
        if let Some(id) = self.resolve_net_id(name_or_path) {
            self.wheel
                .schedule_event(delay_ps, WheelPayload::DelayedNetUpdate { net_id: id, val });
            true
        } else {
            false
        }
    }

    /// Read the live 4-state value of any net across the hierarchy.
    pub fn read_signal(&self, name_or_path: &str) -> Option<(String, Logic4Val, u32)> {
        let id = self.resolve_net_id(name_or_path)?;
        let idx = id.0 as usize;
        Some((
            self.id_to_name[idx].clone(),
            self.netlist.read_net(id),
            self.net_widths[idx],
        ))
    }

    fn resolve_net_id(&self, query: &str) -> Option<FlatNetId> {
        if let Some(&id) = self.net_ids.get(query) {
            return Some(id);
        }
        let suffix = format!(".{query}");
        for (full, &id) in &self.net_ids {
            if full.ends_with(&suffix) {
                return Some(id);
            }
        }
        None
    }

    /// Run procedural simulation until `$finish` or `max_time_ps` is reached.
    pub fn run_until(&mut self, max_time_ps: u64) -> Result<UltraSimSummary, SimulatorFatalError> {
        while !self.finished {
            let Some(next_peek) = self.wheel.peek_next_time() else {
                break;
            };
            if next_peek.0 > max_time_ps {
                self.accumulate_saif_duration(max_time_ps);
                self.sim_time_ps = max_time_ps;
                break;
            }
            let Some((next_time, events)) = self.wheel.advance_to_next_time() else {
                break;
            };
            self.accumulate_saif_duration(next_time.0);
            self.sim_time_ps = next_time.0;
            self.execute_timestep(events)?;
        }
        self.execute_final_blocks();
        Ok(self.summary())
    }

    fn execute_final_blocks(&mut self) {
        if self.final_blocks_executed {
            return;
        }
        self.final_blocks_executed = true;
        let was_finished = self.finished;
        self.finished = false;
        let blocks = std::mem::take(&mut self.final_blocks);
        for (inst_path, body) in &blocks {
            if self.finished {
                break;
            }
            let mut locals = HashMap::new();
            let _ = self.exec_stmt_list(inst_path, &mut locals, body);
        }
        self.final_blocks = blocks;
        self.finished |= was_finished;
    }

    /// Execute one external synchronous clock cycle (`clk=0` -> `clk=1`) on the compiled procedural AST,
    /// returning a snapshot of all hierarchical net values. Used by `RtlCoSimDriver` during closed-loop co-sim.
    pub fn step_external_clock_cycle(
        &mut self,
        inputs: &HashMap<String, Logic4Val>,
        clk_net: &str,
        step_ps: u64,
    ) -> Result<HashMap<String, Logic4Val>, SimulatorFatalError> {
        for (name, &val) in inputs {
            let _ = self.set_signal(name, val);
        }
        let half = (step_ps / 2).max(1);
        let _ = self.set_signal(clk_net, Logic4Val::SCALAR_0);
        self.accumulate_saif_duration(self.sim_time_ps + half);
        self.sim_time_ps += half;
        self.execute_timestep(Vec::new())?;

        let _ = self.set_signal(clk_net, Logic4Val::SCALAR_1);
        self.accumulate_saif_duration(self.sim_time_ps + half);
        self.sim_time_ps += half;
        self.execute_timestep(Vec::new())?;

        let mut out = HashMap::new();
        for (idx, name) in self.id_to_name.iter().enumerate() {
            out.insert(name.clone(), self.netlist.read_net(FlatNetId(idx as u32)));
        }
        Ok(out)
    }

    fn accumulate_saif_duration(&mut self, new_time_ps: u64) {
        let dt = new_time_ps.saturating_sub(self.last_saif_time_ps);
        if dt == 0 {
            return;
        }
        self.last_saif_time_ps = new_time_ps;
        let vals = self.netlist.current_values();
        let n = vals.len();
        if n >= self.parallel_sched.threshold {
            // Parallel SAIF state duration accumulation via Rayon
            let t0 = &mut self.saif_t0_ps;
            let t1 = &mut self.saif_t1_ps;
            let tx = &mut self.saif_tx_ps;
            vals.par_iter()
                .zip(t0.par_iter_mut())
                .zip(t1.par_iter_mut())
                .zip(tx.par_iter_mut())
                .for_each(|(((v, a0), a1), ax)| {
                    if v.bval != 0 {
                        *ax += dt;
                    } else if (v.aval & 1) != 0 {
                        *a1 += dt;
                    } else {
                        *a0 += dt;
                    }
                });
        } else {
            for (i, v) in vals.iter().enumerate() {
                if v.bval != 0 {
                    self.saif_tx_ps[i] += dt;
                } else if (v.aval & 1) != 0 {
                    self.saif_t1_ps[i] += dt;
                } else {
                    self.saif_t0_ps[i] += dt;
                }
            }
        }
    }

    fn execute_timestep(&mut self, events: Vec<(scheduler::EventId, WheelPayload)>) -> Result<(), SimulatorFatalError> {
        let mut wake_threads = std::mem::take(&mut self.wake_threads_scratch);
        wake_threads.clear();
        let mut periodic_tasks = std::mem::take(&mut self.periodic_tasks_scratch);
        periodic_tasks.clear();

        for (_, payload) in events {
            self.total_events_executed += 1;
            match payload {
                WheelPayload::WakeThread(tid) => wake_threads.push(tid),
                WheelPayload::PeriodicTick {
                    inst_path,
                    delay_ps,
                    body,
                } => {
                    periodic_tasks.push((inst_path, delay_ps, body));
                }
                WheelPayload::DelayedNetUpdate { net_id, val } => {
                    self.netlist.set_active_direct(net_id, val);
                }
            }
        }

        // Preponed sampling before Active updates
        if self.sva_engine.has_directives() {
            let preponed_snapshot = self.snapshot_short_signals();
            self.sva_engine.set_current_time(self.sim_time_ps);
            self.sva_engine.step_preponed(&preponed_snapshot);
        }

        // Execute periodic drivers (`always #5 clk = ~clk;`)
        for (inst_path, delay_ps, body) in periodic_tasks.drain(..) {
            if !self.finished {
                self.wheel.schedule_event(
                    delay_ps,
                    WheelPayload::PeriodicTick {
                        inst_path: Arc::clone(&inst_path),
                        delay_ps,
                        body: Arc::clone(&body),
                    },
                );
            }
            let mut dummy_locals = std::mem::take(&mut self.comb_locals_scratch);
            dummy_locals.clear();
            let _ = self.exec_stmt_list(&inst_path, &mut dummy_locals, &body);
            self.comb_locals_scratch = dummy_locals;
        }
        self.periodic_tasks_scratch = periodic_tasks;

        // Settle initial continuous assignments / always_comb once before initial threads sample t=0 wires
        if self.sim_time_ps == 0 && !self.t0_comb_settled {
            self.t0_comb_settled = true;
            self.propagate_module_ports();
            let _ = self.evaluate_combinational_pass(true);
            self.propagate_module_ports();
        }

        // Resume any timed `initial` threads
        for &tid in &wake_threads {
            if !self.finished {
                self.resume_thread(tid);
            }
        }
        self.wake_threads_scratch = wake_threads;

        // Stratified Delta Loop (Preponed already captured -> Active/NBA -> Observed -> Reactive)
        let mut delta_iter = 0usize;
        let has_sva = self.sva_engine.has_directives();
        let has_timing = !self.timing_engine.is_empty();
        let mut sva_stepped_this_time: Option<std::collections::HashSet<(String, bool)>> =
            has_sva.then(std::collections::HashSet::new);
        let mut edges_scratch = std::mem::take(&mut self.edges_scratch);
        loop {
            self.scheduler.delta_manager.record_iteration()?;
            self.total_delta_cycles += 1;
            delta_iter += 1;

            // 1. Propagate parent -> child inputs and child -> parent outputs
            self.propagate_module_ports();

            // 2. Evaluate Continuous Assign & AlwaysComb until fixed point (with oscillation guard)
            let comb_changed = self.evaluate_combinational_pass(false)?;

            // 3. Propagate module ports, then detect edges against `prev_values`
            self.propagate_module_ports();
            edges_scratch.clear();
            self.detect_edges_and_record_toggles(&mut edges_scratch);

            // 4. Fire AlwaysFf processes sensitive to observed edges -> stage NBA updates
            self.fire_edge_sensitive_ffs(&edges_scratch);

            // 5. Commit NBA updates atomically
            let nba_changed = self
                .netlist
                .commit_nba_with_toggles(&mut self.toggle_counts);
            self.total_nba_commits += nba_changed as u64;

            // 6. Observed region (before Reactive!): run SVA on true Preponed samples & timing checks
            if (has_timing || has_sva) && !edges_scratch.is_empty() {
                for &(net_idx, edge) in &edges_scratch {
                    let net_name = &self.id_to_name[net_idx];
                    if has_timing {
                        let cur_val = self.netlist.current_values()[net_idx];
                        self.timing_engine.set_current_time(self.sim_time_ps as f64);
                        let viols = self
                            .timing_engine
                            .record_signal_transition(net_name, cur_val);
                        for v in viols {
                            self.timing_violations_log.push(v.message);
                        }
                    }

                    if has_sva && matches!(edge, EdgeKind::Posedge | EdgeKind::Negedge) {
                        let short = net_name.rsplit('.').next().unwrap_or(net_name).to_string();
                        let is_pos = edge == EdgeKind::Posedge;
                        if sva_stepped_this_time
                            .as_mut()
                            .map(|s| s.insert((short.clone(), is_pos)))
                            .unwrap_or(false)
                        {
                            let sva_evs = self.sva_engine.step_observed(&short, is_pos);
                            for ev in sva_evs {
                                if let sva::SvaEvent::Fail {
                                    name, error_msg, ..
                                } = ev
                                {
                                    self.display_logs.push(format!(
                                        "[SVA FAIL @{}ps] {}: {}",
                                        self.sim_time_ps,
                                        name,
                                        error_msg.unwrap_or_default()
                                    ));
                                }
                            }
                        }
                    }
                }
            }

            // 7. Reactive region: wake threads blocked on `@(posedge/negedge sig)`
            let reactive_woken = if !edges_scratch.is_empty() {
                self.wake_event_waiters(&edges_scratch)
            } else {
                false
            };

            // Record FSM state transitions
            if !self.fsm_value_maps.is_empty() {
                self.update_fsm_coverage();
            }

            // Update `prev_values` for next delta iteration
            self.prev_values
                .copy_from_slice(self.netlist.current_values());

            if self.finished || (!comb_changed && nba_changed == 0 && !reactive_woken) || delta_iter >= 64 {
                break;
            }
        }
        self.edges_scratch = edges_scratch;

        // Complete 17-region Postponed boundary & VCD dump
        let _ = self.scheduler.step_full_timestep();
        self.flush_vcd_timestep();
        Ok(())
    }

    fn propagate_module_ports(&mut self) {
        if !self.has_any_port_links {
            return;
        }
        let inst_count = self.instances.len();
        for idx in 0..inst_count {
            for link in &self.instances[idx].resolved_port_links {
                let v = self.netlist.read_net(link.src_id);
                let cast_v = Self::cast_logic_val(
                    v,
                    link.src_w,
                    link.src_real,
                    link.src_signed,
                    link.dst_w,
                    link.dst_real,
                    link.dst_two_state,
                );
                self.netlist.set_active_direct(link.dst_id, cast_v);
            }
            for (p_arr, c_arr, is_output) in &self.instances[idx].array_port_links {
                let (src_key, dst_key) = if *is_output {
                    (c_arr, p_arr)
                } else {
                    (p_arr, c_arr)
                };
                if let Some(vals) = self.arrays.get(src_key).cloned() {
                    self.arrays.insert(dst_key.clone(), vals);
                }
            }
            if !self.instances[idx].expr_port_links.is_empty()
                || !self.instances[idx].output_expr_links.is_empty()
            {
                let inst = Arc::clone(&self.instances[idx]);
                let mut locals = std::mem::take(&mut self.comb_locals_scratch);
                locals.clear();
                for (cid, expr) in &inst.expr_port_links {
                    let v = self.eval_expr(&inst.path, &locals, expr);
                    let masked = mask_to_width(v, self.net_widths[cid.0 as usize]);
                    self.netlist.set_active_direct(*cid, masked);
                }
                for (cid, tgt) in &inst.output_expr_links {
                    let v = self.netlist.read_net(*cid);
                    let _ = self.apply_blocking_assign(&inst.path, &locals, tgt, v);
                }
                self.comb_locals_scratch = locals;
            }
        }
    }

    fn evaluate_combinational_pass(&mut self, at_t0: bool) -> Result<bool, SimulatorFatalError> {
        let mut any_changed = false;
        let inst_len = self.instances.len();
        let mut locals = std::mem::take(&mut self.comb_locals_scratch);
        locals.clear();
        for idx in 0..inst_len {
            if self.instances[idx].assign_indices.is_empty()
                && self.instances[idx].comb_indices.is_empty()
            {
                continue;
            }
            let inst = Arc::clone(&self.instances[idx]);
            let procs = Arc::clone(&self.mod_procs_by_idx[inst.mod_idx]);

            for &p_idx in &inst.assign_indices {
                self.total_active_evals += 1;
                self.scheduler
                    .delta_manager
                    .record_active_evaluation(p_idx as u32, idx as u32)?;
                if let ProcProcess::ContinuousAssign { target, expr, line } = &procs[p_idx] {
                    self.record_line_hit_file(inst.file_idx, *line);
                    if let (AssignTarget::Signal(dst), ProcExpr::Ident(src)) = (target, expr) {
                        let dst_full = format!("{}.{dst}", inst.path);
                        let src_full = format!("{}.{src}", inst.path);
                        if self.arrays.contains_key(&dst_full) && self.arrays.contains_key(&src_full)
                        {
                            let src_vals = self.arrays[&src_full].clone();
                            if self.arrays.get(&dst_full) != Some(&src_vals) {
                                self.arrays.insert(dst_full, src_vals);
                                any_changed = true;
                            }
                            continue;
                        }
                    }
                    if self.forced_nets.is_empty()
                        && self.fn_static_overrides_active.load(Ordering::Relaxed) == 0
                    {
                        if let Some(fa) = inst.fast_assigns.get(&p_idx) {
                            if self.exec_fast_assign(fa) {
                                any_changed = true;
                            }
                            continue;
                        }
                    }
                    let v = self.assignment_context_value(&inst.path, &locals, target, expr);
                    if self.apply_blocking_assign(&inst.path, &locals, target, v) {
                        any_changed = true;
                    }
                }
            }
            for &p_idx in &inst.comb_indices {
                self.total_active_evals += 1;
                self.scheduler
                    .delta_manager
                    .record_active_evaluation(p_idx as u32, idx as u32)?;
                if let ProcProcess::AlwaysComb {
                    body, run_at_t0, ..
                } = &procs[p_idx]
                {
                    if at_t0 && !*run_at_t0 {
                        continue;
                    }
                    if self.forced_nets.is_empty()
                        && self.fn_static_overrides_active.load(Ordering::Relaxed) == 0
                    {
                        if let Some(fast_body) = inst.fast_combs.get(&p_idx) {
                            if self.exec_fast_stmts(fast_body) {
                                any_changed = true;
                            }
                            continue;
                        }
                    }
                    locals.clear();
                    if self.exec_stmt_list(&inst.path, &mut locals, body) {
                        any_changed = true;
                    }
                }
            }
        }
        locals.clear();
        self.comb_locals_scratch = locals;
        Ok(any_changed)
    }

    fn detect_edges_and_record_toggles(&mut self, edges: &mut Vec<(usize, EdgeKind)>) {
        let cur = self.netlist.current_values();
        for (idx, (&now, &prev)) in cur.iter().zip(self.prev_values.iter()).enumerate() {
            if idx >= self.id_to_name.len() || idx >= self.net_widths.len() {
                break;
            }
            if now != prev {
                let prev_is_0 = (prev.bval & 1) == 0 && (prev.aval & 1) == 0;
                let prev_is_1 = (prev.bval & 1) == 0 && (prev.aval & 1) == 1;
                let now_is_0 = (now.bval & 1) == 0 && (now.aval & 1) == 0;
                let now_is_1 = (now.bval & 1) == 0 && (now.aval & 1) == 1;
                if (prev_is_0 && !now_is_0) || (!prev_is_1 && now_is_1) {
                    edges.push((idx, EdgeKind::Posedge));
                } else if (prev_is_1 && !now_is_1) || (!prev_is_0 && now_is_0) {
                    edges.push((idx, EdgeKind::Negedge));
                } else {
                    edges.push((idx, EdgeKind::Any));
                }

                // Update UCDB per-bit toggle coverage & raw toggle counter
                let diff = (now.aval ^ prev.aval) | (now.bval ^ prev.bval);
                self.toggle_counts[idx] += diff.count_ones() as u64;
                let width = self.net_widths[idx].min(64);
                let mut changed_bits = (now.aval ^ prev.aval) & width_mask(width);
                if changed_bits != 0 {
                    if let Some(Some(sig_cov)) = self.toggle_points.get_mut(idx) {
                        while changed_bits != 0 {
                            let bit = changed_bits.trailing_zeros() as usize;
                            changed_bits &= changed_bits - 1;
                            let b_prev = ((prev.aval >> bit) & 1) as u8;
                            let b_now = ((now.aval >> bit) & 1) as u8;
                            sig_cov.record_transition(bit, b_prev, b_now);
                        }
                    }
                }
            }
        }
    }

    fn fire_edge_sensitive_ffs(&mut self, edges: &[(usize, EdgeKind)]) {
        if edges.is_empty() {
            return;
        }
        let inst_len = self.instances.len();
        let mut locals = std::mem::take(&mut self.comb_locals_scratch);
        for idx in 0..inst_len {
            if self.instances[idx].ff_indices.is_empty() {
                continue;
            }
            let inst = Arc::clone(&self.instances[idx]);
            let procs = Arc::clone(&self.mod_procs_by_idx[inst.mod_idx]);

            for (sens, p_idx) in &inst.ff_indices {
                let triggered = if let Some(rsens) = inst.resolved_ff_sens.get(p_idx) {
                    rsens.iter().any(|&(nid, kind)| {
                        if let Ok(epos) = edges.binary_search_by_key(&nid, |&(k, _)| k) {
                            let obs_edge = edges[epos].1;
                            match kind {
                                EdgeKind::Any => true,
                                EdgeKind::Edge => {
                                    obs_edge == EdgeKind::Posedge || obs_edge == EdgeKind::Negedge
                                }
                                EdgeKind::Posedge => obs_edge == EdgeKind::Posedge,
                                EdgeKind::Negedge => obs_edge == EdgeKind::Negedge,
                            }
                        } else {
                            false
                        }
                    })
                } else {
                    sens.iter().any(|(sig, kind)| {
                        if let Some(nid) = self.resolve_net_id_scoped(&inst.path, sig) {
                            if let Ok(epos) = edges.binary_search_by_key(&(nid.0 as usize), |&(k, _)| k) {
                                let obs_edge = edges[epos].1;
                                return match kind {
                                    EdgeKind::Any => true,
                                    EdgeKind::Edge => {
                                        obs_edge == EdgeKind::Posedge || obs_edge == EdgeKind::Negedge
                                    }
                                    EdgeKind::Posedge => obs_edge == EdgeKind::Posedge,
                                    EdgeKind::Negedge => obs_edge == EdgeKind::Negedge,
                                };
                            }
                        }
                        false
                    })
                };
                if triggered {
                    if self.forced_nets.is_empty()
                        && self.fn_static_overrides_active.load(Ordering::Relaxed) == 0
                    {
                        if let Some(fast_body) = inst.fast_ffs.get(p_idx) {
                            let _ = self.exec_fast_stmts(fast_body);
                            continue;
                        }
                    }
                    if let ProcProcess::AlwaysFf { body, .. } = &procs[*p_idx] {
                        locals.clear();
                        let _ = self.exec_stmt_list(&inst.path, &mut locals, body);
                    }
                }
            }
        }
        locals.clear();
        self.comb_locals_scratch = locals;
    }

    fn wake_event_waiters(&mut self, edges: &[(usize, EdgeKind)]) -> bool {
        let mut woke_any = false;
        let num_threads = self.threads.len();
        for tid in 0..num_threads {
            if self.threads[tid].terminated {
                continue;
            }
            let Some(ref wait_sens) = self.threads[tid].waiting_event else {
                continue;
            };
            let inst_path = &self.threads[tid].inst_path;
            let matched = wait_sens.iter().any(|(sig, kind)| {
                if let Some(nid) = self.resolve_net_id_scoped(inst_path, sig) {
                    if let Ok(epos) = edges.binary_search_by_key(&(nid.0 as usize), |&(k, _)| k) {
                        let obs = edges[epos].1;
                        return match kind {
                            EdgeKind::Any => true,
                            EdgeKind::Edge => {
                                obs == EdgeKind::Posedge || obs == EdgeKind::Negedge
                            }
                            EdgeKind::Posedge => obs == EdgeKind::Posedge,
                            EdgeKind::Negedge => obs == EdgeKind::Negedge,
                        };
                    }
                }
                false
            });
            if matched {
                self.threads[tid].waiting_event = None;
                woke_any = true;
                self.resume_thread(tid);
            }
        }
        woke_any
    }

    fn disable_fork_children(&mut self, tid: usize) {
        let children = std::mem::take(&mut self.threads[tid].children);
        for ctid in children {
            if ctid < self.threads.len() {
                self.threads[ctid].terminated = true;
                self.threads[ctid].waiting_event = None;
                self.threads[ctid].waiting_fork_join = None;
                self.disable_fork_children(ctid);
            }
        }
    }

    fn notify_fork_parent(&mut self, tid: usize) {
        let Some(ptid) = self.threads[tid].parent_tid else {
            return;
        };
        if ptid >= self.threads.len() || self.threads[ptid].terminated {
            return;
        }
        let Some(rem) = self.threads[ptid].waiting_fork_join else {
            return;
        };
        if rem == usize::MAX {
            let all_done = self.threads[ptid]
                .children
                .iter()
                .all(|&c| c >= self.threads.len() || self.threads[c].terminated);
            if all_done {
                self.threads[ptid].waiting_fork_join = None;
                self.wheel.schedule_event(0, WheelPayload::WakeThread(ptid));
            }
        } else if rem <= 1 {
            self.threads[ptid].waiting_fork_join = None;
            self.wheel.schedule_event(0, WheelPayload::WakeThread(ptid));
        } else {
            self.threads[ptid].waiting_fork_join = Some(rem - 1);
        }
    }

    fn resume_thread(&mut self, tid: usize) {
        if self.threads[tid].terminated || self.threads[tid].waiting_fork_join.is_some() {
            return;
        }
        let inst_path = Arc::clone(&self.threads[tid].inst_path);
        let mod_name = Arc::clone(&self.threads[tid].mod_name);
        let mod_idx = self.threads[tid].mod_idx;
        let file_idx = self.threads[tid].file_idx;
        let scale = self.threads[tid].scale;
        let mut safety_steps = 0usize;
        while !self.finished && !self.threads[tid].terminated && safety_steps < 10_000 {
            safety_steps += 1;
            let seq_step = match self.threads[tid].stack.last_mut() {
                None => {
                    self.threads[tid].terminated = true;
                    self.notify_fork_parent(tid);
                    break;
                }
                Some(ExecFrame::Seq { stmts, pc }) => {
                    if *pc >= stmts.len() {
                        None
                    } else {
                        let idx = *pc;
                        *pc += 1;
                        Some((Arc::clone(stmts), idx))
                    }
                }
                Some(_) => {
                    let frame = self.threads[tid].stack.last().cloned().unwrap();
                    match frame {
                        ExecFrame::Seq { .. } => unreachable!(),
                        ExecFrame::RepeatLoop { remaining, body } => {
                            if remaining == 0 {
                                self.threads[tid].stack.pop();
                            } else {
                                if let Some(ExecFrame::RepeatLoop {
                                    remaining: ref mut r,
                                    ..
                                }) = self.threads[tid].stack.last_mut()
                                {
                                    *r -= 1;
                                }
                                self.threads[tid].stack.push(ExecFrame::Seq {
                                    stmts: body,
                                    pc: 0,
                                });
                            }
                        }
                        ExecFrame::WhileLoop {
                            cond,
                            body,
                            yielded_once,
                        } => {
                            let is_true = self
                                .eval_expr(&inst_path, &self.threads[tid].locals, &cond)
                                .aval
                                & 1
                                != 0;
                            if !is_true || (body.is_empty() && yielded_once) {
                                self.threads[tid].stack.pop();
                            } else {
                                if let Some(ExecFrame::WhileLoop {
                                    yielded_once: ref mut y,
                                    ..
                                }) = self.threads[tid].stack.last_mut()
                                {
                                    *y = true;
                                }
                                self.threads[tid].stack.push(ExecFrame::Seq {
                                    stmts: body,
                                    pc: 0,
                                });
                            }
                        }
                        ExecFrame::ForLoop {
                            var,
                            cond,
                            step,
                            step_expr,
                            body,
                            need_cond,
                            local_var,
                        } => {
                            if !need_cond {
                                if let Some(ref expr) = step_expr {
                                    let next = self.eval_expr(
                                        &inst_path,
                                        &self.threads[tid].locals,
                                        expr,
                                    );
                                    if local_var {
                                        self.threads[tid]
                                            .locals
                                            .insert(var.to_string(), next.aval as i64);
                                    } else if let Some(id) =
                                        self.resolve_net_id_scoped(&inst_path, &var)
                                    {
                                        let width = self.net_widths[id.0 as usize];
                                        self.netlist
                                            .set_active_direct(id, mask_to_width(next, width));
                                    }
                                } else {
                                    let cur_v = if local_var {
                                        *self.threads[tid].locals.get(&*var).unwrap_or(&0)
                                    } else {
                                        self.resolve_net_id_scoped(&inst_path, &var)
                                            .map(|id| self.netlist.read_net(id).aval as i64)
                                            .unwrap_or(0)
                                    };
                                    let next_v = cur_v + step;
                                    if local_var {
                                        self.threads[tid].locals.insert(var.to_string(), next_v);
                                    } else if let Some(id) =
                                        self.resolve_net_id_scoped(&inst_path, &var)
                                    {
                                        let width = self.net_widths[id.0 as usize];
                                        self.netlist.set_active_direct(
                                            id,
                                            mask_to_width(Logic4Val::new(next_v as u64, 0), width),
                                        );
                                    }
                                }
                            }
                            let cond_ok = self
                                .eval_expr(&inst_path, &self.threads[tid].locals, &cond)
                                .aval
                                & 1
                                != 0;
                            if !cond_ok {
                                self.threads[tid].stack.pop();
                            } else {
                                if let Some(ExecFrame::ForLoop {
                                    need_cond: ref mut nc,
                                    ..
                                }) = self.threads[tid].stack.last_mut()
                                {
                                    *nc = false;
                                }
                                self.threads[tid].stack.push(ExecFrame::Seq {
                                    stmts: body,
                                    pc: 0,
                                });
                            }
                        }
                    }
                    continue;
                }
            };

            let Some((stmts, pc)) = seq_step else {
                self.threads[tid].stack.pop();
                continue;
            };
            let stmt = &stmts[pc];
            match stmt {
                ProcStmt::Delay { ticks, line } => {
                    self.record_line_hit_file(file_idx, *line);
                    let d_ps = ticks.saturating_mul(scale);
                    self.wheel.schedule_event(d_ps, WheelPayload::WakeThread(tid));
                    break;
                }
                ProcStmt::DelayPs { delay_ps, line } => {
                    self.record_line_hit_file(file_idx, *line);
                    self.wheel.schedule_event(*delay_ps, WheelPayload::WakeThread(tid));
                    break;
                }
                ProcStmt::WaitEvent { sens, line } => {
                    self.record_line_hit_file(file_idx, *line);
                    self.threads[tid].waiting_event = Some(sens.clone());
                    break;
                }
                ProcStmt::Repeat {
                    count_expr,
                    body,
                    line,
                } => {
                    self.record_line_hit_file(file_idx, *line);
                    let cnt = self
                        .eval_expr(&inst_path, &self.threads[tid].locals, count_expr)
                        .aval as usize;
                    if cnt > 0 {
                        self.threads[tid].stack.push(ExecFrame::RepeatLoop {
                            remaining: cnt,
                            body: Arc::new(body.clone()),
                        });
                    }
                }
                ProcStmt::WhileWait { cond, body, line } => {
                    self.record_line_hit_file(file_idx, *line);
                    self.threads[tid].stack.push(ExecFrame::WhileLoop {
                        cond: Arc::new(cond.clone()),
                        body: Arc::new(body.clone()),
                        yielded_once: false,
                    });
                }
                ProcStmt::ForLoop {
                    init_var,
                    start_expr,
                    cond_expr,
                    step_delta,
                    step_expr,
                    body,
                    line,
                } => {
                    self.record_line_hit_file(file_idx, *line);
                    let start = self
                        .eval_expr(&inst_path, &self.threads[tid].locals, start_expr)
                        .aval as i64;
                    let local_var = self
                        .resolve_net_id_scoped(&inst_path, init_var)
                        .is_none();
                    if local_var {
                        self.threads[tid].locals.insert(init_var.clone(), start);
                    } else if let Some(id) = self.resolve_net_id_scoped(&inst_path, init_var) {
                        let width = self.net_widths[id.0 as usize];
                        self.netlist.set_active_direct(
                            id,
                            mask_to_width(Logic4Val::new(start as u64, 0), width),
                        );
                    }
                    self.threads[tid].stack.push(ExecFrame::ForLoop {
                        var: Arc::from(init_var.as_str()),
                        cond: Arc::new(cond_expr.clone()),
                        step: *step_delta,
                        step_expr: step_expr.as_ref().map(|e| Arc::new(e.clone())),
                        body: Arc::new(body.clone()),
                        need_cond: true,
                        local_var,
                    });
                }
                ProcStmt::Fork {
                    branches,
                    kind,
                    line,
                } => {
                    self.record_line_hit_file(file_idx, *line);
                    if !branches.is_empty() {
                        if self.threads.len() >= 100_000 {
                            self.finished = true;
                            break;
                        }
                        let parent_locals = self.threads[tid].locals.clone();
                        let mut spawned = Vec::with_capacity(branches.len());
                        for br in branches {
                            let ctid = self.threads.len();
                            self.threads.push(ThreadState {
                                inst_path: Arc::clone(&inst_path),
                                mod_name: Arc::clone(&mod_name),
                                mod_idx,
                                file_idx,
                                scale,
                                locals: parent_locals.clone(),
                                stack: vec![ExecFrame::Seq {
                                    stmts: Arc::new(br.clone()),
                                    pc: 0,
                                }],
                                waiting_event: None,
                                terminated: false,
                                parent_tid: Some(tid),
                                children: Vec::new(),
                                waiting_fork_join: None,
                            });
                            spawned.push(ctid);
                            self.wheel.schedule_event(0, WheelPayload::WakeThread(ctid));
                        }
                        self.threads[tid].children.extend(spawned);
                        match kind {
                            ForkJoinKind::JoinNone => {}
                            ForkJoinKind::JoinAny => {
                                self.threads[tid].waiting_fork_join = Some(1);
                                break;
                            }
                            ForkJoinKind::Join => {
                                self.threads[tid].waiting_fork_join = Some(branches.len());
                                break;
                            }
                        }
                    }
                }
                ProcStmt::WaitFork { line } => {
                    self.record_line_hit_file(file_idx, *line);
                    let any_alive = self.threads[tid]
                        .children
                        .iter()
                        .any(|&c| c < self.threads.len() && !self.threads[c].terminated);
                    if any_alive {
                        self.threads[tid].waiting_fork_join = Some(usize::MAX);
                        break;
                    }
                }
                ProcStmt::DisableFork { line } => {
                    self.record_line_hit_file(file_idx, *line);
                    self.disable_fork_children(tid);
                }
                ProcStmt::CallTask { name, args, line }
                    if args.is_empty()
                        && self
                            .system
                            .modules
                            .get(mod_name.as_ref())
                            .and_then(|m| m.callables.get(name))
                            .is_some_and(|cd| {
                                !cd.is_function && cd.args.is_empty() && cd.local_vars.is_empty()
                            }) =>
                {
                    self.record_line_hit_file(file_idx, *line);
                    let body = self
                        .system
                        .modules
                        .get(mod_name.as_ref())
                        .and_then(|m| m.callables.get(name))
                        .map(|cd| Arc::new(cd.body.clone()))
                        .unwrap();
                    self.threads[tid].stack.push(ExecFrame::Seq { stmts: body, pc: 0 });
                }
                other => {
                    let mut locals = std::mem::take(&mut self.threads[tid].locals);
                    let _ = self.exec_single_stmt(&inst_path, &mut locals, other);
                    self.threads[tid].locals = locals;
                }
            }
        }
    }

    fn exec_stmt_list(
        &mut self,
        inst_path: &str,
        locals: &mut HashMap<String, i64>,
        stmts: &[ProcStmt],
    ) -> bool {
        let mut changed = false;
        for s in stmts {
            if self.finished
                || self.call_frames.last().map(|f| f.returned).unwrap_or(false)
            {
                break;
            }
            if self.exec_single_stmt(inst_path, locals, s) {
                changed = true;
            }
        }
        changed
    }

    fn exec_single_stmt(
        &mut self,
        inst_path: &str,
        locals: &mut HashMap<String, i64>,
        stmt: &ProcStmt,
    ) -> bool {
        match stmt {
            ProcStmt::BlockingAssign { target, expr, line } => {
                self.record_line_hit_inst(inst_path, *line);
                if !target_has_incdec(target) {
                    if let Some(popped) = self.queue_pop_expr(inst_path, locals, expr) {
                        return self.exec_blocking_assign(inst_path, locals, target, &popped);
                    }
                    if expr_has_incdec(expr) {
                        let tw = self.target_bit_width(inst_path, locals, target);
                        let tr = self.target_is_real(inst_path, locals, target);
                        let v = if tr {
                            Logic4Val::from_u64(self.eval_real(inst_path, locals, expr).to_bits())
                        } else if self.is_real_expr(inst_path, locals, expr) {
                            let rounded =
                                self.eval_real(inst_path, locals, expr).round() as i64 as u64;
                            Logic4Val::from_u64(rounded)
                        } else {
                            let val = self.eval_expr_mut(inst_path, locals, expr);
                            let sw = self.expr_bit_width(inst_path, locals, expr).clamp(1, 64);
                            let ss = self.expr_is_signed(inst_path, locals, expr);
                            Self::cast_logic_val(val, sw, false, ss, tw, false, false)
                        };
                        return self.apply_blocking_assign(inst_path, locals, target, v);
                    }
                }
                let changed = if let Some(popped) = self.queue_pop_expr(inst_path, locals, expr) {
                    self.exec_blocking_assign(inst_path, locals, target, &popped)
                } else {
                    self.exec_blocking_assign(inst_path, locals, target, expr)
                };
                // `x[i++] = ...` / `x[i++] += ...`: the index yields the old
                // value, then `i` is updated once for the whole statement.
                self.apply_index_incdecs(inst_path, locals, target, expr);
                return changed;
            }
            ProcStmt::NonBlockingAssign { target, expr, line } => {
                self.record_line_hit_inst(inst_path, *line);
                if self
                    .try_write_wide_target(inst_path, locals, target, expr, true)
                    .is_some()
                {
                    return false;
                }
                let v = self.assignment_context_value(inst_path, locals, target, expr);
                self.apply_nba_assign(inst_path, locals, target, v);
                false
            }
            ProcStmt::IfElse {
                branch_id,
                cond,
                then_body,
                else_body,
                line,
            } => {
                self.record_line_hit_inst(inst_path, *line);
                let cv = self.eval_expr_mut(inst_path, locals, cond);
                let take_then = cv.bval == 0 && cv.aval != 0;
                self.record_branch_hit_inst(inst_path, *branch_id, if take_then { 0 } else { 1 });
                if take_then {
                    self.exec_stmt_list(inst_path, locals, then_body)
                } else {
                    self.exec_stmt_list(inst_path, locals, else_body)
                }
            }
            ProcStmt::Case {
                branch_id,
                kind,
                expr,
                arms,
                line,
            } => {
                self.record_line_hit_inst(inst_path, *line);
                let key = self.eval_expr(inst_path, locals, expr);
                let w = self.expr_bit_width(inst_path, locals, expr);
                for (arm_idx, (pat_opt, body)) in arms.iter().enumerate() {
                    let matched = match pat_opt {
                        Some(pat) => {
                            let pv = self.eval_expr(inst_path, locals, pat);
                            logic4_case_match(*kind, key, pv, w)
                        }
                        None => true,
                    };
                    if matched {
                        self.record_branch_hit_inst(inst_path, *branch_id, arm_idx);
                        return self.exec_stmt_list(inst_path, locals, body);
                    }
                }
                false
            }
            ProcStmt::ForLoop {
                init_var,
                start_expr,
                cond_expr,
                step_delta,
                step_expr,
                body,
                line,
            } => {
                self.record_line_hit_inst(inst_path, *line);
                let start_v = self.eval_expr(inst_path, locals, start_expr).aval as i64;
                let saved = locals.insert(init_var.clone(), start_v);
                let mut ch = false;
                for _ in 0..1_048_576usize {
                    let cv = self.eval_expr_mut(inst_path, locals, cond_expr);
                    if cv.bval != 0 || cv.aval == 0 {
                        break;
                    }
                    if self.exec_stmt_list(inst_path, locals, body) {
                        ch = true;
                    }
                    if self.call_frames.last().map(|f| f.returned).unwrap_or(false) || self.finished {
                        break;
                    }
                    let next = if let Some(expr) = step_expr {
                        self.eval_expr(inst_path, locals, expr).aval as i64
                    } else {
                        locals.get(init_var).copied().unwrap_or(0) + *step_delta
                    };
                    locals.insert(init_var.clone(), next);
                }
                if let Some(old) = saved {
                    locals.insert(init_var.clone(), old);
                } else {
                    locals.remove(init_var);
                }
                ch
            }
            ProcStmt::WhileWait { cond, body, line } => {
                self.record_line_hit_inst(inst_path, *line);
                let mut ch = false;
                for _ in 0..10_000usize {
                    let cv = self.eval_expr_mut(inst_path, locals, cond);
                    if cv.bval != 0 || cv.aval == 0 {
                        break;
                    }
                    if self.exec_stmt_list(inst_path, locals, body) {
                        ch = true;
                    }
                    if self.call_frames.last().map(|f| f.returned).unwrap_or(false) || self.finished {
                        break;
                    }
                }
                ch
            }
            ProcStmt::Repeat {
                count_expr,
                body,
                line,
            } => {
                self.record_line_hit_inst(inst_path, *line);
                let n = self.eval_expr(inst_path, locals, count_expr).aval.min(10_000);
                let mut ch = false;
                for _ in 0..n {
                    if self.exec_stmt_list(inst_path, locals, body) {
                        ch = true;
                    }
                }
                ch
            }
            ProcStmt::Display { fmt, args, line } => {
                self.record_line_hit_inst(inst_path, *line);
                let args = self.resolve_queue_pops(inst_path, locals, args);
                let rendered = self.format_display(inst_path, locals, fmt, &args);
                self.display_logs.push(rendered);
                false
            }
            ProcStmt::Finish { line } => {
                self.record_line_hit_inst(inst_path, *line);
                self.finished = true;
                false
            }
            ProcStmt::Fatal {
                stop_sim,
                fail_sim,
                fmt,
                args,
                line,
            } => {
                self.record_line_hit_inst(inst_path, *line);
                let args = self.resolve_queue_pops(inst_path, locals, args);
                let rendered = self.format_display(inst_path, locals, fmt, &args);
                if *fail_sim {
                    self.tb_failed = true;
                    self.display_logs.push(format!("[ERROR] {rendered}"));
                } else {
                    self.display_logs.push(rendered);
                }
                if *stop_sim {
                    self.finished = true;
                }
                false
            }
            ProcStmt::Return(opt_expr) => {
                let rv = opt_expr
                    .as_ref()
                    .map(|e| self.eval_expr(inst_path, locals, e))
                    .unwrap_or(Logic4Val::ZERO);
                if let Some(frame) = self.call_frames.last_mut() {
                    frame.ret_val = rv;
                    frame.returned = true;
                }
                false
            }
            ProcStmt::CallTask { name, args, line } => {
                self.record_line_hit_inst(inst_path, *line);
                self.exec_callable_task(inst_path, locals, name, args)
            }
            ProcStmt::ArrayDelete { name, line } => {
                self.record_line_hit_inst(inst_path, *line);
                let full = format!("{inst_path}.{name}");
                if let Some(elements) = self.arrays.get_mut(&full) {
                    elements.clear();
                }
                if let Some(map) = self.string_arrays.get_mut(&full) {
                    map.clear();
                }
                false
            }
            ProcStmt::TriggerEvent { name, line } => {
                self.record_line_hit_inst(inst_path, *line);
                if let Some(id) = self.resolve_net_id_scoped(inst_path, name) {
                    let cur = self.netlist.read_net(id);
                    let toggled = Logic4Val::scalar_bool(cur.aval == 0);
                    self.netlist.set_active_direct(id, toggled)
                } else {
                    false
                }
            }
            ProcStmt::DumpFile { path, line } => {
                self.record_line_hit_inst(inst_path, *line);
                self.vcd_dump_file = Some(path.clone());
                false
            }
            ProcStmt::DumpVars { line, .. } => {
                self.record_line_hit_inst(inst_path, *line);
                false
            }
            ProcStmt::SdfAnnotate { line, .. } => {
                self.record_line_hit_inst(inst_path, *line);
                false
            }
            ProcStmt::ForceAssign { target, expr, line } => {
                self.record_line_hit_inst(inst_path, *line);
                let v = self.assignment_context_value(inst_path, locals, target, expr);
                self.in_force = true;
                self.apply_blocking_assign(inst_path, locals, target, v);
                self.in_force = false;
                if let Some(changed) = self.try_write_wide_target(inst_path, locals, target, expr, false) {
            return changed;
        }
        if let AssignTarget::Signal(name) = target {
                    if let Some(id) = self.resolve_net_id_scoped(inst_path, name) {
                        self.forced_nets.insert(id.0);
                    }
                }
                false
            }
            ProcStmt::Release { name, line } => {
                self.record_line_hit_inst(inst_path, *line);
                if let Some(id) = self.resolve_net_id_scoped(inst_path, name) {
                    self.forced_nets.remove(&id.0);
                }
                false
            }
            _ => false,
        }
    }

    /// Resolve queue pops appearing in a display/fatal argument list.
    fn resolve_queue_pops(
        &mut self,
        inst_path: &str,
        locals: &HashMap<String, i64>,
        args: &[ProcExpr],
    ) -> Vec<ProcExpr> {
        let mut out = Vec::with_capacity(args.len());
        for a in args {
            out.push(
                self.queue_pop_expr(inst_path, locals, a)
                    .unwrap_or_else(|| a.clone()),
            );
        }
        out
    }

    /// If `expr` is a queue `pop_front()`/`pop_back()` call, perform the pop
    /// and return an expression for its value.
    fn queue_pop_expr(
        &mut self,
        inst_path: &str,
        locals: &HashMap<String, i64>,
        expr: &ProcExpr,
    ) -> Option<ProcExpr> {
        let ProcExpr::Call { name, .. } = expr else {
            return None;
        };
        let array_name = name
            .strip_suffix(".pop_front")
            .or_else(|| name.strip_suffix(".pop_back"))?;
        let front = name.ends_with(".pop_front");
        let full = format!("{inst_path}.{array_name}");
        if let Some(map) = self.string_arrays.get_mut(&full) {
            let key = if front {
                map.keys().min().copied()
            } else {
                map.keys().max().copied()
            };
            let val = key.and_then(|k| map.remove(&k)).unwrap_or_default();
            if front {
                let shifted: HashMap<usize, String> = map
                    .drain()
                    .map(|(k, v)| (k.saturating_sub(1), v))
                    .collect();
                *map = shifted;
            }
            let new_len = map.len();
            if let Some(elems) = self.arrays.get_mut(&full) {
                elems.resize(new_len, Logic4Val::ZERO);
            }
            return Some(ProcExpr::StrLiteral(val));
        }
        if let Some(elements) = self.arrays.get_mut(&full) {
            let is_real = self.array_meta.get(&full).is_some_and(|m| m.is_real);
            let empty_val = if is_real {
                Logic4Val::ZERO
            } else {
                Logic4Val::X
            };
            let v = if front {
                if elements.is_empty() {
                    empty_val
                } else {
                    elements.remove(0)
                }
            } else {
                elements.pop().unwrap_or(empty_val)
            };
            if is_real {
                return Some(ProcExpr::RealLiteral(f64::from_bits(v.aval)));
            }
            return Some(ProcExpr::Literal {
                aval: v.aval,
                bval: v.bval,
                width: 64,
                is_unsized_fill: false,
                is_signed: false,
            });
        }
        None
    }

    /// Execute a blocking assignment statement, handling the string-specific
    /// targets and `j = i++` write-back. Kept separate so the caller can apply
    /// index increment side effects afterwards.
    fn exec_blocking_assign(
        &mut self,
        inst_path: &str,
        locals: &mut HashMap<String, i64>,
        target: &AssignTarget,
        expr: &ProcExpr,
    ) -> bool {
        if let ProcExpr::NewObj {
            class_type,
            args,
            copy_of,
        } = expr
        {
            let inferred = class_type.clone().or_else(|| {
                Self::target_base_name(target)
                    .and_then(|n| self.resolve_var_class_type(inst_path, locals, n))
            });
            let handle = self.eval_new_object(
                inst_path,
                locals,
                inferred.as_deref(),
                args,
                copy_of.as_deref(),
            );
            return self.apply_blocking_assign(
                inst_path,
                locals,
                target,
                Logic4Val::from_u64(handle),
            );
        }
        if let Some(changed) = self.try_write_wide_target(inst_path, locals, target, expr, false) {
            return changed;
        }
        if let AssignTarget::Signal(name) = target {
            if !self.string_nets.is_empty() {
                let key = format!("{inst_path}.{name}");
                if self.string_nets.contains(&key) {
                    let s = self.eval_string(inst_path, locals, expr);
                    self.string_vars.insert(key, s);
                    return false;
                }
            }
            if self.has_classes && self.read_class_string(inst_path, locals, name).is_some() {
                let s = self.eval_string(inst_path, locals, expr);
                let _ = self.write_class_string(inst_path, locals, name, s);
                return false;
            }
        }
        // `str[i] = byte` mutates one character of a string.
        if let AssignTarget::BitSelect { name, index } = target {
            if !self.string_vars.is_empty() {
                let key = format!("{inst_path}.{name}");
                if let Some(cur) = self.string_vars.get(&key).cloned() {
                    let idx = self.eval_expr(inst_path, locals, index).aval as usize;
                    let byte = self.eval_expr(inst_path, locals, expr).aval as u8;
                    let mut bytes = cur.into_bytes();
                    if idx < bytes.len() {
                        bytes[idx] = byte;
                    }
                    let updated = String::from_utf8_lossy(&bytes).into_owned();
                    self.string_vars.insert(key, updated);
                    return false;
                }
            }
        }
        // `arr[i] = "text"` stores a string element.
        if let AssignTarget::ArrayIndex { name, index, .. } = target {
            if !self.string_arrays.is_empty() || self.is_string_expr(inst_path, locals, expr) {
                let key = format!("{inst_path}.{name}");
                if self.string_arrays.contains_key(&key) || self.is_string_expr(inst_path, locals, expr) {
                    let iv = self.eval_expr(inst_path, locals, index);
                    if iv.bval != 0 {
                        return false;
                    }
                    let idx_i = if self.expr_is_signed(inst_path, locals, index) {
                        sign_extend_i64(iv.aval, self.expr_bit_width(inst_path, locals, index))
                    } else {
                        iv.aval as i64
                    };
                    if idx_i < 0 {
                        return false;
                    }
                    let idx = idx_i as usize;
                    let s = self.eval_string(inst_path, locals, expr);
                    let max_len = self.array_meta.get(&key).and_then(|m| m.max_len);
                    let is_queue = self.array_meta.get(&key).is_some_and(|m| m.is_queue);
                    if let Some(elems) = self.arrays.get_mut(&key) {
                        if idx < elems.len() {
                            self.string_arrays.entry(key).or_default().insert(idx, s);
                        } else if is_queue && idx == elems.len() && !max_len.is_some_and(|ml| idx >= ml) {
                            elems.push(Logic4Val::ZERO);
                            self.string_arrays.entry(key).or_default().insert(idx, s);
                        }
                    } else {
                        self.string_arrays.entry(key).or_default().insert(idx, s);
                    }
                    return false;
                }
            }
        }
        if self.assign_dynamic_array(inst_path, locals, target, expr) {
            return false;
        }
        let v = self.assignment_context_value(inst_path, locals, target, expr);
        // `j = i++` also updates `i`; the value is captured first so the
        // postfix form yields the original value.
        if let ProcExpr::IncDec { name, delta, .. } = expr {
            let cur = self.eval_ident(inst_path, locals, name);
            if cur.bval == 0 {
                let updated = Logic4Val::from_u64((cur.aval as i64).wrapping_add(*delta) as u64);
                self.apply_blocking_assign(
                    inst_path,
                    locals,
                    &AssignTarget::Signal(name.clone()),
                    updated,
                );
            }
        }
        self.apply_blocking_assign(inst_path, locals, target, v)
    }

    /// Apply the write-back of `x++`/`--x` nodes appearing in an assignment
    /// target index or (for compound assignments) in the right-hand side.
    /// Duplicates are collapsed so `x[i++] += 2` only increments `i` once.
    fn apply_index_incdecs(
        &mut self,
        inst_path: &str,
        locals: &mut HashMap<String, i64>,
        target: &AssignTarget,
        expr: &ProcExpr,
    ) {
        if !target_has_incdec(target)
            && (matches!(expr, ProcExpr::IncDec { .. }) || !expr_has_incdec(expr))
        {
            return;
        }
        let mut incs: Vec<(String, i64)> = Vec::new();
        collect_target_incdecs(target, &mut incs);
        // A top-level `j = i++` was already handled by `exec_blocking_assign`.
        if !matches!(expr, ProcExpr::IncDec { .. }) {
            collect_expr_incdecs(expr, &mut incs);
        }
        let mut seen: Vec<(String, i64)> = Vec::new();
        for (name, delta) in incs {
            if seen.iter().any(|(n, d)| *n == name && *d == delta) {
                continue;
            }
            seen.push((name.clone(), delta));
            let cur = self.eval_ident(inst_path, locals, &name);
            if cur.bval == 0 {
                let updated = Logic4Val::from_u64((cur.aval as i64).wrapping_add(delta) as u64);
                self.apply_blocking_assign(
                    inst_path,
                    locals,
                    &AssignTarget::Signal(name.clone()),
                    updated,
                );
            }
        }
    }

    fn apply_blocking_assign(
        &mut self,
        inst_path: &str,
        locals: &HashMap<String, i64>,
        target: &AssignTarget,
        val: Logic4Val,
    ) -> bool {
        match target {
            AssignTarget::Signal(name) => {
                if !self.call_frames.is_empty() {
                    if let Some(frame) = self.call_frames.last_mut() {
                        if let Some((slot, w, _)) = frame.vars.get_mut(name) {
                            *slot = mask_to_width(val, *w);
                            return false;
                        }
                    }
                }
                if self.has_classes && self.write_class_field(inst_path, locals, name, val) {
                    return false;
                }
                if let Some(id) = self.resolve_net_id_scoped(inst_path, name) {
                    if !self.in_force && !self.forced_nets.is_empty() && self.forced_nets.contains(&id.0) {
                        return false;
                    }
                    let masked = mask_to_width(val, self.net_widths[id.0 as usize]);
                    let masked = if self
                        .net_two_state
                        .get(id.0 as usize)
                        .copied()
                        .unwrap_or(false)
                    {
                        Logic4Val::new(masked.aval & !masked.bval, 0)
                    } else {
                        masked
                    };
                    if self.fn_static_overrides_active.load(Ordering::Relaxed) > 0 {
                        if let Ok(mut map) = self.fn_static_overrides.lock() {
                            if map.remove(&id.0).is_some() {
                                self.fn_static_overrides_active
                                    .store(map.len(), Ordering::Relaxed);
                            }
                        }
                    }
                    self.netlist.set_active_direct(id, masked)
                } else {
                    false
                }
            }
            AssignTarget::BitSelect { name, index } => {
                let raw_bit = self.eval_expr(inst_path, locals, index).aval as u32;
                let bit = if matches!(&**index, ProcExpr::Literal { is_unsized_fill: true, .. }) {
                    raw_bit & 1
                } else {
                    raw_bit
                };
                if bit >= 64 {
                    return false;
                }
                let mask = 1u64 << bit;
                if let Some(frame) = self.call_frames.last_mut() {
                    if let Some((cur, _, _)) = frame.vars.get_mut(name) {
                        let new_a = if (val.aval & 1) != 0 { cur.aval | mask } else { cur.aval & !mask };
                        let new_b = if (val.bval & 1) != 0 { cur.bval | mask } else { cur.bval & !mask };
                        *cur = Logic4Val::new(new_a, new_b);
                        return false;
                    }
                }
                if let Some(id) = self.resolve_net_id_scoped(inst_path, name) {
                    let cur = self.netlist.read_net(id);
                    let new_a = if (val.aval & 1) != 0 {
                        cur.aval | mask
                    } else {
                        cur.aval & !mask
                    };
                    let new_b = if (val.bval & 1) != 0 {
                        cur.bval | mask
                    } else {
                        cur.bval & !mask
                    };
                    self.netlist.set_active_direct(id, Logic4Val::new(new_a, new_b))
                } else {
                    false
                }
            }
            AssignTarget::PartSelect { name, msb, lsb } => {
                let lo = (*lsb).min(*msb);
                let width = ((*msb).abs_diff(*lsb) + 1).min(64) as u32;
                let slice_mask = if lo >= 64 { 0 } else { width_mask(width).checked_shl(lo as u32).unwrap_or(0) };
                let sh_a = if lo >= 64 { 0 } else { val.aval << (lo as u32) };
                let sh_b = if lo >= 64 { 0 } else { val.bval << (lo as u32) };
                if let Some(frame) = self.call_frames.last_mut() {
                    if let Some((cur, _, _)) = frame.vars.get_mut(name) {
                        let new_a = (cur.aval & !slice_mask) | (sh_a & slice_mask);
                        let new_b = (cur.bval & !slice_mask) | (sh_b & slice_mask);
                        *cur = Logic4Val::new(new_a, new_b);
                        return false;
                    }
                }
                if let Some(id) = self.resolve_net_id_scoped(inst_path, name) {
                    let cur = self.netlist.read_net(id);
                    let new_a = (cur.aval & !slice_mask) | (sh_a & slice_mask);
                    let new_b = (cur.bval & !slice_mask) | (sh_b & slice_mask);
                    let nw = self.net_widths[id.0 as usize];
                    self.netlist.set_active_direct(
                        id,
                        mask_to_width(Logic4Val::new(new_a, new_b), nw),
                    )
                } else {
                    false
                }
            }
            AssignTarget::IndexedPartSelect {
                name,
                base,
                width,
                ascending,
            } => {
                let b = self.eval_expr(inst_path, locals, base).aval as i64;
                let w = self.eval_expr(inst_path, locals, width).aval.clamp(1, 64) as u32;
                let lo_i = if *ascending { b } else { b - (w as i64) + 1 };
                if lo_i < 0 || lo_i >= 64 {
                    return false;
                }
                let lo = lo_i as u32;
                let slice_mask = width_mask(w).checked_shl(lo).unwrap_or(0);
                if let Some(id) = self.resolve_net_id_scoped(inst_path, name) {
                    let cur = self.netlist.read_net(id);
                    let new_a = (cur.aval & !slice_mask) | ((val.aval << lo) & slice_mask);
                    let new_b = (cur.bval & !slice_mask) | ((val.bval << lo) & slice_mask);
                    let nw = self.net_widths[id.0 as usize];
                    self.netlist.set_active_direct(
                        id,
                        mask_to_width(Logic4Val::new(new_a, new_b), nw),
                    )
                } else {
                    false
                }
            }
            AssignTarget::ArrayIndex {
                name,
                index,
                index2,
            } => self.write_array_element(inst_path, locals, name, index, index2.as_deref(), val),
            AssignTarget::Concat(parts) => {
                let mut offset = 0u32;
                let mut any = false;
                for sub in parts.iter().rev() {
                    let w = self.target_bit_width(inst_path, locals, sub);
                    let slice = if offset >= 64 {
                        Logic4Val::ZERO
                    } else {
                        let m = width_mask(w);
                        Logic4Val::new((val.aval >> offset) & m, (val.bval >> offset) & m)
                    };
                    if self.apply_blocking_assign(inst_path, locals, sub, slice) {
                        any = true;
                    }
                    offset = offset.saturating_add(w);
                }
                any
            }
        }
    }

    fn apply_nba_assign(
        &mut self,
        inst_path: &str,
        locals: &HashMap<String, i64>,
        target: &AssignTarget,
        val: Logic4Val,
    ) {
        match target {
            AssignTarget::Signal(name) => {
                if let Some(id) = self.resolve_net_id_scoped(inst_path, name) {
                    let masked = mask_to_width(val, self.net_widths[id.0 as usize]);
                    let masked = if self
                        .net_two_state
                        .get(id.0 as usize)
                        .copied()
                        .unwrap_or(false)
                    {
                        Logic4Val::new(masked.aval & !masked.bval, 0)
                    } else {
                        masked
                    };
                    self.netlist.stage_nba_update(id, masked);
                }
            }
            AssignTarget::ArrayIndex {
                name,
                index,
                index2,
            } => {
                let _ = self.write_array_element(
                    inst_path,
                    locals,
                    name,
                    index,
                    index2.as_deref(),
                    val,
                );
            }
            AssignTarget::Concat(parts) => {
                let mut offset = 0u32;
                for sub in parts.iter().rev() {
                    let w = self.target_bit_width(inst_path, locals, sub);
                    let slice = if offset >= 64 {
                        Logic4Val::ZERO
                    } else {
                        let m = width_mask(w);
                        Logic4Val::new((val.aval >> offset) & m, (val.bval >> offset) & m)
                    };
                    self.apply_nba_assign(inst_path, locals, sub, slice);
                    offset = offset.saturating_add(w);
                }
            }
            _ => {
                let _ = self.apply_blocking_assign(inst_path, locals, target, val);
            }
        }
    }

    fn val_logical_truth(v: Logic4Val, w: u32) -> Option<bool> {
        let m = width_mask(w.clamp(1, 64));
        let va = v.aval & m;
        let vb = v.bval & m;
        if (va & !vb) != 0 {
            Some(true)
        } else if vb == 0 && va == 0 {
            Some(false)
        } else {
            None
        }
    }

    fn eval_logical_truth(
        &self,
        inst_path: &str,
        locals: &HashMap<String, i64>,
        expr: &ProcExpr,
    ) -> Option<bool> {
        if self.is_real_expr(inst_path, locals, expr) {
            return Some(self.eval_real(inst_path, locals, expr) != 0.0);
        }
        let v = self.eval_expr(inst_path, locals, expr);
        let w = self.expr_bit_width(inst_path, locals, expr);
        Self::val_logical_truth(v, w)
    }

    fn eval_logical_truth_mut(
        &mut self,
        inst_path: &str,
        locals: &mut HashMap<String, i64>,
        expr: &ProcExpr,
    ) -> Option<bool> {
        if self.is_real_expr(inst_path, locals, expr) {
            return Some(self.eval_real(inst_path, locals, expr) != 0.0);
        }
        let v = self.eval_expr_mut(inst_path, locals, expr);
        let w = self.expr_bit_width(inst_path, locals, expr);
        Self::val_logical_truth(v, w)
    }

    fn eval_logical_binary(
        &self,
        op: BinaryOp,
        inst_path: &str,
        locals: &HashMap<String, i64>,
        lhs: &ProcExpr,
        rhs: &ProcExpr,
    ) -> Logic4Val {
        match op {
            BinaryOp::LogAnd => {
                let lt = self.eval_logical_truth(inst_path, locals, lhs);
                if lt == Some(false) {
                    return Logic4Val::SCALAR_0;
                }
                let rt = self.eval_logical_truth(inst_path, locals, rhs);
                match (lt, rt) {
                    (Some(true), Some(true)) => Logic4Val::SCALAR_1,
                    (_, Some(false)) => Logic4Val::SCALAR_0,
                    _ => Logic4Val::SCALAR_X,
                }
            }
            BinaryOp::LogOr => {
                let lt = self.eval_logical_truth(inst_path, locals, lhs);
                if lt == Some(true) {
                    return Logic4Val::SCALAR_1;
                }
                let rt = self.eval_logical_truth(inst_path, locals, rhs);
                match (lt, rt) {
                    (Some(false), Some(false)) => Logic4Val::SCALAR_0,
                    (_, Some(true)) => Logic4Val::SCALAR_1,
                    _ => Logic4Val::SCALAR_X,
                }
            }
            BinaryOp::Equiv => {
                let lt = self.eval_logical_truth(inst_path, locals, lhs);
                let rt = self.eval_logical_truth(inst_path, locals, rhs);
                match (lt, rt) {
                    (Some(lb), Some(rb)) => Logic4Val::scalar_bool(lb == rb),
                    _ => Logic4Val::SCALAR_X,
                }
            }
            _ => unreachable!(),
        }
    }

    fn eval_expr_mut(
        &mut self,
        inst_path: &str,
        locals: &mut HashMap<String, i64>,
        expr: &ProcExpr,
    ) -> Logic4Val {
        if !expr_has_incdec(expr) {
            return self.eval_expr(inst_path, locals, expr);
        }
        match expr {
            ProcExpr::IncDec { name, delta, prefix } => {
                let cur = self.eval_ident(inst_path, locals, name);
                if cur.bval != 0 {
                    Logic4Val::X
                } else {
                    let next_i = (cur.aval as i64).wrapping_add(*delta);
                    let updated = Logic4Val::from_u64(next_i as u64);
                    if let Some(slot) = locals.get_mut(name) {
                        *slot = next_i;
                    } else {
                        let _ = self.apply_blocking_assign(
                            inst_path,
                            locals,
                            &AssignTarget::Signal(name.clone()),
                            updated,
                        );
                    }
                    if *prefix { updated } else { cur }
                }
            }
            ProcExpr::Binary { op, lhs, rhs }
                if matches!(op, BinaryOp::LogAnd | BinaryOp::LogOr | BinaryOp::Equiv) =>
            {
                match op {
                    BinaryOp::LogAnd => {
                        let lt = self.eval_logical_truth_mut(inst_path, locals, lhs);
                        if lt == Some(false) {
                            return Logic4Val::SCALAR_0;
                        }
                        let rt = self.eval_logical_truth_mut(inst_path, locals, rhs);
                        match (lt, rt) {
                            (Some(true), Some(true)) => Logic4Val::SCALAR_1,
                            (_, Some(false)) => Logic4Val::SCALAR_0,
                            _ => Logic4Val::SCALAR_X,
                        }
                    }
                    BinaryOp::LogOr => {
                        let lt = self.eval_logical_truth_mut(inst_path, locals, lhs);
                        if lt == Some(true) {
                            return Logic4Val::SCALAR_1;
                        }
                        let rt = self.eval_logical_truth_mut(inst_path, locals, rhs);
                        match (lt, rt) {
                            (Some(false), Some(false)) => Logic4Val::SCALAR_0,
                            (_, Some(true)) => Logic4Val::SCALAR_1,
                            _ => Logic4Val::SCALAR_X,
                        }
                    }
                    BinaryOp::Equiv => {
                        let lt = self.eval_logical_truth_mut(inst_path, locals, lhs);
                        let rt = self.eval_logical_truth_mut(inst_path, locals, rhs);
                        match (lt, rt) {
                            (Some(lb), Some(rb)) => Logic4Val::scalar_bool(lb == rb),
                            _ => Logic4Val::SCALAR_X,
                        }
                    }
                    _ => unreachable!(),
                }
            }
            ProcExpr::Binary { op, lhs, rhs } => {
                let lv = self.eval_expr_mut(inst_path, locals, lhs);
                let rv = self.eval_expr_mut(inst_path, locals, rhs);
                let wl = self.expr_bit_width(inst_path, locals, lhs);
                let wr = self.expr_bit_width(inst_path, locals, rhs);
                let sl = self.expr_is_signed(inst_path, locals, lhs);
                let sr = self.expr_is_signed(inst_path, locals, rhs);
                let synth = ProcExpr::Binary {
                    op: *op,
                    lhs: Box::new(ProcExpr::Literal {
                        aval: lv.aval,
                        bval: lv.bval,
                        width: wl,
                        is_unsized_fill: false,
                        is_signed: sl,
                    }),
                    rhs: Box::new(ProcExpr::Literal {
                        aval: rv.aval,
                        bval: rv.bval,
                        width: wr,
                        is_unsized_fill: false,
                        is_signed: sr,
                    }),
                };
                self.eval_expr(inst_path, locals, &synth)
            }
            ProcExpr::Unary { op, expr: inner } => {
                let iv = self.eval_expr_mut(inst_path, locals, inner);
                let wi = self.expr_bit_width(inst_path, locals, inner);
                let si = self.expr_is_signed(inst_path, locals, inner);
                let synth = ProcExpr::Unary {
                    op: *op,
                    expr: Box::new(ProcExpr::Literal {
                        aval: iv.aval,
                        bval: iv.bval,
                        width: wi,
                        is_unsized_fill: false,
                        is_signed: si,
                    }),
                };
                self.eval_expr(inst_path, locals, &synth)
            }
            ProcExpr::Ternary {
                cond,
                then_expr,
                else_expr,
            } => {
                let cv = self.eval_expr_mut(inst_path, locals, cond);
                if cv.bval == 0 && cv.aval != 0 {
                    self.eval_expr_mut(inst_path, locals, then_expr)
                } else {
                    self.eval_expr_mut(inst_path, locals, else_expr)
                }
            }
            _ => self.eval_expr(inst_path, locals, expr),
        }
    }

    fn eval_expr(
        &self,
        inst_path: &str,
        locals: &HashMap<String, i64>,
        expr: &ProcExpr,
    ) -> Logic4Val {
        match expr {
            ProcExpr::Literal {
                aval,
                bval,
                width,
                is_unsized_fill,
                ..
            } => {
                if *is_unsized_fill {
                    Logic4Val::new(*aval, *bval)
                } else {
                    mask_to_width(Logic4Val::new(*aval, *bval), *width)
                }
            }
            ProcExpr::WideLiteral { words, .. } => words
                .first()
                .map(|&(a, b)| Logic4Val::new(a, b))
                .unwrap_or(Logic4Val::ZERO),
            // In a numeric context a string literal is the concatenation of
            // its bytes, right-aligned in the 64-bit value.
            ProcExpr::StrLiteral(s) => Logic4Val::from_u64(pack_string(s)),
            ProcExpr::RealLiteral(f) => Logic4Val::from_u64(f.to_bits()),
            ProcExpr::RealCast(inner) => {
                Logic4Val::from_u64(self.eval_real(inst_path, locals, inner).to_bits())
            }
            ProcExpr::NewObj {
                class_type,
                args,
                copy_of,
            } => Logic4Val::from_u64(self.eval_new_object(
                inst_path,
                locals,
                class_type.as_deref(),
                args,
                copy_of.as_deref(),
            )),
            ProcExpr::TimeFn { is_realtime } => {
                let scale = self.module_scale_for_inst(inst_path).max(1) as f64;
                if *is_realtime {
                    Logic4Val::from_u64(((self.sim_time_ps as f64) / scale).to_bits())
                } else {
                    Logic4Val::from_u64(((self.sim_time_ps as f64) / scale).round() as u64)
                }
            }
            ProcExpr::Ident(name) => self.eval_ident(inst_path, locals, name),
            ProcExpr::BitSelect { name, index } => {
                let raw_idx = self.eval_expr(inst_path, locals, index).aval as u32;
                let idx = if matches!(&**index, ProcExpr::Literal { is_unsized_fill: true, .. }) {
                    raw_idx & 1
                } else {
                    raw_idx
                };
                if !self.string_vars.is_empty()
                    || self.fn_string_args_active.load(Ordering::Relaxed) > 0
                {
                    let key = format!("{inst_path}.{name}");
                    if let Some(s) = self.string_vars.get(&key) {
                        return Logic4Val::from_u64(
                            s.as_bytes().get(idx as usize).copied().unwrap_or(0) as u64,
                        );
                    }
                    if let Ok(map) = self.fn_string_args.lock() {
                        if let Some(s) = map.get(&key) {
                            return Logic4Val::from_u64(
                                s.as_bytes().get(idx as usize).copied().unwrap_or(0) as u64,
                            );
                        }
                    }
                }
                let base = self.eval_ident(inst_path, locals, name);
                if idx >= 64 {
                    Logic4Val::SCALAR_X
                } else {
                    Logic4Val::new((base.aval >> idx) & 1, (base.bval >> idx) & 1)
                }
            }
            ProcExpr::PartSelect { name, msb, lsb } => {
                let lo = (*lsb).min(*msb);
                let width = ((*msb).abs_diff(*lsb) + 1) as u32;
                if let Some(id) = self.resolve_net_id_scoped(inst_path, name) {
                    let nw = self.net_widths[id.0 as usize];
                    if nw > 64 {
                        return self
                            .netlist
                            .read_wide_net(id, nw)
                            .slice(lo, width as usize)
                            .low64();
                    }
                }
                let base = self.eval_ident(inst_path, locals, name);
                let mask = width_mask(width.min(64));
                if lo >= 64 {
                    Logic4Val::ZERO
                } else {
                    Logic4Val::new((base.aval >> lo) & mask, (base.bval >> lo) & mask)
                }
            }
            ProcExpr::IndexedPartSelect {
                name,
                base,
                width,
                ascending,
            } => {
                let b = self.eval_expr(inst_path, locals, base).aval as i64;
                let w_raw = self.eval_expr(inst_path, locals, width).aval.max(1) as u32;
                let lo_i = if *ascending { b } else { b - (w_raw as i64) + 1 };
                if lo_i < 0 {
                    Logic4Val::ZERO
                } else if let Some(id) = self.resolve_net_id_scoped(inst_path, name) {
                    let nw = self.net_widths[id.0 as usize];
                    if nw > 64 {
                        return self
                            .netlist
                            .read_wide_net(id, nw)
                            .slice(lo_i as usize, w_raw as usize)
                            .low64();
                    }
                    if lo_i >= 64 {
                        Logic4Val::ZERO
                    } else {
                        let lo = lo_i as u32;
                        let src = self.eval_ident(inst_path, locals, name);
                        let mask = width_mask(w_raw.min(64));
                        Logic4Val::new((src.aval >> lo) & mask, (src.bval >> lo) & mask)
                    }
                } else if lo_i >= 64 {
                    Logic4Val::ZERO
                } else {
                    let lo = lo_i as u32;
                    let src = self.eval_ident(inst_path, locals, name);
                    let mask = width_mask(w_raw.min(64));
                    Logic4Val::new((src.aval >> lo) & mask, (src.bval >> lo) & mask)
                }
            }
            ProcExpr::ArrayIndex {
                name,
                index,
                index2,
            } => {
                if self.fn_call_depth.load(Ordering::Relaxed) > 0 {
                    if let Ok(frames) = self.fn_call_frames.lock() {
                        if let Some(frame) = frames.last() {
                            if let Some((arr, elem_w, _)) = frame.arrays.get(name) {
                                let iv = self.eval_expr(inst_path, locals, index);
                                if iv.bval != 0 {
                                    return Logic4Val::X;
                                }
                                let idx_i = if self.expr_is_signed(inst_path, locals, index) {
                                    sign_extend_i64(iv.aval, self.expr_bit_width(inst_path, locals, index))
                                } else {
                                    iv.aval as i64
                                };
                                if idx_i >= 0 {
                                    if let Some(&elem) = arr.get(idx_i as usize) {
                                        return mask_to_width(elem, *elem_w);
                                    }
                                }
                                return Logic4Val::X;
                            }
                        }
                    }
                }
                let skey = format!("{inst_path}.{name}");
                if let Some(map) = self.string_arrays.get(&skey) {
                    let idx = self.eval_expr(inst_path, locals, index).aval as usize;
                    if let Some(s) = map.get(&idx) {
                        return Logic4Val::from_u64(pack_string(s));
                    }
                }
                if let Some((full, slot, bit_opt, elem_w)) =
                    self.resolve_array_slot(inst_path, locals, name, index, index2.as_deref())
                {
                    if let Some(arr) = self.arrays.get(&full) {
                        if let Some(&elem) = arr.get(slot) {
                            return match bit_opt {
                                Some(b) => Logic4Val::new((elem.aval >> b) & 1, (elem.bval >> b) & 1),
                                None => mask_to_width(elem, elem_w),
                            };
                        }
                    }
                }
                if let Some((h, slot, bit_opt, elem_w)) =
                    self.resolve_class_array_slot(inst_path, locals, name, index, index2.as_deref())
                {
                    let arr_name = name.rsplit_once('.').map(|(_, m)| m).unwrap_or(name);
                    if let Ok(heap) = self.class_heap.lock() {
                        if let Some((_, arr)) = heap.objects.get(&h).and_then(|o| o.arrays.get(arr_name)) {
                            if let Some(&elem) = arr.get(slot) {
                                return match bit_opt {
                                    Some(b) => {
                                        Logic4Val::new((elem.aval >> b) & 1, (elem.bval >> b) & 1)
                                    }
                                    None => mask_to_width(elem, elem_w),
                                };
                            }
                        }
                    }
                }
                let full = format!("{inst_path}.{name}");
                let meta_opt = self.array_meta.get(&full);
                if meta_opt.is_some_and(|m| m.is_real) {
                    return Logic4Val::ZERO;
                }
                let fallback_w = meta_opt.map(|m| m.elem_width).unwrap_or(1);
                if index2.is_some() && meta_opt.is_some_and(|m| m.depth2 == 0) {
                    Logic4Val::SCALAR_X
                } else {
                    mask_to_width(Logic4Val::X, fallback_w)
                }
            }
            ProcExpr::Concat(parts) => {
                let mut aval = 0u64;
                let mut bval = 0u64;
                let mut shift = 0u32;
                for p in parts.iter().rev() {
                    let w = self.expr_bit_width(inst_path, locals, p);
                    let v = self.eval_expr(inst_path, locals, p);
                    if shift < 64 {
                        let m = width_mask(w);
                        aval |= (v.aval & m) << shift;
                        bval |= (v.bval & m) << shift;
                    }
                    shift = shift.saturating_add(w);
                }
                Logic4Val::new(aval, bval)
            }
            ProcExpr::RepeatConcat { count, parts } => {
                let n = self.eval_expr(inst_path, locals, count).aval.min(64) as u32;
                let mut unit_a = 0u64;
                let mut unit_b = 0u64;
                let mut unit_w = 0u32;
                for p in parts.iter().rev() {
                    let w = self.expr_bit_width(inst_path, locals, p);
                    let v = self.eval_expr(inst_path, locals, p);
                    if unit_w < 64 {
                        let m = width_mask(w);
                        unit_a |= (v.aval & m) << unit_w;
                        unit_b |= (v.bval & m) << unit_w;
                    }
                    unit_w = unit_w.saturating_add(w);
                }
                if unit_w == 0 || n == 0 {
                    Logic4Val::ZERO
                } else {
                    let mut aval = 0u64;
                    let mut bval = 0u64;
                    let um = width_mask(unit_w);
                    let mut shift = 0u32;
                    for _ in 0..n {
                        if shift >= 64 {
                            break;
                        }
                        aval |= (unit_a & um) << shift;
                        bval |= (unit_b & um) << shift;
                        shift = shift.saturating_add(unit_w);
                    }
                    Logic4Val::new(aval, bval)
                }
            }
            ProcExpr::Clog2(inner) => {
                let v = self.eval_expr(inst_path, locals, inner).aval;
                let res = if v <= 1 { 0 } else { (v - 1).ilog2() as u64 + 1 };
                Logic4Val::from_u64(res)
            }
            ProcExpr::BitsFn(inner) => {
                Logic4Val::from_u64(self.expr_raw_bit_width(inst_path, locals, inner) as u64)
            }
            ProcExpr::CastSigned { expr, .. } => self.eval_expr(inst_path, locals, expr),
            ProcExpr::WidthCast { width, expr, .. } => {
                let dw = (*width).clamp(1, 64);
                if let ProcExpr::Call { name: cname, .. } = expr.as_ref() {
                    let mod_name = self.module_name_for_inst(inst_path);
                    let is_darr_ret = self
                        .system
                        .modules
                        .get(mod_name)
                        .and_then(|m| m.callables.get(cname))
                        .map(|c| c.return_is_darray)
                        .unwrap_or(false);
                    if is_darr_ret {
                        let _ = self.eval_expr(inst_path, locals, expr);
                        if let Some(elems) = self.fn_ret_darray.lock().ok().and_then(|mut g| g.take()) {
                            let elem_w = self
                                .system
                                .modules
                                .get(mod_name)
                                .and_then(|m| m.callables.get(cname))
                                .map(|c| c.return_width.clamp(1, 64))
                                .unwrap_or(8);
                            let mut aval = 0u64;
                            let mut bval = 0u64;
                            let mut shift = 0u32;
                            for e in elems.iter().rev() {
                                if shift < 64 {
                                    let em = width_mask(elem_w);
                                    aval |= (e.aval & em) << shift;
                                    bval |= (e.bval & em) << shift;
                                }
                                shift = shift.saturating_add(elem_w);
                            }
                            return mask_to_width(Logic4Val::new(aval, bval), dw);
                        }
                    }
                }
                if self.is_real_expr(inst_path, locals, expr) {
                    let i = self.eval_real(inst_path, locals, expr).round() as i64 as u64;
                    return mask_to_width(Logic4Val::from_u64(i), dw);
                }
                let mut v = self.eval_expr(inst_path, locals, expr);
                let sw = self.expr_bit_width(inst_path, locals, expr).clamp(1, 64);
                if dw > sw && self.expr_is_signed(inst_path, locals, expr) {
                    let sbit = 1u64 << (sw - 1);
                    let ext = !width_mask(sw);
                    if (v.bval & sbit) != 0 {
                        v.bval |= ext;
                        if (v.aval & sbit) != 0 {
                            v.aval |= ext;
                        } else {
                            v.aval &= !ext;
                        }
                    } else if (v.aval & sbit) != 0 {
                        v.aval |= ext;
                    }
                }
                mask_to_width(v, dw)
            }
            ProcExpr::ExprBitSelect { base, index } => {
                let iv = self.eval_expr(inst_path, locals, index);
                let fill = matches!(&**index, ProcExpr::Literal { is_unsized_fill: true, .. });
                let ib = if fill { iv.bval & 1 } else { iv.bval };
                if ib != 0 {
                    Logic4Val::SCALAR_X
                } else {
                    let idx = if fill { (iv.aval & 1) as u32 } else { iv.aval as u32 };
                    let bv = self.eval_expr(inst_path, locals, base);
                    let bw = self.expr_bit_width(inst_path, locals, base);
                    if idx >= bw || idx >= 64 {
                        Logic4Val::SCALAR_X
                    } else {
                        Logic4Val::new((bv.aval >> idx) & 1, (bv.bval >> idx) & 1)
                    }
                }
            }
            ProcExpr::ExprPartSelect { base, msb, lsb } => {
                let lo = (*lsb).min(*msb);
                let width = ((*msb).abs_diff(*lsb) + 1).min(64) as u32;
                let bv = self.eval_expr(inst_path, locals, base);
                let mask = width_mask(width);
                if lo >= 64 {
                    Logic4Val::ZERO
                } else {
                    Logic4Val::new((bv.aval >> lo) & mask, (bv.bval >> lo) & mask)
                }
            }
            ProcExpr::IncDec { name, delta, prefix } => {
                let cur = self.eval_ident(inst_path, locals, name);
                if cur.bval != 0 {
                    Logic4Val::X
                } else {
                    let updated = Logic4Val::from_u64(
                        (cur.aval as i64).wrapping_add(*delta) as u64,
                    );
                    if *prefix {
                        updated
                    } else {
                        cur
                    }
                }
            }
            ProcExpr::Call { name, args } => {
                if name == "$itor" {
                    let f = args
                        .first()
                        .map(|a| self.eval_real(inst_path, locals, a))
                        .unwrap_or(0.0);
                    return Logic4Val::from_u64(f.to_bits());
                }
                if name == "$rtoi" {
                    let f = args
                        .first()
                        .map(|a| self.eval_real(inst_path, locals, a))
                        .unwrap_or(0.0);
                    return Logic4Val::from_u64((f.trunc() as i64) as u64);
                }
                if name == "$realtobits" {
                    let f = args
                        .first()
                        .map(|a| self.eval_real(inst_path, locals, a))
                        .unwrap_or(0.0);
                    return Logic4Val::from_u64(f.to_bits());
                }
                if name == "$bitstoreal" {
                    return args
                        .first()
                        .map(|a| Logic4Val::from_u64(self.eval_expr(inst_path, locals, a).aval))
                        .unwrap_or(Logic4Val::ZERO);
                }
                if matches!(
                    name.as_str(),
                    "$countones" | "$isunknown" | "$onehot" | "$onehot0" | "$countbits"
                ) {
                    let Some(arg0) = args.first() else {
                        return Logic4Val::ZERO;
                    };
                    let v = self.eval_expr(inst_path, locals, arg0);
                    let w = self.expr_bit_width(inst_path, locals, arg0).clamp(1, 64);
                    let mask = width_mask(w);
                    let a = v.aval & mask;
                    let b = v.bval & mask;
                    return match name.as_str() {
                        "$countones" => Logic4Val::from_u64((a & !b).count_ones() as u64),
                        "$isunknown" => Logic4Val::scalar_bool(b != 0),
                        "$onehot" => {
                            Logic4Val::scalar_bool(b == 0 && a.count_ones() == 1)
                        }
                        "$onehot0" => {
                            Logic4Val::scalar_bool(b == 0 && a.count_ones() <= 1)
                        }
                        "$countbits" => {
                            let mut match_mask = 0u64;
                            for ctrl in args.iter().skip(1) {
                                let cv = self.eval_expr(inst_path, locals, ctrl);
                                match (cv.aval & 1, cv.bval & 1) {
                                    (0, 0) => match_mask |= !a & !b & mask,
                                    (1, 0) => match_mask |= a & !b & mask,
                                    (1, 1) => match_mask |= a & b & mask,
                                    (0, 1) => match_mask |= !a & b & mask,
                                    _ => {}
                                }
                            }
                            Logic4Val::from_u64(match_mask.count_ones() as u64)
                        }
                        _ => Logic4Val::ZERO,
                    };
                }
                if let Some(array_name) = name.strip_suffix(".size") {
                    if let Some((recv_path, member)) = array_name.rsplit_once('.') {
                        if let Some((h, _)) = self.resolve_object_chain(inst_path, locals, recv_path) {
                            if let Some(len) = self
                                .class_heap
                                .lock()
                                .ok()
                                .and_then(|heap| heap.objects.get(&h).and_then(|o| o.arrays.get(member).map(|(_, v)| v.len())))
                            {
                                return Logic4Val::from_u64(len as u64);
                            }
                        }
                    }
                    if self.fn_call_depth.load(Ordering::Relaxed) > 0 {
                        if let Ok(frames) = self.fn_call_frames.lock() {
                            if let Some(frame) = frames.last() {
                                if let Some((arr, _, _)) = frame.arrays.get(array_name) {
                                    return Logic4Val::from_u64(arr.len() as u64);
                                }
                            }
                        }
                    }
                    let full = format!("{inst_path}.{array_name}");
                    let str_len = self
                        .string_arrays
                        .get(&full)
                        .map(|m| m.len())
                        .unwrap_or(0);
                    if let Some(elements) = self.arrays.get(&full) {
                        Logic4Val::from_u64(elements.len().max(str_len) as u64)
                    } else if str_len > 0 {
                        Logic4Val::from_u64(str_len as u64)
                    } else {
                        self.eval_callable_func(inst_path, locals, name, args)
                    }
                } else {
                    self.eval_callable_func(inst_path, locals, name, args)
                }
            }
            ProcExpr::EnumMethod { name, method, args } => {
                let Some((vals, is_two_state, is_signed, width)) =
                    self.enum_info_for(inst_path, name)
                else {
                    return Logic4Val::ZERO;
                };
                if vals.is_empty() {
                    return Logic4Val::ZERO;
                }
                let raw_cur = self.eval_ident(inst_path, locals, name);
                let wmask = width_mask(width);
                let cur_known = (raw_cur.bval & wmask) == 0;
                let cur_i64 = if is_signed {
                    sign_extend_i64(raw_cur.aval, width)
                } else {
                    (raw_cur.aval & wmask) as i64
                };
                let steps = match args.first() {
                    Some(e) => self.eval_expr(inst_path, locals, e).aval as i64,
                    None => 1,
                }
                .max(0) as usize;
                let n = vals.len();
                match method.as_str() {
                    "first" => Logic4Val::from_u64(vals[0] as u64),
                    "last" => Logic4Val::from_u64(vals[n - 1] as u64),
                    "num" => Logic4Val::from_u64(n as u64),
                    "next" | "prev" if !cur_known || !vals.contains(&cur_i64) => {
                        if is_two_state {
                            Logic4Val::ZERO
                        } else {
                            Logic4Val::X
                        }
                    }
                    "next" | "prev" if steps == 0 => raw_cur,
                    "next" => {
                        let pos = vals.iter().position(|&v| v == cur_i64).unwrap_or(0);
                        Logic4Val::from_u64(vals[(pos + steps) % n] as u64)
                    }
                    "prev" => {
                        let pos = vals.iter().position(|&v| v == cur_i64).unwrap_or(0);
                        Logic4Val::from_u64(vals[(pos + n - (steps % n)) % n] as u64)
                    }
                    _ => Logic4Val::ZERO,
                }
            }
            ProcExpr::StrMethod { recv, method, args } => {
                let text = self.eval_str_method(inst_path, locals, recv, method, args);
                if matches!(method.as_str(), "len" | "atoi" | "atohex" | "atobin" | "atooct" | "getc") {
                    Logic4Val::from_u64(text.trim().parse::<i64>().unwrap_or(0) as u64)
                } else if method == "atoreal" {
                    Logic4Val::from_u64(text.trim().parse::<f64>().unwrap_or(0.0).to_bits())
                } else {
                    Logic4Val::from_u64(pack_string(&text))
                }
            }
            ProcExpr::Random { unsigned } => {
                static SEED: std::sync::atomic::AtomicU64 =
                    std::sync::atomic::AtomicU64::new(0x9E37_79B9_7F4A_7C15);
                let mut x = SEED.load(std::sync::atomic::Ordering::Relaxed);
                x ^= x << 13;
                x ^= x >> 7;
                x ^= x << 17;
                SEED.store(x, std::sync::atomic::Ordering::Relaxed);
                let val32 = (x as u32) as u64;
                if *unsigned {
                    Logic4Val::from_u64(val32)
                } else {
                    Logic4Val::from_u64((val32 as i32 as i64) as u64)
                }
            }
            ProcExpr::Unary { op, expr } => {
                if matches!(op, UnaryOp::Neg | UnaryOp::Plus | UnaryOp::Not)
                    && self.is_real_expr(inst_path, locals, expr)
                {
                    let rf = self.eval_real(inst_path, locals, expr);
                    return match op {
                        UnaryOp::Neg => Logic4Val::from_u64((-rf).to_bits()),
                        UnaryOp::Plus => Logic4Val::from_u64(rf.to_bits()),
                        UnaryOp::Not => Logic4Val::scalar_bool(rf == 0.0),
                        _ => unreachable!(),
                    };
                }
                let v = self.eval_expr(inst_path, locals, expr);
                match op {
                    UnaryOp::Not => {
                        if v.bval != 0 {
                            Logic4Val::SCALAR_X
                        } else {
                            Logic4Val::scalar_bool(v.aval == 0)
                        }
                    }
                    UnaryOp::BitNot => v.bit_not(),
                    UnaryOp::RedAnd => {
                        let w = self.expr_bit_width(inst_path, locals, expr);
                        sim_core::reductions::reduction_and(&v, width_mask(w))
                    }
                    UnaryOp::RedOr => {
                        let w = self.expr_bit_width(inst_path, locals, expr);
                        sim_core::reductions::reduction_or(&v, width_mask(w))
                    }
                    UnaryOp::RedXor => {
                        let w = self.expr_bit_width(inst_path, locals, expr);
                        sim_core::reductions::reduction_xor(&v, width_mask(w))
                    }
                    UnaryOp::Plus => v,
                    UnaryOp::RedNand => {
                        let w = self.expr_bit_width(inst_path, locals, expr);
                        let mask = width_mask(w);
                        let all1 = v.bval == 0 && (v.aval & mask) == mask;
                        Logic4Val::scalar_bool(!all1)
                    }
                    UnaryOp::RedNor => {
                        let w = self.expr_bit_width(inst_path, locals, expr);
                        let mask = width_mask(w);
                        let any1 = (v.aval & mask) != 0;
                        Logic4Val::scalar_bool(!any1)
                    }
                    UnaryOp::RedXnor => {
                        let w = self.expr_bit_width(inst_path, locals, expr);
                        let mask = width_mask(w);
                        let parity = ((v.aval & mask).count_ones() & 1) == 0;
                        Logic4Val::scalar_bool(parity)
                    }
                    UnaryOp::Neg => {
                        if v.bval != 0 {
                            Logic4Val::X
                        } else {
                            Logic4Val::from_u64((-(v.aval as i64)) as u64)
                        }
                    }
                }
            }
            ProcExpr::Binary { op, lhs, rhs } => {
                if matches!(op, BinaryOp::LogAnd | BinaryOp::LogOr | BinaryOp::Equiv) {
                    return self.eval_logical_binary(*op, inst_path, locals, lhs, rhs);
                }
                if matches!(
                    op,
                    BinaryOp::Add
                        | BinaryOp::Sub
                        | BinaryOp::Mul
                        | BinaryOp::Div
                        | BinaryOp::Mod
                        | BinaryOp::Pow
                        | BinaryOp::Eq
                        | BinaryOp::Neq
                        | BinaryOp::CaseEq
                        | BinaryOp::CaseNeq
                        | BinaryOp::Lt
                        | BinaryOp::Le
                        | BinaryOp::Gt
                        | BinaryOp::Ge
                ) && (self.is_real_expr(inst_path, locals, lhs)
                    || self.is_real_expr(inst_path, locals, rhs))
                {
                    let lf = self.eval_real(inst_path, locals, lhs);
                    let rf = self.eval_real(inst_path, locals, rhs);
                    return match op {
                        BinaryOp::Add => Logic4Val::from_u64((lf + rf).to_bits()),
                        BinaryOp::Sub => Logic4Val::from_u64((lf - rf).to_bits()),
                        BinaryOp::Mul => Logic4Val::from_u64((lf * rf).to_bits()),
                        BinaryOp::Div => Logic4Val::from_u64((lf / rf).to_bits()),
                        BinaryOp::Mod => Logic4Val::from_u64((lf % rf).to_bits()),
                        BinaryOp::Pow => Logic4Val::from_u64(lf.powf(rf).to_bits()),
                        BinaryOp::Eq | BinaryOp::CaseEq => Logic4Val::scalar_bool(lf == rf),
                        BinaryOp::Neq | BinaryOp::CaseNeq => Logic4Val::scalar_bool(lf != rf),
                        BinaryOp::Lt => Logic4Val::scalar_bool(lf < rf),
                        BinaryOp::Le => Logic4Val::scalar_bool(lf <= rf),
                        BinaryOp::Gt => Logic4Val::scalar_bool(lf > rf),
                        BinaryOp::Ge => Logic4Val::scalar_bool(lf >= rf),
                        _ => unreachable!(),
                    };
                }
                let l = self.eval_expr(inst_path, locals, lhs);
                let r = self.eval_expr(inst_path, locals, rhs);
                // Arithmetic on two signed operands is signed; keep the
                // negative values intact rather than reinterpreting the raw
                // bits as an unsigned magnitude.
                let signed_arith = matches!(
                    op,
                    BinaryOp::Add
                        | BinaryOp::Sub
                        | BinaryOp::Mul
                        | BinaryOp::Div
                        | BinaryOp::Mod
                ) && self.expr_is_signed(inst_path, locals, lhs)
                    && self.expr_is_signed(inst_path, locals, rhs);
                let (ls, rs) = if signed_arith {
                    (
                        sign_extend_i64(
                            l.aval,
                            self.expr_bit_width(inst_path, locals, lhs).clamp(1, 64),
                        ),
                        sign_extend_i64(
                            r.aval,
                            self.expr_bit_width(inst_path, locals, rhs).clamp(1, 64),
                        ),
                    )
                } else {
                    (l.aval as i64, r.aval as i64)
                };
                match op {
                    BinaryOp::BitAnd => l.bit_and(&r),
                    BinaryOp::BitNand => l.bit_and(&r).bit_not(),
                    BinaryOp::BitOr => l.bit_or(&r),
                    BinaryOp::BitNor => l.bit_or(&r).bit_not(),
                    BinaryOp::BitXor => l.bit_xor(&r),
                    BinaryOp::Add => {
                        if l.bval != 0 || r.bval != 0 {
                            Logic4Val::X
                        } else {
                            Logic4Val::from_u64(ls.wrapping_add(rs) as u64)
                        }
                    }
                    BinaryOp::Sub => {
                        if l.bval != 0 || r.bval != 0 {
                            Logic4Val::X
                        } else {
                            Logic4Val::from_u64(ls.wrapping_sub(rs) as u64)
                        }
                    }
                    BinaryOp::Mul => {
                        if l.bval != 0 || r.bval != 0 {
                            Logic4Val::X
                        } else {
                            Logic4Val::from_u64(ls.wrapping_mul(rs) as u64)
                        }
                    }
                    BinaryOp::Div => {
                        if l.bval != 0 || r.bval != 0 || r.aval == 0 {
                            Logic4Val::X
                        } else if signed_arith {
                            Logic4Val::from_u64(ls.wrapping_div(rs) as u64)
                        } else {
                            Logic4Val::from_u64(l.aval / r.aval)
                        }
                    }
                    BinaryOp::Mod => {
                        if l.bval != 0 || r.bval != 0 || r.aval == 0 {
                            Logic4Val::X
                        } else if signed_arith {
                            Logic4Val::from_u64(ls.wrapping_rem(rs) as u64)
                        } else {
                            Logic4Val::from_u64(l.aval % r.aval)
                        }
                    }
                    BinaryOp::LogAnd | BinaryOp::LogOr | BinaryOp::Equiv => unreachable!(),
                    BinaryOp::Eq | BinaryOp::Neq => {
                        if self.is_string_expr(inst_path, locals, lhs)
                            && self.is_string_expr(inst_path, locals, rhs)
                        {
                            let eq = self.eval_string(inst_path, locals, lhs)
                                == self.eval_string(inst_path, locals, rhs);
                            return Logic4Val::scalar_bool(if matches!(op, BinaryOp::Eq) { eq } else { !eq });
                        }
                        if self.expr_raw_bit_width(inst_path, locals, lhs) > 64
                            || self.expr_raw_bit_width(inst_path, locals, rhs) > 64
                        {
                            let wl_v = self.eval_wide_expr(inst_path, locals, lhs);
                            let wr_v = self.eval_wide_expr(inst_path, locals, rhs);
                            let eq = wl_v.eq_4state(&wr_v);
                            return if matches!(op, BinaryOp::Eq) {
                                eq
                            } else if eq == Logic4Val::SCALAR_X {
                                Logic4Val::SCALAR_X
                            } else {
                                Logic4Val::scalar_bool(eq == Logic4Val::SCALAR_0)
                            };
                        }
                        let lhs_fill = matches!(&**lhs, ProcExpr::Literal { is_unsized_fill: true, .. });
                        let rhs_fill = matches!(&**rhs, ProcExpr::Literal { is_unsized_fill: true, .. });
                        let wl_raw = self.expr_bit_width(inst_path, locals, lhs);
                        let wr_raw = self.expr_bit_width(inst_path, locals, rhs);
                        let wl = if lhs_fill && !rhs_fill { wr_raw } else { wl_raw };
                        let wr = if rhs_fill && !lhs_fill { wl_raw } else { wr_raw };
                        let ml = width_mask(wl);
                        let mr = width_mask(wr);
                        if (l.bval & ml) != 0 || (r.bval & mr) != 0 {
                            Logic4Val::SCALAR_X
                        } else {
                            let both_s = self.expr_is_signed(inst_path, locals, lhs)
                                && self.expr_is_signed(inst_path, locals, rhs);
                            let eq = if both_s {
                                sign_extend_i64(l.aval, wl) == sign_extend_i64(r.aval, wr)
                            } else {
                                (l.aval & ml) == (r.aval & mr)
                            };
                            Logic4Val::scalar_bool(if matches!(op, BinaryOp::Eq) { eq } else { !eq })
                        }
                    }
                    BinaryOp::CaseEq | BinaryOp::CaseNeq => {
                        if self.is_string_expr(inst_path, locals, lhs)
                            && self.is_string_expr(inst_path, locals, rhs)
                        {
                            let eq = self.eval_string(inst_path, locals, lhs)
                                == self.eval_string(inst_path, locals, rhs);
                            return Logic4Val::scalar_bool(if matches!(op, BinaryOp::CaseEq) {
                                eq
                            } else {
                                !eq
                            });
                        }
                        if self.expr_raw_bit_width(inst_path, locals, lhs) > 64
                            || self.expr_raw_bit_width(inst_path, locals, rhs) > 64
                        {
                            let wl_v = self.eval_wide_expr(inst_path, locals, lhs);
                            let wr_v = self.eval_wide_expr(inst_path, locals, rhs);
                            let eq = wl_v.case_eq(&wr_v);
                            return Logic4Val::scalar_bool(if matches!(op, BinaryOp::CaseEq) { eq } else { !eq });
                        }
                        let lhs_fill = matches!(&**lhs, ProcExpr::Literal { is_unsized_fill: true, .. });
                        let rhs_fill = matches!(&**rhs, ProcExpr::Literal { is_unsized_fill: true, .. });
                        let wl = self.expr_bit_width(inst_path, locals, lhs);
                        let wr = self.expr_bit_width(inst_path, locals, rhs);
                        let mw = match (lhs_fill, rhs_fill) {
                            (true, false) => wr,
                            (false, true) => wl,
                            _ => wl.max(wr),
                        };
                        let mm = width_mask(mw);
                        let both_s = self.expr_is_signed(inst_path, locals, lhs)
                            && self.expr_is_signed(inst_path, locals, rhs);
                        let (la, lb) = if lhs_fill {
                            (l.aval & mm, l.bval & mm)
                        } else if both_s {
                            ((sign_extend_i64(l.aval, wl) as u64) & mm, (sign_extend_i64(l.bval, wl) as u64) & mm)
                        } else {
                            (l.aval & width_mask(wl), l.bval & width_mask(wl))
                        };
                        let (ra, rb) = if rhs_fill {
                            (r.aval & mm, r.bval & mm)
                        } else if both_s {
                            ((sign_extend_i64(r.aval, wr) as u64) & mm, (sign_extend_i64(r.bval, wr) as u64) & mm)
                        } else {
                            (r.aval & width_mask(wr), r.bval & width_mask(wr))
                        };
                        let eq = la == ra && lb == rb;
                        Logic4Val::scalar_bool(if matches!(op, BinaryOp::CaseEq) { eq } else { !eq })
                    }
                    BinaryOp::Pow => {
                        let wl = self.expr_bit_width(inst_path, locals, lhs);
                        let wr = self.expr_bit_width(inst_path, locals, rhs);
                        if (l.bval & width_mask(wl)) != 0 || (r.bval & width_mask(wr)) != 0 {
                            Logic4Val::X
                        } else {
                            let base_s = if self.expr_is_signed(inst_path, locals, lhs) {
                                sign_extend_i64(l.aval, wl)
                            } else {
                                (l.aval & width_mask(wl)) as i64
                            };
                            let exp_s = if self.expr_is_signed(inst_path, locals, rhs) {
                                sign_extend_i64(r.aval, wr)
                            } else {
                                (r.aval & width_mask(wr)) as i64
                            };
                            let ans: i64 = if exp_s < 0 {
                                match base_s {
                                    0 => return Logic4Val::X,
                                    1 => 1,
                                    -1 => if (exp_s & 1) == 0 { 1 } else { -1 },
                                    _ => 0,
                                }
                            } else if exp_s >= 64 {
                                match base_s {
                                    0 => 0,
                                    1 => 1,
                                    -1 => if (exp_s & 1) == 0 { 1 } else { -1 },
                                    _ => 0,
                                }
                            } else {
                                base_s.wrapping_pow(exp_s as u32)
                            };
                            Logic4Val::from_u64(ans as u64)
                        }
                    }
                    BinaryOp::BitXnor => l.bit_xor(&r).bit_not(),
                    BinaryOp::WildEq | BinaryOp::WildNeq => {
                        let mask = width_mask(
                            self.expr_bit_width(inst_path, locals, lhs)
                                .max(self.expr_bit_width(inst_path, locals, rhs)),
                        );
                        let dc = r.bval & mask;
                        let def_mismatch = ((l.aval ^ r.aval) & mask & !dc & !l.bval) != 0;
                        let has_unk = (l.bval & mask & !dc) != 0;
                        if def_mismatch {
                            Logic4Val::scalar_bool(matches!(op, BinaryOp::WildNeq))
                        } else if has_unk {
                            Logic4Val::SCALAR_X
                        } else {
                            Logic4Val::scalar_bool(matches!(op, BinaryOp::WildEq))
                        }
                    }
                    BinaryOp::Lt => {
                        if let Some(ord) = self.compare_strings(inst_path, locals, lhs, rhs) {
                            return Logic4Val::scalar_bool(ord == std::cmp::Ordering::Less);
                        }
                        let wl = self.expr_bit_width(inst_path, locals, lhs);
                        let wr = self.expr_bit_width(inst_path, locals, rhs);
                        let both_signed =
                            self.expr_is_signed(inst_path, locals, lhs)
                                && self.expr_is_signed(inst_path, locals, rhs);
                        let res = if both_signed {
                            sign_extend_i64(l.aval, wl) < sign_extend_i64(r.aval, wr)
                        } else {
                            (l.aval & width_mask(wl)) < (r.aval & width_mask(wr))
                        };
                        Logic4Val::scalar_bool(res)
                    }
                    BinaryOp::Le => {
                        if let Some(ord) = self.compare_strings(inst_path, locals, lhs, rhs) {
                            return Logic4Val::scalar_bool(ord != std::cmp::Ordering::Greater);
                        }
                        let wl = self.expr_bit_width(inst_path, locals, lhs);
                        let wr = self.expr_bit_width(inst_path, locals, rhs);
                        let both_signed =
                            self.expr_is_signed(inst_path, locals, lhs)
                                && self.expr_is_signed(inst_path, locals, rhs);
                        let res = if both_signed {
                            sign_extend_i64(l.aval, wl) <= sign_extend_i64(r.aval, wr)
                        } else {
                            (l.aval & width_mask(wl)) <= (r.aval & width_mask(wr))
                        };
                        Logic4Val::scalar_bool(res)
                    }
                    BinaryOp::Gt => {
                        if let Some(ord) = self.compare_strings(inst_path, locals, lhs, rhs) {
                            return Logic4Val::scalar_bool(ord == std::cmp::Ordering::Greater);
                        }
                        let wl = self.expr_bit_width(inst_path, locals, lhs);
                        let wr = self.expr_bit_width(inst_path, locals, rhs);
                        let both_signed =
                            self.expr_is_signed(inst_path, locals, lhs)
                                && self.expr_is_signed(inst_path, locals, rhs);
                        let res = if both_signed {
                            sign_extend_i64(l.aval, wl) > sign_extend_i64(r.aval, wr)
                        } else {
                            (l.aval & width_mask(wl)) > (r.aval & width_mask(wr))
                        };
                        Logic4Val::scalar_bool(res)
                    }
                    BinaryOp::Ge => {
                        if let Some(ord) = self.compare_strings(inst_path, locals, lhs, rhs) {
                            return Logic4Val::scalar_bool(ord != std::cmp::Ordering::Less);
                        }
                        let wl = self.expr_bit_width(inst_path, locals, lhs);
                        let wr = self.expr_bit_width(inst_path, locals, rhs);
                        let both_signed =
                            self.expr_is_signed(inst_path, locals, lhs)
                                && self.expr_is_signed(inst_path, locals, rhs);
                        let res = if both_signed {
                            sign_extend_i64(l.aval, wl) >= sign_extend_i64(r.aval, wr)
                        } else {
                            (l.aval & width_mask(wl)) >= (r.aval & width_mask(wr))
                        };
                        Logic4Val::scalar_bool(res)
                    }
                    BinaryOp::Shl => {
                        if r.bval != 0 {
                            Logic4Val::X
                        } else if r.aval < 64 {
                            let sh = r.aval as u32;
                            Logic4Val::new(l.aval << sh, l.bval << sh)
                        } else {
                            Logic4Val::ZERO
                        }
                    }
                    BinaryOp::Shr => {
                        let wl = self.expr_bit_width(inst_path, locals, lhs);
                        let m = width_mask(wl);
                        if r.bval != 0 {
                            Logic4Val::X
                        } else if r.aval < 64 {
                            let sh = r.aval as u32;
                            Logic4Val::new((l.aval & m) >> sh, (l.bval & m) >> sh)
                        } else {
                            Logic4Val::ZERO
                        }
                    }
                    BinaryOp::AShr => {
                        let wl = self.expr_bit_width(inst_path, locals, lhs);
                        let m = width_mask(wl);
                        if r.bval != 0 {
                            Logic4Val::X
                        } else if self.expr_is_signed(inst_path, locals, lhs) {
                            let sxa = sign_extend_i64(l.aval, wl);
                            let sxb = sign_extend_i64(l.bval, wl);
                            let sh = r.aval;
                            let (oa, ob) = if sh >= 64 {
                                (if sxa < 0 { u64::MAX } else { 0 }, if sxb < 0 { u64::MAX } else { 0 })
                            } else {
                                ((sxa >> (sh as u32)) as u64, (sxb >> (sh as u32)) as u64)
                            };
                            Logic4Val::new(oa, ob)
                        } else if r.aval < 64 {
                            let sh = r.aval as u32;
                            Logic4Val::new((l.aval & m) >> sh, (l.bval & m) >> sh)
                        } else {
                            Logic4Val::ZERO
                        }
                    }
                }
            }
            ProcExpr::Ternary {
                cond,
                then_expr,
                else_expr,
            } => {
                let c = self.eval_expr(inst_path, locals, cond);
                if c.bval != 0 {
                    Logic4Val::X
                } else if c.aval != 0 {
                    self.eval_expr(inst_path, locals, then_expr)
                } else {
                    self.eval_expr(inst_path, locals, else_expr)
                }
            }
        }
    }

    fn eval_ident(
        &self,
        inst_path: &str,
        locals: &HashMap<String, i64>,
        name: &str,
    ) -> Logic4Val {
        if self.has_classes && name == "this" {
            if let Some((h, _)) = self.active_this() {
                return Logic4Val::from_u64(h);
            }
        }
        if !locals.is_empty() {
            if let Some(&lv) = locals.get(name) {
                return Logic4Val::from_u64(lv as u64);
            }
        }
        let in_fn = if self.fn_call_depth.load(Ordering::Relaxed) > 0 {
            if let Ok(frames) = self.fn_call_frames.lock() {
                if let Some(frame) = frames.last() {
                    if let Some((v, _, _)) = frame.vars.get(name) {
                        return *v;
                    }
                    true
                } else {
                    false
                }
            } else {
                false
            }
        } else {
            false
        };
        if !in_fn && !self.call_frames.is_empty() {
            if let Some(frame) = self.call_frames.last() {
                if let Some((v, _, _)) = frame.vars.get(name) {
                    return *v;
                }
            }
        }
        if self.has_classes {
            if let Some((v, _, _, _)) = self.read_class_field_meta(inst_path, locals, name) {
                return v;
            }
        }
        if !self.string_vars.is_empty() || self.fn_string_args_active.load(Ordering::Relaxed) > 0 {
            let key = format!("{inst_path}.{name}");
            if let Some(s) = self.string_vars.get(&key) {
                return Logic4Val::from_u64(pack_string(s));
            }
            if let Ok(map) = self.fn_string_args.lock() {
                if let Some(s) = map.get(&key) {
                    return Logic4Val::from_u64(pack_string(s));
                }
            }
        }
        if let Some(id) = self.resolve_net_id_scoped(inst_path, name) {
            if self.fn_static_overrides_active.load(Ordering::Relaxed) > 0 {
                if let Ok(map) = self.fn_static_overrides.lock() {
                    if let Some(&v) = map.get(&id.0) {
                        return v;
                    }
                }
            }
            return self.netlist.read_net(id);
        }
        let mod_name = self.module_name_for_inst(inst_path);
        if let Some(m) = self.system.modules.get(mod_name) {
            if self.has_real_params {
                if let Some(&rf) = m.real_parameters.get(name) {
                    return Logic4Val::from_u64(rf.to_bits());
                }
            }
            if let Some(&(aval, bval, _, _)) = m.parameters_4state.get(name) {
                return Logic4Val::new(aval, bval);
            }
            if let Some(&pv) = m.parameters.get(name).or_else(|| m.enum_constants.get(name)) {
                return Logic4Val::from_u64(pv as u64);
            }
        }
        Logic4Val::ZERO
    }

    fn resolve_net_id_scoped(&self, inst_path: &str, name: &str) -> Option<FlatNetId> {
        if !name.contains('.') {
            if let Some(id) = self
                .scoped_net_ids
                .get(inst_path)
                .and_then(|m| m.get(name))
                .copied()
            {
                return Some(id);
            }
            if let Some(&id) = self.net_ids.get(name) {
                return Some(id);
            }
            return None;
        }
        let full = format!("{inst_path}.{name}");
        if let Some(&id) = self.net_ids.get(&full) {
            return Some(id);
        }
        if let Some(&id) = self.net_ids.get(name) {
            return Some(id);
        }
        self.resolve_net_id(name)
    }

    fn resolve_net_width(&self, inst_path: &str, name: &str) -> u32 {
        if self.fn_call_depth.load(Ordering::Relaxed) > 0 {
            if let Ok(frames) = self.fn_call_frames.lock() {
                if let Some(frame) = frames.last() {
                    if let Some((_, w, _)) = frame.vars.get(name) {
                        return *w;
                    }
                }
            }
        }
        if !self.call_frames.is_empty() {
            if let Some(frame) = self.call_frames.last() {
                if let Some((_, w, _)) = frame.vars.get(name) {
                    return *w;
                }
            }
        }
        if let Some(id) = self.resolve_net_id_scoped(inst_path, name) {
            return self.net_widths[id.0 as usize].max(1);
        }
        let mod_name = self.module_name_for_inst(inst_path);
        if let Some(m) = self.system.modules.get(mod_name) {
            if let Some(&(_, _, w, _)) = m.parameters_4state.get(name) {
                return w.clamp(1, 64);
            }
        }
        32
    }

    fn resolve_array_slot(
        &self,
        inst_path: &str,
        locals: &HashMap<String, i64>,
        name: &str,
        index: &ProcExpr,
        index2: Option<&ProcExpr>,
    ) -> Option<(String, usize, Option<u32>, u32)> {
        let full = format!("{inst_path}.{name}");
        let meta = *self.array_meta.get(&full)?;
        let iv1 = self.eval_expr(inst_path, locals, index);
        if iv1.bval != 0 {
            return None;
        }
        let idx1 = if self.expr_is_signed(inst_path, locals, index) {
            sign_extend_i64(iv1.aval, self.expr_bit_width(inst_path, locals, index))
        } else {
            iv1.aval as i64
        };
        if idx1 < meta.lo1 {
            return None;
        }
        let off1 = (idx1 - meta.lo1) as u64;
        let depth1 = if meta.is_dynamic {
            self.arrays.get(&full)?.len()
        } else {
            meta.depth1
        };
        if off1 >= depth1 as u64 {
            return None;
        }
        if meta.depth2 > 0 {
            let e2 = index2?;
            let iv2 = self.eval_expr(inst_path, locals, e2);
            if iv2.bval != 0 {
                return None;
            }
            let idx2 = if self.expr_is_signed(inst_path, locals, e2) {
                sign_extend_i64(iv2.aval, self.expr_bit_width(inst_path, locals, e2))
            } else {
                iv2.aval as i64
            };
            if idx2 < meta.lo2 {
                return None;
            }
            let off2 = (idx2 - meta.lo2) as u64;
            if off2 >= meta.depth2 as u64 {
                return None;
            }
            let flat = (off1 as usize)
                .saturating_mul(meta.depth2)
                .saturating_add(off2 as usize);
            Some((full, flat, None, meta.elem_width))
        } else if let Some(e2) = index2 {
            let iv2 = self.eval_expr(inst_path, locals, e2);
            if iv2.bval != 0 {
                return None;
            }
            let bidx = if self.expr_is_signed(inst_path, locals, e2) {
                sign_extend_i64(iv2.aval, self.expr_bit_width(inst_path, locals, e2))
            } else {
                iv2.aval as i64
            };
            if bidx < 0 || bidx >= meta.elem_width as i64 || bidx >= 64 {
                return None;
            }
            Some((full, off1 as usize, Some(bidx as u32), 1))
        } else {
            Some((full, off1 as usize, None, meta.elem_width))
        }
    }

    fn write_class_array_element(
        &self,
        inst_path: &str,
        locals: &HashMap<String, i64>,
        name: &str,
        index: &ProcExpr,
        index2: Option<&ProcExpr>,
        val: Logic4Val,
    ) -> bool {
        let Some((h, slot, bit_opt, elem_w)) =
            self.resolve_class_array_slot(inst_path, locals, name, index, index2)
        else {
            return false;
        };
        let arr_name = name.rsplit_once('.').map(|(_, m)| m).unwrap_or(name);
        if let Ok(mut heap) = self.class_heap.lock() {
            if let Some((_, arr)) = heap.objects.get_mut(&h).and_then(|o| o.arrays.get_mut(arr_name))
            {
                if let Some(cur_ref) = arr.get_mut(slot) {
                    let next = match bit_opt {
                        Some(bit) => {
                            let mask = 1u64 << bit;
                            let new_a = if (val.aval & 1) != 0 {
                                cur_ref.aval | mask
                            } else {
                                cur_ref.aval & !mask
                            };
                            let new_b = if (val.bval & 1) != 0 {
                                cur_ref.bval | mask
                            } else {
                                cur_ref.bval & !mask
                            };
                            Logic4Val::new(new_a, new_b)
                        }
                        None => mask_to_width(val, elem_w),
                    };
                    *cur_ref = next;
                    return true;
                }
            }
        }
        false
    }

    fn write_array_element(
        &mut self,
        inst_path: &str,
        locals: &HashMap<String, i64>,
        name: &str,
        index: &ProcExpr,
        index2: Option<&ProcExpr>,
        val: Logic4Val,
    ) -> bool {
        let Some((full, slot, bit_opt, elem_w)) =
            self.resolve_array_slot(inst_path, locals, name, index, index2)
        else {
            if index2.is_none() {
                let full = format!("{inst_path}.{name}");
                if let Some(meta) = self.array_meta.get(&full).copied() {
                    if meta.is_dynamic {
                        let iv = self.eval_expr(inst_path, locals, index);
                        if iv.bval == 0 {
                            let idx = if self.expr_is_signed(inst_path, locals, index) {
                                sign_extend_i64(iv.aval, self.expr_bit_width(inst_path, locals, index))
                            } else {
                                iv.aval as i64
                            };
                            if let Some(arr) = self.arrays.get_mut(&full) {
                                if idx == arr.len() as i64 {
                                    arr.push(mask_to_width(val, meta.elem_width));
                                    return true;
                                }
                            }
                        }
                        return false;
                    }
                }
            }
            return self.write_class_array_element(inst_path, locals, name, index, index2, val);
        };
        if let Some(arr) = self.arrays.get_mut(&full) {
            if let Some(cur_ref) = arr.get_mut(slot) {
                let next = match bit_opt {
                    Some(bit) => {
                        let mask = 1u64 << bit;
                        let new_a = if (val.aval & 1) != 0 {
                            cur_ref.aval | mask
                        } else {
                            cur_ref.aval & !mask
                        };
                        let new_b = if (val.bval & 1) != 0 {
                            cur_ref.bval | mask
                        } else {
                            cur_ref.bval & !mask
                        };
                        Logic4Val::new(new_a, new_b)
                    }
                    None => mask_to_width(val, elem_w),
                };
                if *cur_ref != next {
                    *cur_ref = next;
                    return true;
                }
            }
        }
        false
    }

    fn target_bit_width(
        &self,
        inst_path: &str,
        locals: &HashMap<String, i64>,
        target: &AssignTarget,
    ) -> u32 {
        match target {
            AssignTarget::Signal(n) => self.resolve_net_width(inst_path, n),
            AssignTarget::BitSelect { .. } => 1,
            AssignTarget::PartSelect { msb, lsb, .. } => ((*msb).abs_diff(*lsb) + 1).min(64) as u32,
            AssignTarget::IndexedPartSelect { width, .. } => {
                self.eval_expr(inst_path, locals, width).aval.clamp(1, 64) as u32
            }
            AssignTarget::ArrayIndex { name, index2, .. } => {
                let full = format!("{inst_path}.{name}");
                let Some(meta) = self.array_meta.get(&full) else {
                    return 32;
                };
                if meta.depth2 == 0 && index2.is_some() {
                    1
                } else {
                    meta.elem_width
                }
            }
            AssignTarget::Concat(parts) => parts
                .iter()
                .map(|p| self.target_bit_width(inst_path, locals, p))
                .sum::<u32>()
                .clamp(1, 64),
        }
    }

    fn target_is_real(&self, inst_path: &str, locals: &HashMap<String, i64>, target: &AssignTarget) -> bool {
        if let AssignTarget::ArrayIndex { name, .. } = target {
            if !self.array_meta.is_empty() {
                if let Some(m) = self.array_meta.get(&format!("{inst_path}.{name}")) {
                    return m.is_real;
                }
            }
            if self.has_classes {
                if let Some((h, _)) = self.active_this() {
                    let arr_name = name.rsplit_once('.').map(|(_, m)| m).unwrap_or(name);
                    if let Ok(heap) = self.class_heap.lock() {
                        if let Some((m, _)) = heap.objects.get(&h).and_then(|o| o.arrays.get(arr_name)) {
                            return m.is_real;
                        }
                    }
                }
            }
            return false;
        }
        let AssignTarget::Signal(name) = target else {
            return false;
        };
        if self.fn_call_depth.load(Ordering::Relaxed) > 0 {
            if let Ok(frames) = self.fn_call_frames.lock() {
                if let Some(frame) = frames.last() {
                    if frame.real_vars.contains(name) {
                        return true;
                    }
                }
            }
        }
        if !self.call_frames.is_empty() {
            if let Some(frame) = self.call_frames.last() {
                if frame.real_vars.contains(name) {
                    return true;
                }
            }
        }
        if self.has_classes && self.read_class_field_is_real(inst_path, locals, name) {
            return true;
        }
        if !self.real_nets.is_empty() {
            if let Some(id) = self.resolve_net_id_scoped(inst_path, name) {
                if let Some(full_name) = self.id_to_name.get(id.0 as usize) {
                    if self.real_nets.contains(full_name) {
                        return true;
                    }
                }
            }
            return self.real_nets.contains(&format!("{inst_path}.{name}"));
        }
        false
    }

    fn cast_logic_val(
        val: Logic4Val,
        src_w: u32,
        src_real: bool,
        src_signed: bool,
        dst_w: u32,
        dst_real: bool,
        dst_two_state: bool,
    ) -> Logic4Val {
        let sw = src_w.clamp(1, 64);
        let dw = dst_w.clamp(1, 64);
        let out = if dst_real {
            if src_real {
                val
            } else {
                let mask = width_mask(sw);
                let known_a = val.aval & !val.bval & mask;
                let sign_bit = 1u64 << (sw - 1);
                let f = if src_signed && (val.bval & sign_bit) == 0 {
                    sign_extend_i64(known_a, sw) as f64
                } else {
                    known_a as f64
                };
                Logic4Val::from_u64(f.to_bits())
            }
        } else if src_real {
            let f = f64::from_bits(val.aval);
            mask_to_width(Logic4Val::from_u64(f.round() as i64 as u64), dw)
        } else if dw > sw && src_signed {
            let sign_bit = 1u64 << (sw - 1);
            let upper_mask = width_mask(dw) & !width_mask(sw);
            if (val.bval & sign_bit) != 0 {
                let new_a = if (val.aval & sign_bit) != 0 {
                    val.aval | upper_mask
                } else {
                    val.aval & !upper_mask
                };
                Logic4Val::new(new_a, val.bval | upper_mask)
            } else if (val.aval & sign_bit) != 0 {
                Logic4Val::new(val.aval | upper_mask, val.bval)
            } else {
                val
            }
        } else {
            mask_to_width(val, dw)
        };
        if dst_two_state && !dst_real {
            Logic4Val::new(out.aval & !out.bval, 0)
        } else {
            out
        }
    }

    fn eval_casted_expr(
        &self,
        inst_path: &str,
        locals: &HashMap<String, i64>,
        target_width: u32,
        target_is_real: bool,
        expr: &ProcExpr,
    ) -> Logic4Val {
        if target_is_real {
            return Logic4Val::from_u64(self.eval_real(inst_path, locals, expr).to_bits());
        }
        if self.is_real_expr(inst_path, locals, expr) {
            let rounded = self.eval_real(inst_path, locals, expr).round() as i64 as u64;
            return Logic4Val::from_u64(rounded);
        }
        let value = self.eval_expr(inst_path, locals, expr);
        let source_width = self.expr_bit_width(inst_path, locals, expr).clamp(1, 64);
        let src_signed = self.expr_is_signed(inst_path, locals, expr);
        Self::cast_logic_val(value, source_width, false, src_signed, target_width, false, false)
    }

    fn assignment_context_value(
        &self,
        inst_path: &str,
        locals: &HashMap<String, i64>,
        target: &AssignTarget,
        expr: &ProcExpr,
    ) -> Logic4Val {
        let tw = self.target_bit_width(inst_path, locals, target);
        let tr = self.target_is_real(inst_path, locals, target);
        self.eval_casted_expr(inst_path, locals, tw, tr, expr)
    }

    fn assign_dynamic_array(
        &mut self,
        inst_path: &str,
        locals: &HashMap<String, i64>,
        target: &AssignTarget,
        expr: &ProcExpr,
    ) -> bool {
        if self.arrays.is_empty() && !self.has_classes {
            return false;
        }
        let AssignTarget::Signal(name) = target else {
            return false;
        };
        if self.has_classes {
            if let Some((recv_path, member)) = name.rsplit_once('.') {
            if let Some((h, _)) = self.resolve_object_chain(inst_path, locals, recv_path) {
                let has_arr = self
                    .class_heap
                    .lock()
                    .ok()
                    .and_then(|heap| heap.objects.get(&h).map(|o| o.arrays.contains_key(member)))
                    .unwrap_or(false);
                if has_arr {
                    match expr {
                        ProcExpr::Concat(parts) if parts.is_empty() => {
                            if let Ok(mut heap) = self.class_heap.lock() {
                                if let Some((m, vec)) = heap.objects.get_mut(&h).and_then(|o| o.arrays.get_mut(member)) {
                                    m.depth1 = 0;
                                    m.is_dynamic = true;
                                    vec.clear();
                                }
                            }
                            return true;
                        }
                        ProcExpr::Call { name: cname, args } if cname == "$new_array" => {
                            let size = args
                                .first()
                                .map(|e| self.eval_expr(inst_path, locals, e).aval as usize)
                                .unwrap_or(0)
                                .min(1_048_576);
                            if let Ok(mut heap) = self.class_heap.lock() {
                                if let Some((m, vec)) = heap.objects.get_mut(&h).and_then(|o| o.arrays.get_mut(member)) {
                                    m.depth1 = size;
                                    m.is_dynamic = true;
                                    *vec = vec![Logic4Val::ZERO; size];
                                }
                            }
                            return true;
                        }
                        ProcExpr::Ident(src) => {
                            let src_full = format!("{inst_path}.{src}");
                            if let Some(src_vals) = self.arrays.get(&src_full).cloned() {
                                if let Ok(mut heap) = self.class_heap.lock() {
                                    if let Some((m, vec)) = heap.objects.get_mut(&h).and_then(|o| o.arrays.get_mut(member)) {
                                        m.depth1 = src_vals.len();
                                        m.is_dynamic = true;
                                        *vec = src_vals;
                                    }
                                }
                                return true;
                            }
                        }
                        _ => {}
                    }
                }
            }
        }
        }
        if self.arrays.is_empty() {
            return false;
        }
        let full = format!("{inst_path}.{name}");
        if !self.arrays.contains_key(&full) {
            return false;
        }

        let meta = self.array_meta.get(&full).copied();
        let elem_width = meta.map(|m| m.elem_width).unwrap_or(32).clamp(1, 64);
        let is_real = meta.map(|m| m.is_real).unwrap_or(false);
        let max_len = meta.and_then(|m| m.max_len);
        let truncate_q = |vals: &mut Vec<Logic4Val>| {
            if let Some(ml) = max_len {
                if vals.len() > ml {
                    vals.truncate(ml);
                }
            }
        };
        match expr {
            ProcExpr::Concat(parts) if parts.is_empty() => {
                self.arrays.insert(full.clone(), Vec::new());
                self.string_arrays.insert(full, HashMap::new());
                true
            }
            ProcExpr::Concat(parts) => {
                if self.string_arrays.contains_key(&full)
                    || meta.is_some_and(|m| m.is_string)
                    || parts.iter().any(|p| self.is_string_expr(inst_path, locals, p))
                {
                    let mut map = HashMap::new();
                    let limit = max_len.unwrap_or(parts.len()).min(parts.len());
                    for (idx, p) in parts.iter().take(limit).enumerate() {
                        map.insert(idx, self.eval_string(inst_path, locals, p));
                    }
                    self.string_arrays.insert(full.clone(), map);
                    self.arrays.insert(full, vec![Logic4Val::ZERO; limit]);
                } else {
                    let mut values: Vec<Logic4Val> = parts
                        .iter()
                        .map(|p| {
                            if is_real {
                                Logic4Val::from_u64(self.eval_real(inst_path, locals, p).to_bits())
                            } else {
                                mask_to_width(self.eval_expr(inst_path, locals, p), elem_width)
                            }
                        })
                        .collect();
                    truncate_q(&mut values);
                    self.arrays.insert(full.clone(), values);
                    self.string_arrays.remove(&full);
                }
                true
            }
            ProcExpr::RepeatConcat { count, parts } => {
                let n = self.eval_expr(inst_path, locals, count).aval.min(1_048_576) as usize;
                let mut values = Vec::with_capacity(n.saturating_mul(parts.len()));
                for _ in 0..n {
                    for p in parts {
                        if is_real {
                            values.push(Logic4Val::from_u64(
                                self.eval_real(inst_path, locals, p).to_bits(),
                            ));
                        } else {
                            values.push(mask_to_width(
                                self.eval_expr(inst_path, locals, p),
                                elem_width,
                            ));
                        }
                    }
                }
                truncate_q(&mut values);
                self.arrays.insert(full.clone(), values);
                self.string_arrays.remove(&full);
                true
            }
            ProcExpr::Call { name, args } if name == "$new_array" => {
                let size = args
                    .first()
                    .map(|e| self.eval_expr(inst_path, locals, e).aval as usize)
                    .unwrap_or(0)
                    .min(1_048_576);
                let is_two_state = meta.is_some_and(|m| m.is_two_state);
                let default_elem = if is_real || is_two_state {
                    Logic4Val::ZERO
                } else {
                    mask_to_width(Logic4Val::new(!0u64, !0u64), elem_width)
                };
                let mut values = vec![default_elem; size];
                if let Some(initializer) = args.get(1) {
                    if meta.is_some_and(|m| m.is_string)
                        || self.is_string_expr(inst_path, locals, initializer)
                    {
                        let mut map = HashMap::new();
                        match initializer {
                            ProcExpr::Ident(source_name) => {
                                let source_full = format!("{inst_path}.{source_name}");
                                if let Some(src_map) = self.string_arrays.get(&source_full) {
                                    for i in 0..size {
                                        if let Some(s) = src_map.get(&i) {
                                            map.insert(i, s.clone());
                                        }
                                    }
                                }
                            }
                            ProcExpr::Concat(parts) => {
                                for (i, p) in parts.iter().take(size).enumerate() {
                                    map.insert(i, self.eval_string(inst_path, locals, p));
                                }
                            }
                            _ => {
                                let s = self.eval_string(inst_path, locals, initializer);
                                for i in 0..size {
                                    map.insert(i, s.clone());
                                }
                            }
                        }
                        self.string_arrays.insert(full.clone(), map);
                        self.arrays.insert(full, values);
                        return true;
                    }
                    match initializer {
                        ProcExpr::Ident(source_name) => {
                            let source_full = format!("{inst_path}.{source_name}");
                            if let Some(source) = self.arrays.get(&source_full) {
                                for (dst, src) in values.iter_mut().zip(source.iter()) {
                                    *dst = if is_real {
                                        *src
                                    } else {
                                        mask_to_width(*src, elem_width)
                                    };
                                }
                            }
                        }
                        ProcExpr::Concat(parts) => {
                            for (dst, part) in values.iter_mut().zip(parts.iter()) {
                                *dst = if is_real {
                                    Logic4Val::from_u64(
                                        self.eval_real(inst_path, locals, part).to_bits(),
                                    )
                                } else {
                                    mask_to_width(
                                        self.eval_expr(inst_path, locals, part),
                                        elem_width,
                                    )
                                };
                            }
                        }
                        _ => {
                            let fill = if is_real {
                                Logic4Val::from_u64(
                                    self.eval_real(inst_path, locals, initializer).to_bits(),
                                )
                            } else {
                                mask_to_width(
                                    self.eval_expr(inst_path, locals, initializer),
                                    elem_width,
                                )
                            };
                            values.fill(fill);
                        }
                    }
                }
                self.arrays.insert(full.clone(), values);
                self.string_arrays.remove(&full);
                true
            }
            ProcExpr::Call { name: cname, .. } => {
                let mod_name = self.module_name_for_inst(inst_path);
                let is_darr_ret = self
                    .system
                    .modules
                    .get(mod_name)
                    .and_then(|m| m.callables.get(cname))
                    .map(|c| c.return_is_darray)
                    .unwrap_or(false);
                if is_darr_ret {
                    let _ = self.eval_expr(inst_path, locals, expr);
                    if let Some(mut vals) = self.fn_ret_darray.lock().ok().and_then(|mut g| g.take()) {
                        truncate_q(&mut vals);
                        self.arrays.insert(full.clone(), vals);
                        self.string_arrays.remove(&full);
                        return true;
                    }
                }
                false
            }
            ProcExpr::Ident(source_name) => {
                if let Some((recv_path, member)) = source_name.rsplit_once('.') {
                    if let Some((h, _)) = self.resolve_object_chain(inst_path, locals, recv_path) {
                        let cls_arr = self
                            .class_heap
                            .lock()
                            .ok()
                            .and_then(|heap| heap.objects.get(&h).and_then(|o| o.arrays.get(member).map(|(_, v)| v.clone())));
                        if let Some(mut source) = cls_arr {
                            truncate_q(&mut source);
                            self.arrays.insert(full, source);
                            return true;
                        }
                    }
                }
                let source_full = format!("{inst_path}.{source_name}");
                if let Some(mut source) = self.arrays.get(&source_full).cloned() {
                    truncate_q(&mut source);
                    let keep_len = source.len();
                    self.arrays.insert(full.clone(), source);
                    if let Some(src_str_map) = self.string_arrays.get(&source_full).cloned() {
                        let filtered: HashMap<usize, String> = src_str_map
                            .into_iter()
                            .filter(|(k, _)| *k < keep_len)
                            .collect();
                        self.string_arrays.insert(full, filtered);
                    }
                    true
                } else {
                    false
                }
            }
            _ => false,
        }
    }

    fn expr_bit_width(
        &self,
        inst_path: &str,
        locals: &HashMap<String, i64>,
        expr: &ProcExpr,
    ) -> u32 {
        match expr {
            ProcExpr::Literal { width, .. } => (*width).clamp(1, 64),
            ProcExpr::WideLiteral { width, .. } => (*width).clamp(1, 64),
            ProcExpr::StrLiteral(s) => ((s.len() * 8) as u32).clamp(8, 64),
            ProcExpr::StrMethod { method, .. } => {
                if matches!(method.as_str(), "len" | "atoi" | "atohex" | "atobin" | "atooct" | "getc") {
                    32
                } else {
                    64
                }
            }
            ProcExpr::EnumMethod { .. } => 32,
            ProcExpr::RealLiteral(_)
            | ProcExpr::RealCast(_)
            | ProcExpr::NewObj { .. }
            | ProcExpr::TimeFn { .. } => 64,
            ProcExpr::Ident(n) => {
                if !locals.is_empty() && locals.contains_key(n) {
                    return 32;
                }
                if !self.string_vars.is_empty() {
                    if let Some(s) = self.string_vars.get(&format!("{inst_path}.{n}")) {
                        return s.len().saturating_mul(8).clamp(8, 64) as u32;
                    }
                }
                if self.fn_string_args_active.load(Ordering::Relaxed) > 0 {
                    if let Some(w) = self
                        .fn_string_args
                        .lock()
                        .ok()
                        .and_then(|m| m.get(&format!("{inst_path}.{n}")).map(|s| s.len()))
                    {
                        return w.saturating_mul(8).clamp(8, 64) as u32;
                    }
                }
                if self.has_classes {
                    if let Some((_, w, _, _)) = self.read_class_field_meta(inst_path, locals, n) {
                        return w.clamp(1, 64);
                    }
                }
                self.resolve_net_width(inst_path, n)
            }
            ProcExpr::BitSelect { name, .. } => {
                if !self.string_vars.is_empty()
                    || self.fn_string_args_active.load(Ordering::Relaxed) > 0
                {
                    let key = format!("{inst_path}.{name}");
                    if self.string_vars.contains_key(&key)
                        || self
                            .fn_string_args
                            .lock()
                            .map(|m| m.contains_key(&key))
                            .unwrap_or(false)
                    {
                        return 8;
                    }
                }
                1
            }
            ProcExpr::PartSelect { msb, lsb, .. } => ((*msb).abs_diff(*lsb) + 1).min(64) as u32,
            ProcExpr::IndexedPartSelect { width, .. } => {
                self.eval_expr(inst_path, locals, width).aval.clamp(1, 64) as u32
            }
            ProcExpr::ArrayIndex { name, index, index2 } => {
                let full = format!("{inst_path}.{name}");
                if let Some(map) = self.string_arrays.get(&full) {
                    let idx = self.eval_expr(inst_path, locals, index).aval as usize;
                    if let Some(s) = map.get(&idx) {
                        return (s.len().saturating_mul(8)).clamp(8, 64) as u32;
                    }
                }
                if let Some(meta) = self.array_meta.get(&full) {
                    return if meta.depth2 == 0 && index2.is_some() {
                        1
                    } else {
                        meta.elem_width
                    };
                }
                if let Some((h, _)) = self.active_this() {
                    if let Some(meta) = self
                        .class_heap
                        .lock()
                        .ok()
                        .and_then(|heap| heap.objects.get(&h).and_then(|o| o.arrays.get(name).map(|(m, _)| *m)))
                    {
                        return if meta.depth2 == 0 && index2.is_some() {
                            1
                        } else {
                            meta.elem_width
                        };
                    }
                }
                32
            }
            ProcExpr::Concat(parts) => parts
                .iter()
                .map(|p| self.expr_bit_width(inst_path, locals, p))
                .sum::<u32>()
                .clamp(1, 64),
            ProcExpr::RepeatConcat { count, parts } => {
                let n = self.eval_expr(inst_path, locals, count).aval.min(64) as u32;
                let unit_w: u32 = parts
                    .iter()
                    .map(|p| self.expr_bit_width(inst_path, locals, p))
                    .sum();
                unit_w.saturating_mul(n).clamp(1, 64)
            }
            ProcExpr::Clog2(_) | ProcExpr::BitsFn(_) | ProcExpr::Random { .. } => 32,
            ProcExpr::CastSigned { expr, .. } => self.expr_bit_width(inst_path, locals, expr),
            ProcExpr::WidthCast { width, .. } => (*width).clamp(1, 64),
            ProcExpr::ExprBitSelect { .. } => 1,
            ProcExpr::ExprPartSelect { msb, lsb, .. } => ((*msb).abs_diff(*lsb) + 1).min(64) as u32,
            ProcExpr::IncDec { name, .. } => {
                self.expr_bit_width(inst_path, locals, &ProcExpr::Ident(name.clone()))
            }
            ProcExpr::Call { name, .. } => {
                if matches!(name.as_str(), "$isunknown" | "$onehot" | "$onehot0") {
                    return 1;
                }
                if matches!(name.as_str(), "$countones" | "$countbits") {
                    return 32;
                }
                let mod_name = self.module_name_for_inst(inst_path);
                self.system
                    .modules
                    .get(mod_name)
                    .and_then(|m| m.callables.get(name))
                    .map(|c| c.return_width.clamp(1, 64))
                    .unwrap_or(32)
            }
            ProcExpr::Unary { op, expr } => match op {
                UnaryOp::Not
                | UnaryOp::RedAnd
                | UnaryOp::RedNand
                | UnaryOp::RedOr
                | UnaryOp::RedNor
                | UnaryOp::RedXor
                | UnaryOp::RedXnor => 1,
                UnaryOp::Plus | UnaryOp::BitNot | UnaryOp::Neg => {
                    self.expr_bit_width(inst_path, locals, expr)
                }
            },
            ProcExpr::Binary { op, lhs, rhs } => match op {
                BinaryOp::Eq
                | BinaryOp::Neq
                | BinaryOp::CaseEq
                | BinaryOp::CaseNeq
                | BinaryOp::WildEq
                | BinaryOp::WildNeq
                | BinaryOp::Lt
                | BinaryOp::Le
                | BinaryOp::Gt
                | BinaryOp::Ge
                | BinaryOp::LogAnd
                | BinaryOp::LogOr
                | BinaryOp::Equiv => 1,
                BinaryOp::Shl | BinaryOp::Shr | BinaryOp::AShr => {
                    self.expr_bit_width(inst_path, locals, lhs)
                }
                _ => self
                    .expr_bit_width(inst_path, locals, lhs)
                    .max(self.expr_bit_width(inst_path, locals, rhs)),
            },
            ProcExpr::Ternary {
                then_expr,
                else_expr,
                ..
            } => self
                .expr_bit_width(inst_path, locals, then_expr)
                .max(self.expr_bit_width(inst_path, locals, else_expr)),
        }
    }

    fn expr_is_signed(
        &self,
        inst_path: &str,
        locals: &HashMap<String, i64>,
        expr: &ProcExpr,
    ) -> bool {
        match expr {
            ProcExpr::Literal { is_signed, .. } | ProcExpr::WideLiteral { is_signed, .. } => *is_signed,
            ProcExpr::RealLiteral(_) | ProcExpr::RealCast(_) => true,
            ProcExpr::TimeFn { is_realtime } => *is_realtime,
            ProcExpr::Ident(n) => {
                if !locals.is_empty() && locals.contains_key(n) {
                    return true;
                }
                let in_fn = if self.fn_call_depth.load(Ordering::Relaxed) > 0 {
                    if let Ok(frames) = self.fn_call_frames.lock() {
                        if let Some(frame) = frames.last() {
                            if let Some((_, _, s)) = frame.vars.get(n) {
                                return *s || frame.real_vars.contains(n);
                            }
                            true
                        } else {
                            false
                        }
                    } else {
                        false
                    }
                } else {
                    false
                };
                if !in_fn && !self.call_frames.is_empty() {
                    if let Some(frame) = self.call_frames.last() {
                        if let Some((_, _, s)) = frame.vars.get(n) {
                            return *s || frame.real_vars.contains(n);
                        }
                    }
                }
                if self.has_classes {
                    if let Some((_, _, _, s)) = self.read_class_field_meta(inst_path, locals, n) {
                        return s;
                    }
                }
                if let Some(id) = self.resolve_net_id_scoped(inst_path, n) {
                    return self.net_signed.get(id.0 as usize).copied().unwrap_or(false);
                }
                let mod_name = self.module_name_for_inst(inst_path);
                if let Some(m) = self.system.modules.get(mod_name) {
                    if let Some(sig) = m.signals.iter().find(|s| s.name == *n) {
                        return sig.is_signed;
                    }
                    if self.has_real_params && m.real_parameters.contains_key(n) {
                        return true;
                    }
                    if let Some(&(_, _, _, s)) = m.parameters_4state.get(n) {
                        return s;
                    }
                    if m.parameters.contains_key(n) || m.enum_constants.contains_key(n) {
                        return true;
                    }
                }
                false
            }
            ProcExpr::CastSigned { is_signed, .. } => *is_signed,
            ProcExpr::WidthCast { is_signed, expr, .. } => {
                is_signed.unwrap_or_else(|| self.expr_is_signed(inst_path, locals, expr))
            }
            ProcExpr::ExprBitSelect { .. } | ProcExpr::ExprPartSelect { .. } => false,
            ProcExpr::ArrayIndex { name, .. } => {
                let full = format!("{inst_path}.{name}");
                if let Some(m) = self.array_meta.get(&full) {
                    return m.is_signed;
                }
                if let Some((h, _)) = self.active_this() {
                    let arr_name = name.rsplit_once('.').map(|(_, m)| m).unwrap_or(name);
                    if let Ok(heap) = self.class_heap.lock() {
                        if let Some((m, _)) = heap.objects.get(&h).and_then(|o| o.arrays.get(arr_name)) {
                            return m.is_signed;
                        }
                    }
                }
                false
            }
            ProcExpr::IncDec { name, .. } => {
                self.expr_is_signed(inst_path, locals, &ProcExpr::Ident(name.clone()))
            }
            ProcExpr::Random { unsigned } => !*unsigned,
            ProcExpr::Unary { op, expr } => match op {
                UnaryOp::Plus | UnaryOp::BitNot | UnaryOp::Neg => {
                    self.expr_is_signed(inst_path, locals, expr)
                }
                _ => false,
            },
            ProcExpr::Binary { op, lhs, rhs } => match op {
                BinaryOp::Shl | BinaryOp::Shr | BinaryOp::AShr => {
                    self.expr_is_signed(inst_path, locals, lhs)
                }
                BinaryOp::Eq
                | BinaryOp::Neq
                | BinaryOp::CaseEq
                | BinaryOp::CaseNeq
                | BinaryOp::WildEq
                | BinaryOp::WildNeq
                | BinaryOp::Lt
                | BinaryOp::Le
                | BinaryOp::Gt
                | BinaryOp::Ge
                | BinaryOp::LogAnd
                | BinaryOp::LogOr
                | BinaryOp::Equiv => false,
                _ => {
                    self.expr_is_signed(inst_path, locals, lhs)
                        && self.expr_is_signed(inst_path, locals, rhs)
                }
            },
            ProcExpr::Ternary {
                then_expr,
                else_expr,
                ..
            } => {
                self.expr_is_signed(inst_path, locals, then_expr)
                    && self.expr_is_signed(inst_path, locals, else_expr)
            }
            _ => false,
        }
    }

    fn resolve_arg_expr<'a>(
        args: &'a [ProcExpr],
        idx: usize,
        arg_decl: &'a CallableArg,
    ) -> Option<&'a ProcExpr> {
        match args.get(idx) {
            Some(ProcExpr::Ident(n)) if n == "__sv_default_arg__" => arg_decl.default_expr.as_ref(),
            Some(e) => Some(e),
            None => arg_decl.default_expr.as_ref(),
        }
    }

    fn find_class_def(&self, inst_path: &str, class_name: &str) -> Option<&ClassDef> {
        let mod_name = self.module_name_for_inst(inst_path);
        if let Some(cdef) = self
            .system
            .modules
            .get(mod_name)
            .and_then(|m| m.classes.get(class_name))
        {
            return Some(cdef);
        }
        self.system
            .modules
            .values()
            .find_map(|m| m.classes.get(class_name))
    }

    fn class_hierarchy(&self, inst_path: &str, class_name: &str) -> Vec<&ClassDef> {
        let mut chain = Vec::new();
        let mut cur = Some(class_name);
        for _ in 0..32 {
            let Some(cn) = cur else { break };
            let Some(cdef) = self.find_class_def(inst_path, cn) else {
                break;
            };
            chain.push(cdef);
            cur = cdef.base_class.as_deref();
        }
        chain.reverse();
        chain
    }

    fn find_static_field_owner(
        &self,
        inst_path: &str,
        class_name: &str,
        field_name: &str,
    ) -> Option<(String, frontend::procedural::ClassFieldDecl)> {
        for cdef in self.class_hierarchy(inst_path, class_name).into_iter().rev() {
            if let Some(f) = cdef.fields.iter().find(|f| f.is_static && f.name == field_name) {
                return Some((cdef.name.clone(), f.clone()));
            }
        }
        None
    }

    fn active_this(&self) -> Option<(u64, String)> {
        if !self.has_classes {
            return None;
        }
        self.class_heap
            .lock()
            .ok()
            .and_then(|h| h.obj_stack.last().cloned())
            .filter(|(handle, _)| *handle != 0)
    }

    fn resolve_var_class_type(
        &self,
        inst_path: &str,
        locals: &HashMap<String, i64>,
        var_name: &str,
    ) -> Option<String> {
        if let Some((recv_path, field)) = var_name.rsplit_once('.') {
            if let Some((_, cls)) = self.resolve_object_chain(inst_path, locals, recv_path) {
                return self
                    .class_hierarchy(inst_path, &cls)
                    .into_iter()
                    .rev()
                    .find_map(|cdef| {
                        cdef.fields
                            .iter()
                            .find(|f| f.name == field)
                            .and_then(|f| f.class_type.clone())
                    });
            }
            return None;
        }
        if let Ok(frames) = self.fn_call_frames.lock() {
            if let Some(f) = frames.last() {
                if let Some(ct) = f.class_vars.get(var_name) {
                    return Some(ct.clone());
                }
            }
        }
        if let Some(f) = self.call_frames.last() {
            if let Some(ct) = f.class_vars.get(var_name) {
                return Some(ct.clone());
            }
        }
        if let Some((handle, _)) = self.active_this() {
            let inst_cls = self
                .class_heap
                .lock()
                .ok()
                .and_then(|h| h.objects.get(&handle).map(|o| o.class_name.clone()));
            if let Some(cls) = inst_cls {
                for cdef in self.class_hierarchy(inst_path, &cls).into_iter().rev() {
                    if let Some(f) = cdef.fields.iter().find(|f| f.name == var_name) {
                        if let Some(ref ct) = f.class_type {
                            return Some(ct.clone());
                        }
                    }
                }
            }
        }
        let mod_name = self.module_name_for_inst(inst_path);
        self.system
            .modules
            .get(mod_name)
            .and_then(|m| m.class_vars.get(var_name).cloned())
    }

    fn resolve_object_chain(
        &self,
        inst_path: &str,
        locals: &HashMap<String, i64>,
        path: &str,
    ) -> Option<(u64, String)> {
        let mut parts = path.split('.');
        let first = parts.next()?;
        let (mut handle, mut cls) = if first == "this" {
            let (h, active_cls) = self.active_this()?;
            let inst_cls = self
                .class_heap
                .lock()
                .ok()
                .and_then(|heap| heap.objects.get(&h).map(|o| o.class_name.clone()))
                .unwrap_or(active_cls);
            (h, inst_cls)
        } else if let Some(decl_cls) = self.resolve_var_class_type(inst_path, locals, first) {
            let h = self
                .eval_expr(inst_path, locals, &ProcExpr::Ident(first.to_string()))
                .aval;
            let dyn_cls = if h != 0 {
                self.class_heap
                    .lock()
                    .ok()
                    .and_then(|heap| heap.objects.get(&h).map(|o| o.class_name.clone()))
                    .unwrap_or(decl_cls)
            } else {
                decl_cls
            };
            (h, dyn_cls)
        } else {
            return None;
        };

        for seg in parts {
            let decl_cls = self
                .class_hierarchy(inst_path, &cls)
                .into_iter()
                .rev()
                .find_map(|cdef| {
                    cdef.fields
                        .iter()
                        .find(|f| f.name == seg)
                        .and_then(|f| f.class_type.clone())
                })?;
            let next_h = if handle != 0 {
                self.class_heap
                    .lock()
                    .ok()
                    .and_then(|heap| {
                        heap.objects
                            .get(&handle)
                            .and_then(|o| o.fields.get(seg).map(|(v, _, _, _)| v.aval))
                    })
                    .unwrap_or(0)
            } else {
                0
            };
            let dyn_cls = if next_h != 0 {
                self.class_heap
                    .lock()
                    .ok()
                    .and_then(|heap| heap.objects.get(&next_h).map(|o| o.class_name.clone()))
                    .unwrap_or(decl_cls)
            } else {
                decl_cls
            };
            handle = next_h;
            cls = dyn_cls;
        }
        Some((handle, cls))
    }

    fn target_base_name(target: &AssignTarget) -> Option<&str> {
        match target {
            AssignTarget::Signal(n)
            | AssignTarget::ArrayIndex { name: n, .. }
            | AssignTarget::BitSelect { name: n, .. }
            | AssignTarget::PartSelect { name: n, .. }
            | AssignTarget::IndexedPartSelect { name: n, .. } => Some(n.as_str()),
            AssignTarget::Concat(_) => None,
        }
    }

    fn contains_super_new(stmts: &[ProcStmt]) -> bool {
        for s in stmts {
            match s {
                ProcStmt::CallTask { name, .. } if name == "super.new" => return true,
                ProcStmt::IfElse {
                    then_body,
                    else_body,
                    ..
                } => {
                    if Self::contains_super_new(then_body) || Self::contains_super_new(else_body) {
                        return true;
                    }
                }
                ProcStmt::Case { arms, .. } => {
                    if arms.iter().any(|(_, b)| Self::contains_super_new(b)) {
                        return true;
                    }
                }
                ProcStmt::ForLoop { body, .. }
                | ProcStmt::Repeat { body, .. }
                | ProcStmt::WhileWait { body, .. } => {
                    if Self::contains_super_new(body) {
                        return true;
                    }
                }
                _ => {}
            }
        }
        false
    }

    fn eval_new_object(
        &self,
        inst_path: &str,
        locals: &HashMap<String, i64>,
        class_type: Option<&str>,
        args: &[ProcExpr],
        copy_of: Option<&ProcExpr>,
    ) -> u64 {
        if let Some(copy_expr) = copy_of {
            let src_h = self.eval_expr(inst_path, locals, copy_expr).aval;
            if src_h != 0 {
                if let Ok(mut heap) = self.class_heap.lock() {
                    if let Some(cloned) = heap.objects.get(&src_h).cloned() {
                        let new_h = heap.next_handle.max(1);
                        heap.next_handle = new_h + 1;
                        heap.objects.insert(new_h, cloned);
                        return new_h;
                    }
                }
            }
            return 0;
        }
        let Some(cname) = class_type else {
            return 0;
        };
        let chain: Vec<ClassDef> = self
            .class_hierarchy(inst_path, cname)
            .into_iter()
            .cloned()
            .collect();
        if chain.is_empty() {
            return 0;
        }
        let mut fields = HashMap::new();
        let mut strings = HashMap::new();
        let mut arrays = HashMap::new();
        for cdef in &chain {
            for f in &cdef.fields {
                if f.is_static {
                    continue;
                }
                let w = f.width.clamp(1, 64);
                let def_v = if f.is_two_state {
                    Logic4Val::ZERO
                } else {
                    mask_to_width(Logic4Val::X, w)
                };
                if f.is_string {
                    strings.insert(f.name.clone(), String::new());
                } else if let Some((lo1, d1, lo2, d2)) = f.array_dims {
                    let is_dyn = d1 == 0;
                    let total = if is_dyn {
                        0
                    } else {
                        d1.max(1).saturating_mul(d2.max(1)).min(1_048_576)
                    };
                    let meta = ArrayMeta {
                        lo1,
                        depth1: d1,
                        is_dynamic: is_dyn,
                        lo2,
                        depth2: d2,
                        elem_width: w,
                        is_signed: f.is_signed,
                        is_real: f.is_real,
                        is_queue: false,
                        max_len: None,
                        is_string: false,
                        left_idx: lo1,
                        right_idx: if is_dyn { -1 } else { lo1 + (d1 as i64) - 1 },
                        is_two_state: f.is_two_state,
                    };
                    arrays.insert(f.name.clone(), (meta, vec![def_v; total]));
                } else {
                    fields.insert(f.name.clone(), (def_v, w, f.is_two_state, f.is_signed));
                }
            }
        }
        let handle = {
            let mut heap = self.class_heap.lock().unwrap();
            let h = heap.next_handle.max(1);
            heap.next_handle = h + 1;
            heap.objects.insert(
                h,
                ClassInstance {
                    class_name: cname.to_string(),
                    fields,
                    strings,
                    arrays,
                },
            );
            heap.obj_stack.push((h, cname.to_string()));
            h
        };

        for cdef in &chain {
            for f in &cdef.fields {
                if f.is_static {
                    continue;
                }
                let Some(ref ie) = f.init_expr else {
                    continue;
                };
                if f.is_string {
                    let s = self.eval_string(inst_path, locals, ie);
                    if let Ok(mut heap) = self.class_heap.lock() {
                        if let Some(inst) = heap.objects.get_mut(&handle) {
                            inst.strings.insert(f.name.clone(), s);
                        }
                    }
                } else if let ProcExpr::NewObj {
                    class_type: sub_ct,
                    args: sub_args,
                    copy_of: sub_copy,
                } = ie
                {
                    let sub_h = self.eval_new_object(
                        inst_path,
                        locals,
                        sub_ct.as_deref().or(f.class_type.as_deref()),
                        sub_args,
                        sub_copy.as_deref(),
                    );
                    if let Ok(mut heap) = self.class_heap.lock() {
                        if let Some(inst) = heap.objects.get_mut(&handle) {
                            let w = f.width.clamp(1, 64);
                            inst.fields.insert(
                                f.name.clone(),
                                (Logic4Val::from_u64(sub_h), w, f.is_two_state, f.is_signed),
                            );
                        }
                    }
                } else {
                    let v = self.eval_expr(inst_path, locals, ie);
                    if let Ok(mut heap) = self.class_heap.lock() {
                        if let Some(inst) = heap.objects.get_mut(&handle) {
                            let w = f.width.clamp(1, 64);
                            inst.fields.insert(
                                f.name.clone(),
                                (mask_to_width(v, w), w, f.is_two_state, f.is_signed),
                            );
                        }
                    }
                }
            }
        }

        if let Ok(mut heap) = self.class_heap.lock() {
            heap.obj_stack.pop();
        }
        self.run_class_constructor(inst_path, locals, handle, cname, args);
        handle
    }

    fn run_class_constructor(
        &self,
        inst_path: &str,
        locals: &HashMap<String, i64>,
        handle: u64,
        cname: &str,
        args: &[ProcExpr],
    ) {
        let Some(cdef) = self.find_class_def(inst_path, cname).cloned() else {
            return;
        };
        if let Some(ctor) = cdef.methods.get("new") {
            if !Self::contains_super_new(&ctor.body) {
                if let Some(ref base) = cdef.base_class {
                    self.run_class_constructor(
                        inst_path,
                        locals,
                        handle,
                        base,
                        &cdef.base_new_args,
                    );
                }
            }
            if let Ok(mut heap) = self.class_heap.lock() {
                heap.obj_stack.push((handle, cdef.name.clone()));
            }
            let _ = self.eval_callable_decl(inst_path, locals, ctor, args);
            if let Ok(mut heap) = self.class_heap.lock() {
                heap.obj_stack.pop();
            }
        } else if let Some(ref base) = cdef.base_class {
            let base_args = if !cdef.base_new_args.is_empty() {
                cdef.base_new_args.as_slice()
            } else {
                args
            };
            self.run_class_constructor(inst_path, locals, handle, base, base_args);
        }
    }

    fn read_class_field_is_real(
        &self,
        inst_path: &str,
        locals: &HashMap<String, i64>,
        name: &str,
    ) -> bool {
        if let Some((recv_path, member)) = name.rsplit_once('.') {
            if let Some((_, cls)) = self.resolve_object_chain(inst_path, locals, recv_path) {
                return self
                    .class_hierarchy(inst_path, &cls)
                    .into_iter()
                    .rev()
                    .find_map(|cdef| {
                        cdef.fields
                            .iter()
                            .find(|f| f.name == member)
                            .map(|f| f.is_real)
                    })
                    .unwrap_or(false);
            }
            return false;
        }
        if let Some((_, active_cls)) = self.active_this() {
            return self
                .class_hierarchy(inst_path, &active_cls)
                .into_iter()
                .rev()
                .find_map(|cdef| {
                    cdef.fields
                        .iter()
                        .find(|f| f.name == name)
                        .map(|f| f.is_real)
                })
                .unwrap_or(false);
        }
        false
    }

    fn is_real_expr(
        &self,
        inst_path: &str,
        locals: &HashMap<String, i64>,
        expr: &ProcExpr,
    ) -> bool {
        match expr {
            ProcExpr::RealLiteral(_)
            | ProcExpr::RealCast(_)
            | ProcExpr::TimeFn { is_realtime: true } => true,
            ProcExpr::StrMethod { method, .. } if method == "atoreal" => true,
            ProcExpr::Ident(n) => {
                let in_fn = if self.fn_call_depth.load(Ordering::Relaxed) > 0 {
                    if let Ok(frames) = self.fn_call_frames.lock() {
                        if let Some(frame) = frames.last() {
                            if frame.real_vars.contains(n) {
                                return true;
                            }
                            if frame.vars.contains_key(n) {
                                return false;
                            }
                            true
                        } else {
                            false
                        }
                    } else {
                        false
                    }
                } else {
                    false
                };
                if !in_fn && !self.call_frames.is_empty() {
                    if let Some(frame) = self.call_frames.last() {
                        if frame.real_vars.contains(n) {
                            return true;
                        }
                        if frame.vars.contains_key(n) {
                            return false;
                        }
                    }
                }
                if self.has_classes && self.read_class_field_is_real(inst_path, locals, n) {
                    return true;
                }
                if !self.real_nets.is_empty() {
                    if let Some(id) = self.resolve_net_id_scoped(inst_path, n) {
                        if let Some(full) = self.id_to_name.get(id.0 as usize) {
                            if self.real_nets.contains(full) {
                                return true;
                            }
                        }
                    }
                    if self.real_nets.contains(&format!("{inst_path}.{n}")) {
                        return true;
                    }
                }
                if self.has_real_params {
                    let mod_name = self.module_name_for_inst(inst_path);
                    return self
                        .system
                        .modules
                        .get(mod_name)
                        .map(|m| m.real_parameters.contains_key(n))
                        .unwrap_or(false);
                }
                false
            }
            ProcExpr::Call { name, .. } => {
                if matches!(name.as_str(), "$realtime" | "$itor" | "$bitstoreal") {
                    return true;
                }
                if self.has_classes {
                    if let Some((_, _, cd)) = self.resolve_class_method(inst_path, locals, name) {
                        return cd.return_is_real;
                    }
                }
                let mod_name = self.module_name_for_inst(inst_path);
                self.system
                    .modules
                    .get(mod_name)
                    .and_then(|m| m.callables.get(name))
                    .map(|c| c.return_is_real)
                    .unwrap_or(false)
            }
            ProcExpr::Unary { op, expr } => {
                matches!(op, UnaryOp::Plus | UnaryOp::Neg)
                    && self.is_real_expr(inst_path, locals, expr)
            }
            ProcExpr::Binary { op, lhs, rhs } => {
                matches!(
                    op,
                    BinaryOp::Add
                        | BinaryOp::Sub
                        | BinaryOp::Mul
                        | BinaryOp::Div
                        | BinaryOp::Mod
                        | BinaryOp::Pow
                ) && (self.is_real_expr(inst_path, locals, lhs)
                    || self.is_real_expr(inst_path, locals, rhs))
            }
            ProcExpr::ArrayIndex { name, .. } => {
                if self.fn_call_depth.load(Ordering::Relaxed) > 0 {
                    if let Ok(frames) = self.fn_call_frames.lock() {
                        if let Some(frame) = frames.last() {
                            if let Some((_, _, is_r)) = frame.arrays.get(name) {
                                return *is_r;
                            }
                        }
                    }
                }
                if !self.array_meta.is_empty() {
                    if let Some(m) = self.array_meta.get(&format!("{inst_path}.{name}")) {
                        return m.is_real;
                    }
                }
                if self.has_classes {
                    if let Some((h, _)) = self.active_this() {
                        let arr_name = name.rsplit_once('.').map(|(_, m)| m).unwrap_or(name);
                        if let Ok(heap) = self.class_heap.lock() {
                            if let Some((m, _)) = heap.objects.get(&h).and_then(|o| o.arrays.get(arr_name)) {
                                return m.is_real;
                            }
                        }
                    }
                }
                false
            }
            ProcExpr::Ternary {
                then_expr,
                else_expr,
                ..
            } => {
                self.is_real_expr(inst_path, locals, then_expr)
                    || self.is_real_expr(inst_path, locals, else_expr)
            }
            _ => false,
        }
    }

    fn eval_real(
        &self,
        inst_path: &str,
        locals: &HashMap<String, i64>,
        expr: &ProcExpr,
    ) -> f64 {
        if let ProcExpr::RealLiteral(f) = expr {
            return *f;
        }
        if let ProcExpr::RealCast(inner) = expr {
            return self.eval_real(inst_path, locals, inner);
        }
        if let ProcExpr::Call { name, args } = expr {
            if name == "$itor" {
                return args
                    .first()
                    .map(|a| self.eval_real(inst_path, locals, a))
                    .unwrap_or(0.0);
            }
            if name == "$bitstoreal" {
                return args
                    .first()
                    .map(|a| f64::from_bits(self.eval_expr(inst_path, locals, a).aval))
                    .unwrap_or(0.0);
            }
        }
        if let ProcExpr::StrMethod { recv, method, args } = expr {
            if method == "atoreal" {
                return self
                    .eval_str_method(inst_path, locals, recv, method, args)
                    .trim()
                    .parse::<f64>()
                    .unwrap_or(0.0);
            }
        }
        if self.is_real_expr(inst_path, locals, expr) {
            return f64::from_bits(self.eval_expr(inst_path, locals, expr).aval);
        }
        let v = self.eval_expr(inst_path, locals, expr);
        let w = self.expr_bit_width(inst_path, locals, expr).clamp(1, 64);
        let mask = width_mask(w);
        let known_a = v.aval & !v.bval & mask;
        let is_signed = self.expr_is_signed(inst_path, locals, expr);
        let sign_bit = 1u64 << (w - 1);
        if is_signed && (v.bval & sign_bit) == 0 {
            sign_extend_i64(known_a, w) as f64
        } else {
            known_a as f64
        }
    }

    fn read_class_field_meta(
        &self,
        inst_path: &str,
        locals: &HashMap<String, i64>,
        name: &str,
    ) -> Option<(Logic4Val, u32, bool, bool)> {
        if let Some((recv_path, member)) = name.rsplit_once('.') {
            if let Some((h, cls)) = self.resolve_object_chain(inst_path, locals, recv_path) {
                if let Some((owner_cls, f)) =
                    self.find_static_field_owner(inst_path, &cls, member)
                {
                    return self.class_heap.lock().ok().and_then(|heap| {
                        heap.static_fields
                            .get(&(owner_cls, f.name))
                            .copied()
                    });
                }
                if h != 0 {
                    return self.class_heap.lock().ok().and_then(|heap| {
                        heap.objects
                            .get(&h)
                            .and_then(|o| o.fields.get(member).copied())
                    });
                }
                return Some((Logic4Val::ZERO, 32, true, false));
            }
            return None;
        }
        if let Some((h, active_cls)) = self.active_this() {
            if let Some((owner_cls, f)) =
                self.find_static_field_owner(inst_path, &active_cls, name)
            {
                return self
                    .class_heap
                    .lock()
                    .ok()
                    .and_then(|heap| heap.static_fields.get(&(owner_cls, f.name)).copied());
            }
            if let Ok(heap) = self.class_heap.lock() {
                if let Some(val) = heap.objects.get(&h).and_then(|o| o.fields.get(name).copied()) {
                    return Some(val);
                }
            }
        }
        None
    }

    fn write_class_field(
        &self,
        inst_path: &str,
        locals: &HashMap<String, i64>,
        name: &str,
        val: Logic4Val,
    ) -> bool {
        if let Some((recv_path, member)) = name.rsplit_once('.') {
            if let Some((h, cls)) = self.resolve_object_chain(inst_path, locals, recv_path) {
                if let Some((owner_cls, f)) =
                    self.find_static_field_owner(inst_path, &cls, member)
                {
                    if let Ok(mut heap) = self.class_heap.lock() {
                        if let Some((slot, w, two_s, _)) =
                            heap.static_fields.get_mut(&(owner_cls, f.name))
                        {
                            let mut m = mask_to_width(val, *w);
                            if *two_s {
                                m = Logic4Val::new(m.aval & !m.bval, 0);
                            }
                            *slot = m;
                            return true;
                        }
                    }
                    return false;
                }
                if h != 0 {
                    if let Ok(mut heap) = self.class_heap.lock() {
                        if let Some((slot, w, two_s, _)) =
                            heap.objects.get_mut(&h).and_then(|o| o.fields.get_mut(member))
                        {
                            let mut m = mask_to_width(val, *w);
                            if *two_s {
                                m = Logic4Val::new(m.aval & !m.bval, 0);
                            }
                            *slot = m;
                            return true;
                        }
                    }
                }
                return true;
            }
            return false;
        }
        if let Some((h, active_cls)) = self.active_this() {
            if let Some((owner_cls, f)) =
                self.find_static_field_owner(inst_path, &active_cls, name)
            {
                if let Ok(mut heap) = self.class_heap.lock() {
                    if let Some((slot, w, two_s, _)) =
                        heap.static_fields.get_mut(&(owner_cls, f.name))
                    {
                        let mut m = mask_to_width(val, *w);
                        if *two_s {
                            m = Logic4Val::new(m.aval & !m.bval, 0);
                        }
                        *slot = m;
                        return true;
                    }
                }
                return false;
            }
            if let Ok(mut heap) = self.class_heap.lock() {
                if let Some((slot, w, two_s, _)) =
                    heap.objects.get_mut(&h).and_then(|o| o.fields.get_mut(name))
                {
                    let mut m = mask_to_width(val, *w);
                    if *two_s {
                        m = Logic4Val::new(m.aval & !m.bval, 0);
                    }
                    *slot = m;
                    return true;
                }
            }
        }
        false
    }

    fn read_class_string(
        &self,
        inst_path: &str,
        locals: &HashMap<String, i64>,
        name: &str,
    ) -> Option<String> {
        if let Some((recv_path, member)) = name.rsplit_once('.') {
            let (h, cls) = self.resolve_object_chain(inst_path, locals, recv_path)?;
            if let Some((owner_cls, f)) = self.find_static_field_owner(inst_path, &cls, member) {
                if f.is_string {
                    return self.class_heap.lock().ok().and_then(|heap| {
                        heap.static_strings.get(&(owner_cls, f.name)).cloned()
                    });
                }
            }
            if h != 0 {
                return self
                    .class_heap
                    .lock()
                    .ok()
                    .and_then(|heap| heap.objects.get(&h).and_then(|o| o.strings.get(member).cloned()));
            }
            return None;
        }
        if let Some((h, active_cls)) = self.active_this() {
            if let Some((owner_cls, f)) = self.find_static_field_owner(inst_path, &active_cls, name)
            {
                if f.is_string {
                    return self.class_heap.lock().ok().and_then(|heap| {
                        heap.static_strings.get(&(owner_cls, f.name)).cloned()
                    });
                }
            }
            return self
                .class_heap
                .lock()
                .ok()
                .and_then(|heap| heap.objects.get(&h).and_then(|o| o.strings.get(name).cloned()));
        }
        None
    }

    fn write_class_string(
        &self,
        inst_path: &str,
        locals: &HashMap<String, i64>,
        name: &str,
        text: String,
    ) -> bool {
        if let Some((recv_path, member)) = name.rsplit_once('.') {
            let Some((h, cls)) = self.resolve_object_chain(inst_path, locals, recv_path) else {
                return false;
            };
            if let Some((owner_cls, f)) = self.find_static_field_owner(inst_path, &cls, member) {
                if f.is_string {
                    if let Ok(mut heap) = self.class_heap.lock() {
                        heap.static_strings.insert((owner_cls, f.name), text);
                        return true;
                    }
                }
            }
            if h != 0 {
                if let Ok(mut heap) = self.class_heap.lock() {
                    if let Some(inst) = heap.objects.get_mut(&h) {
                        if inst.strings.contains_key(member) {
                            inst.strings.insert(member.to_string(), text);
                            return true;
                        }
                    }
                }
            }
            return false;
        }
        if let Some((h, active_cls)) = self.active_this() {
            if let Some((owner_cls, f)) = self.find_static_field_owner(inst_path, &active_cls, name)
            {
                if f.is_string {
                    if let Ok(mut heap) = self.class_heap.lock() {
                        heap.static_strings.insert((owner_cls, f.name), text);
                        return true;
                    }
                }
            }
            if let Ok(mut heap) = self.class_heap.lock() {
                if let Some(inst) = heap.objects.get_mut(&h) {
                    if inst.strings.contains_key(name) {
                        inst.strings.insert(name.to_string(), text);
                        return true;
                    }
                }
            }
        }
        false
    }

    fn resolve_class_array_slot(
        &self,
        inst_path: &str,
        locals: &HashMap<String, i64>,
        name: &str,
        index: &ProcExpr,
        index2: Option<&ProcExpr>,
    ) -> Option<(u64, usize, Option<u32>, u32)> {
        let (h, arr_name) = if let Some((recv_path, member)) = name.rsplit_once('.') {
            let (oh, _) = self.resolve_object_chain(inst_path, locals, recv_path)?;
            (oh, member)
        } else {
            let (ah, _) = self.active_this()?;
            (ah, name)
        };
        let (meta, dyn_len) = self
            .class_heap
            .lock()
            .ok()
            .and_then(|heap| {
                heap.objects
                    .get(&h)
                    .and_then(|o| o.arrays.get(arr_name).map(|(m, v)| (*m, v.len())))
            })?;
        let iv1 = self.eval_expr(inst_path, locals, index);
        if iv1.bval != 0 {
            return None;
        }
        let idx1 = if self.expr_is_signed(inst_path, locals, index) {
            sign_extend_i64(iv1.aval, self.expr_bit_width(inst_path, locals, index))
        } else {
            iv1.aval as i64
        };
        if idx1 < meta.lo1 {
            return None;
        }
        let off1 = (idx1 - meta.lo1) as u64;
        let depth1 = if meta.is_dynamic { dyn_len } else { meta.depth1 };
        if off1 >= depth1 as u64 {
            return None;
        }
        if meta.depth2 > 0 {
            let e2 = index2?;
            let iv2 = self.eval_expr(inst_path, locals, e2);
            if iv2.bval != 0 {
                return None;
            }
            let idx2 = if self.expr_is_signed(inst_path, locals, e2) {
                sign_extend_i64(iv2.aval, self.expr_bit_width(inst_path, locals, e2))
            } else {
                iv2.aval as i64
            };
            if idx2 < meta.lo2 {
                return None;
            }
            let off2 = (idx2 - meta.lo2) as u64;
            if off2 >= meta.depth2 as u64 {
                return None;
            }
            let flat = (off1 as usize)
                .saturating_mul(meta.depth2)
                .saturating_add(off2 as usize);
            Some((h, flat, None, meta.elem_width))
        } else if let Some(e2) = index2 {
            let iv2 = self.eval_expr(inst_path, locals, e2);
            if iv2.bval != 0 {
                return None;
            }
            let bidx = if self.expr_is_signed(inst_path, locals, e2) {
                sign_extend_i64(iv2.aval, self.expr_bit_width(inst_path, locals, e2))
            } else {
                iv2.aval as i64
            };
            if bidx < 0 || bidx >= meta.elem_width as i64 || bidx >= 64 {
                return None;
            }
            Some((h, off1 as usize, Some(bidx as u32), 1))
        } else {
            Some((h, off1 as usize, None, meta.elem_width))
        }
    }

    fn resolve_class_method(
        &self,
        inst_path: &str,
        locals: &HashMap<String, i64>,
        name: &str,
    ) -> Option<(u64, String, CallableDecl)> {
        if let Some(mname) = name.strip_prefix("super.") {
            let (h, active_cls) = self.active_this()?;
            let base_cls = self.find_class_def(inst_path, &active_cls)?.base_class.as_deref()?;
            for cdef in self.class_hierarchy(inst_path, base_cls).into_iter().rev() {
                if let Some(m) = cdef.methods.get(mname) {
                    return Some((h, cdef.name.clone(), m.clone()));
                }
            }
            return None;
        }
        if let Some((recv_path, mname)) = name.rsplit_once('.') {
            if let Some((h, cls)) = self.resolve_object_chain(inst_path, locals, recv_path) {
                for cdef in self.class_hierarchy(inst_path, &cls).into_iter().rev() {
                    if let Some(m) = cdef.methods.get(mname) {
                        return Some((h, cdef.name.clone(), m.clone()));
                    }
                }
            }
            return None;
        }
        if let Some((h, active_cls)) = self.active_this() {
            for cdef in self.class_hierarchy(inst_path, &active_cls).into_iter().rev() {
                if let Some(m) = cdef.methods.get(name) {
                    return Some((h, cdef.name.clone(), m.clone()));
                }
            }
        }
        None
    }

    fn eval_callable_func(
        &self,
        inst_path: &str,
        locals: &HashMap<String, i64>,
        name: &str,
        args: &[ProcExpr],
    ) -> Logic4Val {
        // Built-in array/vector query functions: `$size`, `$left`, `$right`, `$low`, `$high`, `$increment`.
        if matches!(
            name,
            "$size" | "$left" | "$right" | "$low" | "$high" | "$increment"
        ) {
            if let Some(arg) = args.first() {
                if let ProcExpr::Ident(v) = arg {
                    if self.fn_call_depth.load(Ordering::Relaxed) > 0 {
                        if let Ok(frames) = self.fn_call_frames.lock() {
                            if let Some(frame) = frames.last() {
                                if let Some((vec, _, _)) = frame.arrays.get(v) {
                                    let len = vec.len() as i64;
                                    let res = match name {
                                        "$size" => len,
                                        "$left" | "$low" => 0,
                                        "$right" | "$high" => len - 1,
                                        "$increment" => -1,
                                        _ => 0,
                                    };
                                    return Logic4Val::from_u64(res as u64);
                                }
                            }
                        }
                    }
                    let full = format!("{inst_path}.{v}");
                    if let Some(s) = self.string_vars.get(&full) {
                        let len = s.len() as i64;
                        let res = match name {
                            "$size" => len,
                            "$left" | "$low" => 0,
                            "$right" | "$high" => len - 1,
                            "$increment" => -1,
                            _ => 0,
                        };
                        return Logic4Val::from_u64(res as u64);
                    }
                    if let Ok(map) = self.fn_string_args.lock() {
                        if let Some(s) = map.get(&full) {
                            let len = s.len() as i64;
                            let res = match name {
                                "$size" => len,
                                "$left" | "$low" => 0,
                                "$right" | "$high" => len - 1,
                                "$increment" => -1,
                                _ => 0,
                            };
                            return Logic4Val::from_u64(res as u64);
                        }
                    }
                    if let Some(elems) = self.arrays.get(&full) {
                        let meta = self.array_meta.get(&full).copied();
                        let len = elems.len() as i64;
                        let (left, right) = if let Some(m) = meta {
                            if m.is_dynamic {
                                (0i64, len - 1)
                            } else {
                                (m.left_idx, m.right_idx)
                            }
                        } else {
                            (0i64, len - 1)
                        };
                        let res = match name {
                            "$size" => len,
                            "$left" => left,
                            "$right" => right,
                            "$low" => left.min(right),
                            "$high" => left.max(right),
                            "$increment" => if left >= right { 1 } else { -1 },
                            _ => 0,
                        };
                        return Logic4Val::from_u64(res as u64);
                    }
                    if let Some(&(left, right)) = self.signal_ranges.get(&full) {
                        let res = match name {
                            "$size" => (left - right).abs() + 1,
                            "$left" => left,
                            "$right" => right,
                            "$low" => left.min(right),
                            "$high" => left.max(right),
                            "$increment" => if left >= right { 1 } else { -1 },
                            _ => 0,
                        };
                        return Logic4Val::from_u64(res as u64);
                    }
                }
                let w = self.expr_bit_width(inst_path, locals, arg).max(1) as i64;
                let res = match name {
                    "$size" => w,
                    "$left" | "$high" => w - 1,
                    "$right" | "$low" => 0,
                    "$increment" => 1,
                    _ => 0,
                };
                return Logic4Val::from_u64(res as u64);
            }
            return Logic4Val::ZERO;
        }
        if self.has_classes {
            if let Some((h, owner_cls, cdecl)) = self.resolve_class_method(inst_path, locals, name) {
                if let Ok(mut heap) = self.class_heap.lock() {
                    heap.obj_stack.push((h, owner_cls));
                }
                let res = self.eval_callable_decl(inst_path, locals, &cdecl, args);
                if let Ok(mut heap) = self.class_heap.lock() {
                    heap.obj_stack.pop();
                }
                return res;
            }
        }
        let mod_name = self.module_name_for_inst(inst_path);
        let Some(cdecl) = self
            .system
            .modules
            .get(mod_name)
            .and_then(|m| m.callables.get(name))
            .cloned()
        else {
            return Logic4Val::ZERO;
        };
        if self.has_classes {
            if let Ok(mut heap) = self.class_heap.lock() {
                heap.obj_stack.push((0, String::new()));
            }
        }
        let res = self.eval_callable_decl(inst_path, locals, &cdecl, args);
        if self.has_classes {
            if let Ok(mut heap) = self.class_heap.lock() {
                heap.obj_stack.pop();
            }
        }
        res
    }

    fn eval_callable_decl(
        &self,
        inst_path: &str,
        locals: &HashMap<String, i64>,
        cdecl: &CallableDecl,
        args: &[ProcExpr],
    ) -> Logic4Val {
        if self.fn_call_depth.load(Ordering::Relaxed) >= 32 {
            return Logic4Val::X;
        }
        let mut frame = CallableFrame {
            vars: HashMap::new(),
            arrays: HashMap::new(),
            class_vars: cdecl
                .local_class_vars
                .iter()
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect(),
            real_vars: cdecl.local_real_vars.clone(),
            returned: false,
            ret_val: Logic4Val::ZERO,
            ret_str: None,
            ret_darray: None,
        };
        for darr in &cdecl.local_darrays {
            let init_len = if darr.is_dynamic { 0 } else { darr.depth };
            frame.arrays.insert(
                darr.name.clone(),
                (
                    vec![Logic4Val::ZERO; init_len],
                    darr.elem_width.clamp(1, 64),
                    darr.is_real,
                ),
            );
        }
        if cdecl.return_is_real {
            frame.real_vars.insert(cdecl.name.clone());
            frame.real_vars.insert("__sv_ret_real".to_string());
        }
        let mut bound_strings: Vec<(String, Option<String>)> = Vec::new();
        for (idx, a) in cdecl.args.iter().enumerate() {
            if let Some(ref ct) = a.class_type {
                frame.class_vars.insert(a.name.clone(), ct.clone());
            }
            if a.is_real {
                frame.real_vars.insert(a.name.clone());
            }
            if let Some(e) = Self::resolve_arg_expr(args, idx, a) {
                if a.is_string || self.is_string_expr(inst_path, locals, e) {
                    let key = format!("{inst_path}.{}", a.name);
                    let text = self.eval_string(inst_path, locals, e);
                    if let Ok(mut map) = self.fn_string_args.lock() {
                        let prev = map.insert(key.clone(), text);
                        self.fn_string_args_active.store(map.len(), Ordering::Relaxed);
                        bound_strings.push((key, prev));
                    }
                }
            }
        }
        let init_ret_val = if cdecl.return_is_two_state || cdecl.return_is_real {
            Logic4Val::ZERO
        } else {
            mask_to_width(Logic4Val::new(!0u64, !0u64), cdecl.return_width)
        };
        frame.vars.insert(
            cdecl.name.clone(),
            (
                init_ret_val,
                cdecl.return_width.clamp(1, 64),
                cdecl.return_is_signed,
            ),
        );
        for (idx, a) in cdecl.args.iter().enumerate() {
            if a.is_array {
                let vec = match Self::resolve_arg_expr(args, idx, a) {
                    Some(ProcExpr::Ident(src_name)) => {
                        let full = format!("{inst_path}.{src_name}");
                        self.arrays.get(&full).cloned().unwrap_or_default()
                    }
                    Some(ProcExpr::Concat(parts)) => parts
                        .iter()
                        .map(|p| {
                            if a.is_real {
                                Logic4Val::from_u64(self.eval_real(inst_path, locals, p).to_bits())
                            } else {
                                mask_to_width(self.eval_expr(inst_path, locals, p), a.width)
                            }
                        })
                        .collect(),
                    Some(ProcExpr::RepeatConcat { count, parts }) => {
                        let n = self.eval_expr(inst_path, locals, count).aval.min(1_048_576) as usize;
                        let mut v = Vec::with_capacity(n.saturating_mul(parts.len()));
                        for _ in 0..n {
                            for p in parts {
                                if a.is_real {
                                    v.push(Logic4Val::from_u64(
                                        self.eval_real(inst_path, locals, p).to_bits(),
                                    ));
                                } else {
                                    v.push(mask_to_width(
                                        self.eval_expr(inst_path, locals, p),
                                        a.width,
                                    ));
                                }
                            }
                        }
                        v
                    }
                    _ => Vec::new(),
                };
                frame
                    .arrays
                    .insert(a.name.clone(), (vec, a.width.clamp(1, 64), a.is_real));
                continue;
            }
            let v = Self::resolve_arg_expr(args, idx, a)
                .map(|e| {
                    let cv = mask_to_width(
                        self.eval_casted_expr(inst_path, locals, a.width, a.is_real, e),
                        a.width,
                    );
                    if a.is_two_state && !a.is_real {
                        Logic4Val::new(cv.aval & !cv.bval, 0)
                    } else {
                        cv
                    }
                })
                .unwrap_or(Logic4Val::ZERO);
            frame
                .vars
                .insert(a.name.clone(), (v, a.width.clamp(1, 64), a.is_signed || a.is_real));
        }
        for (vname, vw) in &cdecl.local_vars {
            let is_s = cdecl.local_signed_vars.contains(vname)
                || cdecl.local_real_vars.contains(vname);
            frame
                .vars
                .entry(vname.clone())
                .or_insert((Logic4Val::ZERO, (*vw).clamp(1, 64), is_s));
        }

        let pushed = if let Ok(mut guard) = self.fn_call_frames.lock() {
            if guard.len() >= 32 {
                false
            } else {
                guard.push(frame);
                self.fn_call_depth.fetch_add(1, Ordering::Relaxed);
                true
            }
        } else {
            false
        };
        if !pushed {
            if !bound_strings.is_empty() {
                if let Ok(mut map) = self.fn_string_args.lock() {
                    for (key, prev) in bound_strings {
                        match prev {
                            Some(v) => {
                                map.insert(key, v);
                            }
                            None => {
                                map.remove(&key);
                            }
                        }
                    }
                    self.fn_string_args_active.store(map.len(), Ordering::Relaxed);
                }
            }
            return Logic4Val::X;
        }
        let mut fn_loop_locals = HashMap::new();
        self.eval_fn_stmts(inst_path, &mut fn_loop_locals, &cdecl.body);
        if !bound_strings.is_empty() {
            if let Ok(mut map) = self.fn_string_args.lock() {
                for (key, prev) in bound_strings {
                    match prev {
                        Some(v) => {
                            map.insert(key, v);
                        }
                        None => {
                            map.remove(&key);
                        }
                    }
                }
                self.fn_string_args_active.store(map.len(), Ordering::Relaxed);
            }
        }
        if let Ok(mut guard) = self.fn_call_frames.lock() {
            if let Some(done_frame) = guard.pop() {
                self.fn_call_depth.fetch_sub(1, Ordering::Relaxed);
                if cdecl.return_is_darray {
                    if let Ok(mut ret_d) = self.fn_ret_darray.lock() {
                        *ret_d = done_frame.ret_darray;
                    }
                }
                let raw = if done_frame.returned {
                    mask_to_width(done_frame.ret_val, cdecl.return_width)
                } else {
                    done_frame
                        .vars
                        .get(&cdecl.name)
                        .map(|(v, _, _)| *v)
                        .unwrap_or(Logic4Val::ZERO)
                };
                return if cdecl.return_is_two_state && !cdecl.return_is_real {
                    Logic4Val::new(raw.aval & !raw.bval, 0)
                } else {
                    raw
                };
            }
        }
        Logic4Val::ZERO
    }

    fn eval_fn_stmts(
        &self,
        inst_path: &str,
        locals: &mut HashMap<String, i64>,
        stmts: &[ProcStmt],
    ) {
        for s in stmts {
            if self
                .fn_call_frames
                .lock()
                .map(|g| g.last().map(|f| f.returned).unwrap_or(false))
                .unwrap_or(false)
            {
                break;
            }
            match s {
                ProcStmt::BlockingAssign { target, expr, .. }
                | ProcStmt::NonBlockingAssign { target, expr, .. } => {
                    if let AssignTarget::Signal(name) = target {
                        let is_frame_arr = self
                            .fn_call_frames
                            .lock()
                            .ok()
                            .and_then(|g| g.last().map(|f| f.arrays.contains_key(name)))
                            .unwrap_or(false);
                        if is_frame_arr {
                            match expr {
                                ProcExpr::Call { name: cname, args } if cname == "$new_array" => {
                                    let sz = args
                                        .first()
                                        .map(|e| self.eval_expr(inst_path, locals, e).aval as usize)
                                        .unwrap_or(0)
                                        .min(1_048_576);
                                    if let Ok(mut g) = self.fn_call_frames.lock() {
                                        if let Some(f) = g.last_mut() {
                                            if let Some((vec, _, _)) = f.arrays.get_mut(name) {
                                                *vec = vec![Logic4Val::ZERO; sz];
                                            }
                                        }
                                    }
                                    continue;
                                }
                                ProcExpr::Ident(src) => {
                                    let src_vec = self
                                        .fn_call_frames
                                        .lock()
                                        .ok()
                                        .and_then(|g| g.last().and_then(|f| f.arrays.get(src).map(|(v, _, _)| v.clone())))
                                        .or_else(|| self.arrays.get(&format!("{inst_path}.{src}")).cloned());
                                    if let Some(v) = src_vec {
                                        if let Ok(mut g) = self.fn_call_frames.lock() {
                                            if let Some(f) = g.last_mut() {
                                                if let Some((vec, _, _)) = f.arrays.get_mut(name) {
                                                    *vec = v;
                                                }
                                            }
                                        }
                                        continue;
                                    }
                                }
                                _ => {}
                            }
                        }
                        if let Some(s) = self.is_string_expr(inst_path, locals, expr).then(|| self.eval_string(inst_path, locals, expr)) {
                            if self.write_class_string(inst_path, locals, name, s) {
                                continue;
                            }
                        }
                    }
                    let v = match expr {
                        ProcExpr::NewObj {
                            class_type,
                            args,
                            copy_of,
                        } => {
                            let inferred = class_type.clone().or_else(|| {
                                Self::target_base_name(target)
                                    .and_then(|n| self.resolve_var_class_type(inst_path, locals, n))
                            });
                            Logic4Val::from_u64(self.eval_new_object(
                                inst_path,
                                locals,
                                inferred.as_deref(),
                                args,
                                copy_of.as_deref(),
                            ))
                        }
                        _ => self.assignment_context_value(inst_path, locals, target, expr),
                    };
                    self.assign_fn_target(inst_path, locals, target, v);
                }
                ProcStmt::CallTask { name, args, .. } => {
                    if name == "super.new" {
                        if let Some((h, active_cls)) = self.active_this() {
                            if let Some(base_cls) = self
                                .find_class_def(inst_path, &active_cls)
                                .and_then(|c| c.base_class.clone())
                            {
                                self.run_class_constructor(inst_path, locals, h, &base_cls, args);
                            }
                        }
                    } else {
                        let _ = self.eval_callable_func(inst_path, locals, name, args);
                    }
                }
                ProcStmt::IfElse {
                    cond,
                    then_body,
                    else_body,
                    ..
                } => {
                    let cv = self.eval_expr(inst_path, locals, cond);
                    if cv.bval == 0 && cv.aval != 0 {
                        self.eval_fn_stmts(inst_path, locals, then_body);
                    } else {
                        self.eval_fn_stmts(inst_path, locals, else_body);
                    }
                }
                ProcStmt::Case {
                    kind, expr, arms, ..
                } => {
                    let key = self.eval_expr(inst_path, locals, expr);
                    let w = self.expr_bit_width(inst_path, locals, expr);
                    for (pat_opt, body) in arms {
                        let m = match pat_opt {
                            Some(p) => logic4_case_match(*kind, key, self.eval_expr(inst_path, locals, p), w),
                            None => true,
                        };
                        if m {
                            self.eval_fn_stmts(inst_path, locals, body);
                            break;
                        }
                    }
                }
                ProcStmt::ForLoop {
                    init_var,
                    start_expr,
                    cond_expr,
                    step_delta,
                    step_expr,
                    body,
                    ..
                } => {
                    let st = self.eval_expr(inst_path, locals, start_expr).aval as i64;
                    let saved = locals.insert(init_var.clone(), st);
                    for _ in 0..1_048_576usize {
                        let cv = self.eval_expr(inst_path, locals, cond_expr);
                        if cv.bval != 0 || cv.aval == 0 {
                            break;
                        }
                        self.eval_fn_stmts(inst_path, locals, body);
                        if self
                            .fn_call_frames
                            .lock()
                            .map(|g| g.last().map(|f| f.returned).unwrap_or(false))
                            .unwrap_or(false)
                        {
                            break;
                        }
                        let next = if let Some(expr) = step_expr {
                            self.eval_expr(inst_path, locals, expr).aval as i64
                        } else {
                            locals.get(init_var).copied().unwrap_or(0) + *step_delta
                        };
                        locals.insert(init_var.clone(), next);
                    }
                    if let Some(old) = saved {
                        locals.insert(init_var.clone(), old);
                    } else {
                        locals.remove(init_var);
                    }
                }
                ProcStmt::Repeat {
                    count_expr, body, ..
                } => {
                    let n = self.eval_expr(inst_path, locals, count_expr).aval.min(10_000);
                    for _ in 0..n {
                        self.eval_fn_stmts(inst_path, locals, body);
                    }
                }
                ProcStmt::WhileWait { cond, body, .. } => {
                    for _ in 0..10_000usize {
                        let cv = self.eval_expr(inst_path, locals, cond);
                        if cv.bval != 0 || cv.aval == 0 {
                            break;
                        }
                        self.eval_fn_stmts(inst_path, locals, body);
                    }
                }
                ProcStmt::Return(opt_e) => {
                    if let Some(ProcExpr::Ident(ret_name)) = opt_e.as_ref() {
                        let ret_darr = self
                            .fn_call_frames
                            .lock()
                            .ok()
                            .and_then(|g| {
                                g.last()
                                    .and_then(|f| f.arrays.get(ret_name).map(|(v, _, _)| v.clone()))
                            });
                        if let Some(darr) = ret_darr {
                            if let Ok(mut guard) = self.fn_call_frames.lock() {
                                if let Some(f) = guard.last_mut() {
                                    f.ret_darray = Some(darr);
                                    f.returned = true;
                                }
                            }
                            continue;
                        }
                    }
                    let (ret_w, ret_is_real) = self
                        .fn_call_frames
                        .lock()
                        .ok()
                        .and_then(|g| {
                            g.last().map(|f| {
                                let w = f.vars.values().next().map(|(_, w, _)| *w).unwrap_or(64);
                                (w, f.real_vars.contains("__sv_ret_real"))
                            })
                        })
                        .unwrap_or((64, false));
                    let rv = opt_e
                        .as_ref()
                        .map(|e| self.eval_casted_expr(inst_path, locals, ret_w, ret_is_real, e))
                        .unwrap_or(Logic4Val::ZERO);
                    if let Ok(mut guard) = self.fn_call_frames.lock() {
                        if let Some(f) = guard.last_mut() {
                            f.ret_val = rv;
                            f.returned = true;
                        }
                    }
                }
                _ => {}
            }
        }
    }

    fn assign_fn_target(
        &self,
        inst_path: &str,
        locals: &HashMap<String, i64>,
        target: &AssignTarget,
        val: Logic4Val,
    ) {
        match target {
            AssignTarget::Signal(name) => {
                if let Ok(mut guard) = self.fn_call_frames.lock() {
                    if let Some(f) = guard.last_mut() {
                        if let Some((slot, w, _)) = f.vars.get_mut(name) {
                            *slot = mask_to_width(val, *w);
                            return;
                        }
                    }
                }
                if self.write_class_field(inst_path, locals, name, val) {
                    return;
                }
                if let Some(id) = self.resolve_net_id_scoped(inst_path, name) {
                    let masked = mask_to_width(val, self.net_widths[id.0 as usize]);
                    let masked = if self
                        .net_two_state
                        .get(id.0 as usize)
                        .copied()
                        .unwrap_or(false)
                    {
                        Logic4Val::new(masked.aval & !masked.bval, 0)
                    } else {
                        masked
                    };
                    if let Ok(mut map) = self.fn_static_overrides.lock() {
                        map.insert(id.0, masked);
                        self.fn_static_overrides_active
                            .store(map.len(), Ordering::Relaxed);
                    }
                }
            }
            AssignTarget::BitSelect { name, index } => {
                let raw_bit = self.eval_expr(inst_path, locals, index).aval as u32;
                let bit = if matches!(&**index, ProcExpr::Literal { is_unsized_fill: true, .. }) {
                    raw_bit & 1
                } else {
                    raw_bit
                };
                if bit < 64 {
                    let m = 1u64 << bit;
                    if let Ok(mut guard) = self.fn_call_frames.lock() {
                        if let Some(f) = guard.last_mut() {
                            if let Some((cur, _, _)) = f.vars.get_mut(name) {
                                let a = if (val.aval & 1) != 0 { cur.aval | m } else { cur.aval & !m };
                                let b = if (val.bval & 1) != 0 { cur.bval | m } else { cur.bval & !m };
                                *cur = Logic4Val::new(a, b);
                            }
                        }
                    }
                }
            }
            AssignTarget::PartSelect { name, msb, lsb } => {
                let lo = (*lsb).min(*msb);
                let width = ((*msb).abs_diff(*lsb) + 1).min(64) as u32;
                if lo < 64 {
                    let sm = width_mask(width).checked_shl(lo as u32).unwrap_or(0);
                    if let Ok(mut guard) = self.fn_call_frames.lock() {
                        if let Some(f) = guard.last_mut() {
                            if let Some((cur, _, _)) = f.vars.get_mut(name) {
                                let a = (cur.aval & !sm) | ((val.aval << (lo as u32)) & sm);
                                let b = (cur.bval & !sm) | ((val.bval << (lo as u32)) & sm);
                                *cur = Logic4Val::new(a, b);
                            }
                        }
                    }
                }
            }
            AssignTarget::ArrayIndex {
                name,
                index,
                index2,
            } => {
                if let Ok(mut guard) = self.fn_call_frames.lock() {
                    if let Some(f) = guard.last_mut() {
                        if f.arrays.contains_key(name) {
                            drop(guard);
                            let idx = self.eval_expr(inst_path, locals, index).aval as usize;
                            if let Ok(mut guard2) = self.fn_call_frames.lock() {
                                if let Some(f2) = guard2.last_mut() {
                                    if let Some((vec, ew, is_r)) = f2.arrays.get_mut(name) {
                                        if idx < vec.len() {
                                            vec[idx] = if *is_r { val } else { mask_to_width(val, *ew) };
                                        }
                                        return;
                                    }
                                }
                            }
                        }
                    }
                }
                let _ = self.write_class_array_element(
                    inst_path,
                    locals,
                    name,
                    index,
                    index2.as_deref(),
                    val,
                );
            }
            AssignTarget::Concat(parts) => {
                let mut offset = 0u32;
                for sub in parts.iter().rev() {
                    let w = self.target_bit_width(inst_path, locals, sub);
                    let slice = if offset >= 64 {
                        Logic4Val::ZERO
                    } else {
                        let m = width_mask(w);
                        Logic4Val::new((val.aval >> offset) & m, (val.bval >> offset) & m)
                    };
                    self.assign_fn_target(inst_path, locals, sub, slice);
                    offset = offset.saturating_add(w);
                }
            }
            _ => {}
        }
    }

    fn exec_callable_task(
        &mut self,
        inst_path: &str,
        locals: &HashMap<String, i64>,
        name: &str,
        args: &[ProcExpr],
    ) -> bool {
        if self.call_frames.len() >= 32 {
            return false;
        }
        if let Some(array_name) = name.strip_suffix(".delete") {
            let full = format!("{inst_path}.{array_name}");
            if let Some(arg0) = args.first() {
                let iv = self.eval_expr(inst_path, locals, arg0);
                if iv.bval != 0 {
                    return false;
                }
                let idx_i = if self.expr_is_signed(inst_path, locals, arg0) {
                    sign_extend_i64(iv.aval, self.expr_bit_width(inst_path, locals, arg0))
                } else {
                    iv.aval as i64
                };
                if idx_i < 0 {
                    return false;
                }
                let idx = idx_i as usize;
                if let Some(map) = self.string_arrays.get_mut(&full) {
                    if idx < map.len() {
                        map.remove(&idx);
                        let shifted: HashMap<usize, String> = map
                            .drain()
                            .map(|(k, v)| (if k > idx { k - 1 } else { k }, v))
                            .collect();
                        *map = shifted;
                    }
                    let new_len = map.len();
                    if let Some(elems) = self.arrays.get_mut(&full) {
                        elems.resize(new_len, Logic4Val::ZERO);
                    }
                    return false;
                }
                if let Some(elements) = self.arrays.get_mut(&full) {
                    if idx < elements.len() {
                        elements.remove(idx);
                    }
                    return false;
                }
                return false;
            }
            if let Some(elements) = self.arrays.get_mut(&full) {
                elements.clear();
                return false;
            }
            if let Some(map) = self.string_arrays.get_mut(&full) {
                map.clear();
                if let Some(elems) = self.arrays.get_mut(&full) {
                    elems.clear();
                }
                return false;
            }
        }
        if name.ends_with(".pop_front") || name.ends_with(".pop_back") {
            let dummy = ProcExpr::Call {
                name: name.to_string(),
                args: args.to_vec(),
            };
            let _ = self.queue_pop_expr(inst_path, locals, &dummy);
            return false;
        }
        // Queue mutation methods: push_back/push_front/insert.
        for (suffix, mode) in [
            (".push_back", 0u8),
            (".push_front", 1u8),
            (".insert", 2u8),
        ] {
            if let Some(array_name) = name.strip_suffix(suffix) {
                let full = format!("{inst_path}.{array_name}");
                let is_string = self.string_arrays.contains_key(&full)
                    || args
                        .last()
                        .map(|a| self.is_string_expr(inst_path, locals, a))
                        .unwrap_or(false);
                let text = args
                    .last()
                    .map(|a| self.eval_string(inst_path, locals, a))
                    .unwrap_or_default();
                let v = args
                    .last()
                    .map(|a| self.eval_expr(inst_path, locals, a))
                    .unwrap_or(Logic4Val::ZERO);
                let at_iv = args
                    .first()
                    .map(|a| self.eval_expr(inst_path, locals, a))
                    .unwrap_or(Logic4Val::ZERO);
                if mode == 2 && at_iv.bval != 0 {
                    return false;
                }
                let at_i = if mode == 2 {
                    args.first()
                        .map(|a| {
                            if self.expr_is_signed(inst_path, locals, a) {
                                sign_extend_i64(at_iv.aval, self.expr_bit_width(inst_path, locals, a))
                            } else {
                                at_iv.aval as i64
                            }
                        })
                        .unwrap_or(0)
                } else {
                    0
                };
                if mode == 2 && at_i < 0 {
                    return false;
                }
                let at_arg = at_i as usize;
                let max_len = self.array_meta.get(&full).and_then(|m| m.max_len);
                if is_string {
                    let map = self.string_arrays.entry(full.clone()).or_default();
                    let at = if mode == 0 {
                        if max_len.is_some_and(|ml| map.len() >= ml) {
                            return false;
                        }
                        map.keys().max().map(|k| k + 1).unwrap_or(0)
                    } else if mode == 1 {
                        let shifted: HashMap<usize, String> =
                            map.drain().map(|(k, v)| (k + 1, v)).collect();
                        *map = shifted;
                        0
                    } else {
                        if at_arg > map.len() {
                            return false;
                        }
                        let shifted: HashMap<usize, String> = map
                            .drain()
                            .map(|(k, v)| (if k >= at_arg { k + 1 } else { k }, v))
                            .collect();
                        *map = shifted;
                        at_arg
                    };
                    map.insert(at, text);
                    if let Some(ml) = max_len {
                        while map.len() > ml {
                            if let Some(k) = map.keys().max().copied() {
                                map.remove(&k);
                            } else {
                                break;
                            }
                        }
                    }
                    let new_len = map.len();
                    if let Some(elems) = self.arrays.get_mut(&full) {
                        elems.resize(new_len, Logic4Val::ZERO);
                    }
                } else if let Some(elements) = self.arrays.get_mut(&full) {
                    match mode {
                        0 => {
                            if !max_len.is_some_and(|ml| elements.len() >= ml) {
                                elements.push(v);
                            }
                        }
                        1 => {
                            elements.insert(0, v);
                            if let Some(ml) = max_len {
                                if elements.len() > ml {
                                    elements.truncate(ml);
                                }
                            }
                        }
                        _ => {
                            if at_arg <= elements.len() {
                                elements.insert(at_arg, v);
                                if let Some(ml) = max_len {
                                    if elements.len() > ml {
                                        elements.truncate(ml);
                                    }
                                }
                            }
                        }
                    }
                }
                return false;
            }
        }
        if name == "super.new" {
            if let Some((h, active_cls)) = self.active_this() {
                if let Some(base_cls) = self
                    .find_class_def(inst_path, &active_cls)
                    .and_then(|c| c.base_class.clone())
                {
                    self.run_class_constructor(inst_path, locals, h, &base_cls, args);
                }
            }
            return false;
        }
        let class_method = if self.has_classes {
            self.resolve_class_method(inst_path, locals, name)
        } else {
            None
        };
        let cdecl = if let Some((_, _, ref cd)) = class_method {
            cd.clone()
        } else {
            let mod_name = self.module_name_for_inst(inst_path);
            let Some(cd) = self
                .system
                .modules
                .get(mod_name)
                .and_then(|m| m.callables.get(name))
                .cloned()
            else {
                return false;
            };
            cd
        };
        let mut frame = CallableFrame {
            vars: HashMap::new(),
            arrays: HashMap::new(),
            class_vars: cdecl
                .local_class_vars
                .iter()
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect(),
            real_vars: cdecl.local_real_vars.clone(),
            returned: false,
            ret_val: Logic4Val::ZERO,
            ret_str: None,
            ret_darray: None,
        };
        if cdecl.return_is_real {
            frame.real_vars.insert(cdecl.name.clone());
            frame.real_vars.insert("__sv_ret_real".to_string());
        }
        // String arguments are bound in `string_vars` so the task body sees text.
        let mut bound_strings: Vec<String> = Vec::new();
        for (idx, a) in cdecl.args.iter().enumerate() {
            if let Some(ref ct) = a.class_type {
                frame.class_vars.insert(a.name.clone(), ct.clone());
            }
            if a.is_real {
                frame.real_vars.insert(a.name.clone());
            }
            if a.is_output {
                continue;
            }
            if let Some(e) = Self::resolve_arg_expr(args, idx, a) {
                if a.is_string || self.is_string_expr(inst_path, locals, e) {
                    let s = self.eval_string(inst_path, locals, e);
                    self.string_vars
                        .insert(format!("{inst_path}.{}", a.name), s);
                    bound_strings.push(a.name.clone());
                }
            }
        }
        for (idx, a) in cdecl.args.iter().enumerate() {
            let v = if !a.is_output {
                Self::resolve_arg_expr(args, idx, a)
                    .map(|e| {
                        let cv = mask_to_width(
                            self.eval_casted_expr(inst_path, locals, a.width, a.is_real, e),
                            a.width,
                        );
                        if a.is_two_state && !a.is_real {
                            Logic4Val::new(cv.aval & !cv.bval, 0)
                        } else {
                            cv
                        }
                    })
                    .unwrap_or(Logic4Val::ZERO)
            } else {
                Logic4Val::ZERO
            };
            frame
                .vars
                .insert(a.name.clone(), (v, a.width.clamp(1, 64), a.is_signed || a.is_real));
        }
        for (vname, vw) in &cdecl.local_vars {
            let is_s = cdecl.local_signed_vars.contains(vname)
                || cdecl.local_real_vars.contains(vname);
            frame
                .vars
                .entry(vname.clone())
                .or_insert((Logic4Val::ZERO, (*vw).clamp(1, 64), is_s));
        }
        if let Ok(mut heap) = self.class_heap.lock() {
            if let Some((h, owner_cls, _)) = class_method {
                heap.obj_stack.push((h, owner_cls));
            } else {
                heap.obj_stack.push((0, String::new()));
            }
        }
        self.call_frames.push(frame);
        let mut task_locals = HashMap::new();
        let mut changed = self.exec_stmt_list(inst_path, &mut task_locals, &cdecl.body);
        if let Ok(mut heap) = self.class_heap.lock() {
            heap.obj_stack.pop();
        }
        if let Some(done_frame) = self.call_frames.pop() {
            for (idx, a) in cdecl.args.iter().enumerate() {
                if a.is_output {
                    if let (Some(arg_expr), Some(&(out_v, _, _))) =
                        (args.get(idx), done_frame.vars.get(&a.name))
                    {
                        if let Some(tgt) = expr_to_assign_target(arg_expr) {
                            let cast_out = Self::cast_logic_val(
                                out_v,
                                a.width,
                                a.is_real,
                                a.is_signed,
                                self.target_bit_width(inst_path, locals, &tgt),
                                self.target_is_real(inst_path, locals, &tgt),
                                false,
                            );
                            if self.apply_blocking_assign(inst_path, locals, &tgt, cast_out) {
                                changed = true;
                            }
                        }
                    }
                }
            }
        }
        for n in bound_strings {
            self.string_vars.remove(&format!("{inst_path}.{n}"));
        }
        changed
    }

    /// Best-effort string rendering of an expression, used for `%s` and for
    /// assignments to variables declared as `string`.
    /// Variant values of the enumeration type declared for signal `name`.
    fn enum_variants_for(&self, inst_path: &str, name: &str) -> Option<BTreeMap<String, i64>> {
        let mod_name = self.module_name_for_inst(inst_path);
        let m = self.system.modules.get(mod_name)?;
        // Inline anonymous enums are registered under the variable name.
        if let Some(e) = m.enums.get(name) {
            return Some(e.variants.clone());
        }
        let sig = m.signals.iter().find(|s| s.name == name)?;
        let base_ty = sig.type_name.split(' ').next().unwrap_or(&sig.type_name);
        m.enums.get(base_ty).map(|e| e.variants.clone())
    }

    fn enum_info_for(
        &self,
        inst_path: &str,
        name: &str,
    ) -> Option<(Vec<i64>, bool, bool, u32)> {
        let mod_name = self.module_name_for_inst(inst_path);
        let m = self.system.modules.get(mod_name)?;
        let en = if let Some(e) = m.enums.get(name) {
            e
        } else {
            let sig = m.signals.iter().find(|s| s.name == name)?;
            let base_ty = sig.type_name.split(' ').next().unwrap_or(&sig.type_name);
            m.enums.get(base_ty)?
        };
        let vals = if !en.ordered_values.is_empty() {
            en.ordered_values.clone()
        } else {
            let mut v: Vec<i64> = en.variants.values().copied().collect();
            v.sort_unstable();
            v.dedup();
            v
        };
        Some((vals, en.is_two_state, en.is_signed, en.width.clamp(1, 64)))
    }

    /// Evaluate a string method (`len`, `substr`, `toupper`, ...) to text.
    fn eval_str_method(
        &self,
        inst_path: &str,
        locals: &HashMap<String, i64>,
        recv: &ProcExpr,
        method: &str,
        args: &[ProcExpr],
    ) -> String {
        let base = self.eval_string(inst_path, locals, recv);
        let arg_usize = |i: usize| {
            args.get(i)
                .map(|e| self.eval_expr(inst_path, locals, e).aval as usize)
                .unwrap_or(0)
        };
        match method {
            "len" => base.chars().count().to_string(),
            "substr" => {
                let a = arg_usize(0);
                let b = args.get(1).map(|_| arg_usize(1)).unwrap_or_else(|| {
                    base.chars().count().saturating_sub(1)
                });
                let lo = a.min(b);
                let hi = a.max(b);
                let chars: Vec<char> = base.chars().collect();
                if chars.is_empty() || lo >= chars.len() {
                    String::new()
                } else {
                    let hi = hi.min(chars.len() - 1);
                    chars[lo..=hi].iter().collect()
                }
            }
            "toupper" => base.to_uppercase(),
            "tolower" => base.to_lowercase(),
            "name" => {
                if let ProcExpr::Ident(var_name) = recv {
                    if let Some(variants) = self.enum_variants_for(inst_path, var_name) {
                        let cur = self.eval_expr(inst_path, locals, recv).aval as i64;
                        if let Some((vname, _)) = variants.iter().find(|(_, &v)| v == cur) {
                            return vname.clone();
                        }
                    }
                }
                String::new()
            }
            "atoi" => base.trim().parse::<i64>().unwrap_or(0).to_string(),
            "atohex" => i64::from_str_radix(base.trim(), 16)
                .unwrap_or(0)
                .to_string(),
            "atobin" => i64::from_str_radix(base.trim(), 2)
                .unwrap_or(0)
                .to_string(),
            "atooct" => i64::from_str_radix(base.trim(), 8)
                .unwrap_or(0)
                .to_string(),
            "atoreal" => base.trim().parse::<f64>().unwrap_or(0.0).to_string(),
            "getc" => base
                .chars()
                .nth(arg_usize(0))
                .map(|c| (c as u32).to_string())
                .unwrap_or_else(|| "0".to_string()),
            _ => base,
        }
    }

    fn eval_string(
        &self,
        inst_path: &str,
        locals: &HashMap<String, i64>,
        expr: &ProcExpr,
    ) -> String {
        match expr {
            ProcExpr::StrLiteral(s) => s.clone(),
            ProcExpr::Ident(name) => {
                let key = format!("{inst_path}.{name}");
                if let Some(s) = self.string_vars.get(&key) {
                    return s.clone();
                }
                if let Ok(map) = self.fn_string_args.lock() {
                    if let Some(s) = map.get(&key) {
                        return s.clone();
                    }
                }
                if let Some(s) = self.read_class_string(inst_path, locals, name) {
                    return s;
                }
                self.packed_to_string(inst_path, locals, expr)
            }
            ProcExpr::Concat(parts) => parts
                .iter()
                .map(|p| self.eval_string(inst_path, locals, p))
                .collect::<Vec<_>>()
                .join(""),
            ProcExpr::StrMethod {
                recv,
                method,
                args,
            } => self.eval_str_method(inst_path, locals, recv, method, args),
            ProcExpr::Call { name, args } if name == "$sformatf" => {
                if let Some(ProcExpr::StrLiteral(fmt)) = args.first() {
                    self.format_display_inner(inst_path, locals, fmt, &args[1..], true)
                } else {
                    String::new()
                }
            }
            ProcExpr::ArrayIndex { name, index, .. } => {
                let key = format!("{inst_path}.{name}");
                if let Some(map) = self.string_arrays.get(&key) {
                    let iv = self.eval_expr(inst_path, locals, index);
                    if iv.bval != 0 {
                        return String::new();
                    }
                    let idx_i = if self.expr_is_signed(inst_path, locals, index) {
                        sign_extend_i64(iv.aval, self.expr_bit_width(inst_path, locals, index))
                    } else {
                        iv.aval as i64
                    };
                    if idx_i < 0 {
                        return String::new();
                    }
                    return map.get(&(idx_i as usize)).cloned().unwrap_or_default();
                }
                self.packed_to_string(inst_path, locals, expr)
            }
            ProcExpr::BitSelect { name, index } => {
                let key = format!("{inst_path}.{name}");
                if let Some(s) = self.string_vars.get(&key) {
                    let idx = self.eval_expr(inst_path, locals, index).aval as usize;
                    if let Some(b) = s.as_bytes().get(idx) {
                        return (*b as char).to_string();
                    }
                }
                self.packed_to_string(inst_path, locals, expr)
            }
            _ => self.packed_to_string(inst_path, locals, expr),
        }
    }

    /// Renders a packed value as the bytes it holds (most significant byte
    /// first), falling back to decimal when it is not a whole number of bytes.
    fn packed_to_string(
        &self,
        inst_path: &str,
        locals: &HashMap<String, i64>,
        expr: &ProcExpr,
    ) -> String {
        let v = self.eval_expr(inst_path, locals, expr);
        let w = self.expr_bit_width(inst_path, locals, expr).clamp(1, 64);
        if v.bval == 0 && w >= 8 && w % 8 == 0 {
            let mut s = String::new();
            for k in (0..(w / 8)).rev() {
                let byte = ((v.aval >> (8 * k)) & 0xff) as u8;
                s.push(byte as char);
            }
            s
        } else {
            format!("{}", v.aval)
        }
    }

    /// Lexicographic ordering of two string-valued expressions, or `None` when
    /// either side is not a string.
    fn compare_strings(
        &self,
        inst_path: &str,
        locals: &HashMap<String, i64>,
        lhs: &ProcExpr,
        rhs: &ProcExpr,
    ) -> Option<std::cmp::Ordering> {
        if self.is_string_expr(inst_path, locals, lhs)
            && self.is_string_expr(inst_path, locals, rhs)
        {
            Some(
                self.eval_string(inst_path, locals, lhs)
                    .cmp(&self.eval_string(inst_path, locals, rhs)),
            )
        } else {
            None
        }
    }

    /// True when the expression denotes a string value rather than a packed
    /// integral value.
    fn is_string_expr(
        &self,
        inst_path: &str,
        locals: &HashMap<String, i64>,
        expr: &ProcExpr,
    ) -> bool {
        match expr {
            ProcExpr::StrLiteral(_) => true,
            ProcExpr::Ident(name) => {
                let has_str_vars = !self.string_vars.is_empty();
                let has_fn_str = self.fn_string_args_active.load(Ordering::Relaxed) > 0;
                if has_str_vars || has_fn_str {
                    let key = format!("{inst_path}.{name}");
                    if has_str_vars && self.string_vars.contains_key(&key) {
                        return true;
                    }
                    if has_fn_str
                        && self
                            .fn_string_args
                            .lock()
                            .map(|m| m.contains_key(&key))
                            .unwrap_or(false)
                    {
                        return true;
                    }
                }
                self.has_classes && self.read_class_string(inst_path, locals, name).is_some()
            }
            ProcExpr::Concat(parts) => {
                !parts.is_empty()
                    && parts
                        .iter()
                        .all(|p| self.is_string_expr(inst_path, locals, p))
            }
            ProcExpr::Call { name, .. } => name == "$sformatf",
            ProcExpr::StrMethod { method, .. } => matches!(
                method.as_str(),
                "substr" | "toupper" | "tolower" | "itoa" | "name"
            ),
            ProcExpr::ArrayIndex { name, .. } => {
                !self.string_arrays.is_empty()
                    && self
                        .string_arrays
                        .contains_key(&format!("{inst_path}.{name}"))
            }
            ProcExpr::BitSelect { name, .. } => {
                !self.string_vars.is_empty()
                    && self
                        .string_vars
                        .contains_key(&format!("{inst_path}.{name}"))
            }
            _ => false,
        }
    }

    fn format_c_e(d: f64, prec: usize) -> String {
        if !d.is_finite() {
            return format!("{d}");
        }
        let raw = format!("{:.*e}", prec, d);
        if let Some((mant, exp_str)) = raw.rsplit_once('e') {
            let exp: i32 = exp_str.parse().unwrap_or(0);
            format!("{mant}e{:+03}", exp)
        } else {
            raw
        }
    }

    fn format_c_g(d: f64, prec: usize) -> String {
        if !d.is_finite() {
            return format!("{d}");
        }
        let p = prec.max(1);
        if d == 0.0 {
            return if d.is_sign_negative() {
                "-0".to_string()
            } else {
                "0".to_string()
            };
        }
        let exp = d.abs().log10().floor() as i32;
        if exp < -4 || exp >= p as i32 {
            let s = Self::format_c_e(d, p.saturating_sub(1));
            if let Some((mant, exp_part)) = s.rsplit_once('e') {
                let m = if mant.contains('.') {
                    mant.trim_end_matches('0').trim_end_matches('.')
                } else {
                    mant
                };
                return format!("{m}e{exp_part}");
            }
            return s;
        }
        let dec = (p as i32 - 1 - exp).max(0) as usize;
        let s = format!("{:.*}", dec, d);
        if s.contains('.') {
            s.trim_end_matches('0').trim_end_matches('.').to_string()
        } else {
            s
        }
    }

    fn format_display(
        &self,
        inst_path: &str,
        locals: &HashMap<String, i64>,
        fmt: &str,
        args: &[ProcExpr],
    ) -> String {
        self.format_display_inner(inst_path, locals, fmt, args, true)
    }

    /// Default decimal field width for `$sformatf`, which right-justifies
    /// unformatted integers to the full width of their type.
    fn default_int_field(width: u32, signed: bool) -> usize {
        let w = width.clamp(1, 64);
        let digits = if w >= 64 {
            20
        } else {
            (((1u128 << w) - 1).to_string()).len()
        };
        digits + usize::from(signed)
    }

    fn format_display_inner(
        &self,
        inst_path: &str,
        locals: &HashMap<String, i64>,
        fmt: &str,
        args: &[ProcExpr],
        pad_ints: bool,
    ) -> String {
        let mut out = String::with_capacity(fmt.len() + 32);
        // `$display(str_var, ...)`: a non-literal first argument that holds a
        // string acts as the format string.
        if fmt.is_empty() {
            if let Some(first) = args.first() {
                if self.is_string_expr(inst_path, locals, first) {
                    let f = self.eval_string(inst_path, locals, first);
                    return self.format_display_inner(
                        inst_path,
                        locals,
                        &f,
                        &args[1..],
                        pad_ints,
                    );
                }
            }
        }
        let bytes = fmt.as_bytes();
        let mut i = 0usize;
        let mut arg_idx = 0usize;
        while i < bytes.len() {
            if bytes[i] != b'%' {
                let ch = fmt[i..].chars().next().unwrap_or('\0');
                out.push(ch);
                i += ch.len_utf8();
                continue;
            }
            // `%%` is a literal percent sign.
            if i + 1 < bytes.len() && bytes[i + 1] == b'%' {
                out.push('%');
                i += 2;
                continue;
            }
            // Parse `%[-][0][width][.precision]spec`.
            let mut j = i + 1;
            let mut left_align = false;
            if j < bytes.len() && bytes[j] == b'-' {
                left_align = true;
                j += 1;
            }
            let zero_pad = j < bytes.len() && bytes[j] == b'0';
            let wstart = j;
            while j < bytes.len() && bytes[j].is_ascii_digit() {
                j += 1;
            }
            let width_req: usize = fmt[wstart..j].parse().unwrap_or(0);
            // A width field of zero (`%0b`) requests the minimum width; an
            // absent field requests the full vector width.
            let has_width_field = j > wstart;
            let mut prec: Option<usize> = None;
            if j < bytes.len() && bytes[j] == b'.' {
                let pstart = j + 1;
                j = pstart;
                while j < bytes.len() && bytes[j].is_ascii_digit() {
                    j += 1;
                }
                prec = fmt[pstart..j].parse().ok();
            }
            if j >= bytes.len() {
                out.push('%');
                i += 1;
                continue;
            }
            let spec = (bytes[j] as char).to_ascii_lowercase();
            if !matches!(
                spec,
                'd' | 'h' | 'x' | 'b' | 'o' | 't' | 's' | 'c' | 'f' | 'e' | 'g' | 'm' | 'u' | 'z'
                    | 'v' | 'p'
            ) {
                // Unknown conversion: emit it verbatim rather than eating the
                // following characters.
                out.push_str(&fmt[i..j + 1]);
                i = j + 1;
                continue;
            }
            // `%m` expands to the hierarchical instance name and takes no argument.
            if spec == 'm' {
                out.push_str(inst_path);
                i = j + 1;
                continue;
            }
            if arg_idx >= args.len() {
                out.push_str(&fmt[i..j + 1]);
                i = j + 1;
                continue;
            }
            let arg_e = &args[arg_idx];
            arg_idx += 1;
            if spec == 's' {
                out.push_str(&self.eval_string(inst_path, locals, arg_e));
                i = j + 1;
                continue;
            }
            let raw_w = self.expr_raw_bit_width(inst_path, locals, arg_e);
            if raw_w > 64 && matches!(spec, 'x' | 'h' | 'b') {
                let wv = self.eval_wide_expr(inst_path, locals, arg_e);
                let formatted = match spec {
                    'x' | 'h' => wv.to_hex_string(),
                    _ => wv.to_bin_string(),
                };
                out.push_str(&formatted);
                i = j + 1;
                continue;
            }
            let v = self.eval_expr(inst_path, locals, arg_e);
            let w = self.expr_bit_width(inst_path, locals, arg_e).clamp(1, 64);
            // Only the low `w` bits of an expression are significant; mask away
            // any storage padding so `%h`/`%d` do not see stray X bits.
            let v = Logic4Val::new(v.aval & width_mask(w), v.bval & width_mask(w));
            let formatted = match spec {
                'x' | 'h' => {
                    if v.bval != 0 {
                        "x".to_string()
                    } else {
                        let digits = if width_req > 0 {
                            width_req
                        } else if has_width_field {
                            0
                        } else {
                            ((w as usize) + 3) / 4
                        };
                        if digits > 0 {
                            format!("{:0>width$x}", v.aval, width = digits)
                        } else {
                            format!("{:x}", v.aval)
                        }
                    }
                }
                'b' => {
                    if v.bval != 0 {
                        let bits = (0..w)
                            .rev()
                            .map(|bit| match ((v.aval >> bit) & 1, (v.bval >> bit) & 1) {
                                (0, 0) => '0',
                                (1, 0) => '1',
                                (0, 1) => 'z',
                                _ => 'x',
                            })
                            .collect::<String>();
                        if width_req > bits.len() {
                            format!("{}{bits}", "0".repeat(width_req - bits.len()))
                        } else {
                            bits
                        }
                    } else {
                        let digits = if width_req > 0 {
                            width_req
                        } else if has_width_field {
                            0
                        } else {
                            w as usize
                        };
                        if digits > 0 {
                            format!("{:0>width$b}", v.aval, width = digits)
                        } else {
                            format!("{:b}", v.aval)
                        }
                    }
                }
                'o' => {
                    if v.bval != 0 {
                        "x".to_string()
                    } else {
                        let digits = if width_req > 0 {
                            width_req
                        } else if has_width_field {
                            0
                        } else {
                            ((w as usize) + 2) / 3
                        };
                        if digits > 0 {
                            format!("{:0>width$o}", v.aval, width = digits)
                        } else {
                            format!("{:o}", v.aval)
                        }
                    }
                }
                'c' => char::from((v.aval & 0xff) as u8).to_string(),
                't' => {
                    if (v.bval & width_mask(w)) != 0 {
                        "x".to_string()
                    } else {
                        let unit_ps = self.module_scale_for_inst(inst_path).max(1);
                        let min_prec_ps = self
                            .system
                            .modules
                            .values()
                            .map(|m| m.timescale_prec_ps.max(1))
                            .min()
                            .unwrap_or(1000)
                            .max(1);
                        let scaled = if self.is_real_expr(inst_path, locals, arg_e) {
                            let val = f64::from_bits(v.aval);
                            ((val * (unit_ps as f64)) / (min_prec_ps as f64)).round() as u64
                        } else {
                            (((v.aval & width_mask(w)) as u128 * (unit_ps as u128))
                                / (min_prec_ps as u128)) as u64
                        };
                        let text = format!("{scaled}");
                        if pad_ints && !has_width_field {
                            let field = Self::default_int_field(64, false);
                            format!("{:>width$}", text, width = field)
                        } else {
                            text
                        }
                    }
                }
                'd' | 'u' | 'v' | 'p' => {
                    if (v.bval & width_mask(w)) != 0 {
                        "x".to_string()
                    } else {
                        let is_signed = spec == 'd' && self.expr_is_signed(inst_path, locals, arg_e);
                        let text = if is_signed {
                            format!("{}", sign_extend_i64(v.aval, w))
                        } else {
                            format!("{}", v.aval & width_mask(w))
                        };
                        if pad_ints && !has_width_field {
                            let field = Self::default_int_field(w, is_signed);
                            format!("{:>width$}", text, width = field)
                        } else {
                            text
                        }
                    }
                }
                'f' | 'e' | 'g' => {
                    let p = prec.unwrap_or(6);
                    let d = self.eval_real(inst_path, locals, arg_e);
                    match spec {
                        'f' => format!("{:.*}", p, d),
                        'e' => Self::format_c_e(d, p),
                        _ => Self::format_c_g(d, p),
                    }
                }
                _ => format!("{}", v.aval),
            };
            if width_req > formatted.len() {
                let pad = width_req - formatted.len();
                let pad_ch = if zero_pad { '0' } else { ' ' };
                if left_align {
                    out.push_str(&formatted);
                    out.push_str(&pad_ch.to_string().repeat(pad));
                } else {
                    out.push_str(&pad_ch.to_string().repeat(pad));
                    out.push_str(&formatted);
                }
            } else {
                out.push_str(&formatted);
            }
            i = j + 1;
        }
        while arg_idx < args.len() {
            match &args[arg_idx] {
                ProcExpr::StrLiteral(s) => out.push_str(s),
                other if self.is_string_expr(inst_path, locals, other) => {
                    let s = self.eval_string(inst_path, locals, other);
                    out.push_str(&s);
                }
                other if self.is_real_expr(inst_path, locals, other) => {
                    let d = self.eval_real(inst_path, locals, other);
                    out.push_str(&Self::format_c_g(d, 6));
                }
                other => {
                    let v = self.eval_expr(inst_path, locals, other);
                    let w = self.expr_bit_width(inst_path, locals, other).clamp(1, 64);
                    if (v.bval & width_mask(w)) != 0 {
                        out.push('x');
                    } else {
                        let is_signed = self.expr_is_signed(inst_path, locals, other);
                        let text = if is_signed {
                            format!("{}", sign_extend_i64(v.aval, w))
                        } else {
                            format!("{}", v.aval & width_mask(w))
                        };
                        if pad_ints {
                            let field = Self::default_int_field(w, is_signed);
                            out.push_str(&format!("{:>width$}", text, width = field));
                        } else {
                            out.push_str(&text);
                        }
                    }
                }
            }
            arg_idx += 1;
        }
        out
    }

    fn module_name_for_inst(&self, inst_path: &str) -> &str {
        self.inst_to_mod
            .get(inst_path)
            .map(String::as_str)
            .unwrap_or(self.system.top_module.as_str())
    }

    fn module_scale_for_inst(&self, inst_path: &str) -> u64 {
        self.inst_to_scale.get(inst_path).copied().unwrap_or(1000)
    }

    #[inline]
    fn record_line_hit_file(&mut self, file_idx: Option<usize>, line: usize) {
        let Some(fidx) = file_idx else {
            return;
        };
        if let Some(vec) = self.file_line_hits.get_mut(fidx) {
            if let Some(slot) = vec.get_mut(line) {
                *slot += 1;
                return;
            }
        }
        if let Some(extra) = self.file_line_extra.get_mut(fidx) {
            *extra.entry(line as u32).or_insert(0) += 1;
        }
    }

    #[inline]
    fn record_line_hit_inst(&mut self, inst_path: &str, line: usize) {
        let fidx = self.inst_to_file_idx.get(inst_path).copied();
        self.record_line_hit_file(fidx, line);
    }

    #[inline]
    fn record_branch_hit_inst(&mut self, inst_path: &str, branch_id: u32, arm_idx: usize) {
        let Some(fidx) = self.inst_to_file_idx.get(inst_path).copied() else {
            return;
        };
        if let Some(map) = self.file_branch_hits.get_mut(fidx) {
            *map.entry((branch_id, arm_idx)).or_insert(0) += 1;
        }
    }

    pub fn flush_coverage_to_ucdb(&mut self) {
        for (fidx, fname) in self.file_names_by_idx.iter().enumerate() {
            if let Some(fl) = self.ucdb.file_lines.get_mut(fname) {
                if let Some(hits) = self.file_line_hits.get_mut(fidx) {
                    for (ln, count) in hits.iter_mut().enumerate() {
                        if *count > 0 {
                            fl.record_hits(ln as u32, *count);
                            *count = 0;
                        }
                    }
                }
                if let Some(extra) = self.file_line_extra.get_mut(fidx) {
                    for (&ln, &count) in extra.iter() {
                        if count > 0 {
                            fl.record_hits(ln, count);
                        }
                    }
                    extra.clear();
                }
            }
            if let Some(fb) = self.ucdb.file_branches.get_mut(fname) {
                if let Some(bmap) = self.file_branch_hits.get_mut(fidx) {
                    for (&(bid, arm_idx), &count) in bmap.iter() {
                        if let Some(bp) = fb.branches.get_mut(&bid) {
                            if let Some(arm) = bp.arms.get_mut(arm_idx) {
                                arm.hit_count += count;
                            }
                        }
                    }
                    bmap.clear();
                }
            }
        }
        for (idx, tp_opt) in self.toggle_points.iter_mut().enumerate() {
            if let Some(tp) = tp_opt {
                if let Some(name) = self.id_to_name.get(idx) {
                    if let Some(dst) = self.ucdb.toggle_db.signals.get_mut(name) {
                        dst.merge(tp);
                    }
                }
                for b in &mut tp.bits {
                    b.toggled_01 = false;
                    b.toggled_10 = false;
                    b.count_01 = 0;
                    b.count_10 = 0;
                }
            }
        }
    }

    fn update_fsm_coverage(&mut self) {
        for (full_sig, val_map) in &self.fsm_value_maps {
            if let Some(&id) = self.net_ids.get(full_sig) {
                let v = self.netlist.read_net(id);
                if v.bval == 0 {
                    if let Some(state_name) = val_map.get(&(v.aval as i64)) {
                        self.ucdb.fsm_db.transition(full_sig, state_name);
                    }
                }
            }
        }
    }

    fn snapshot_short_signals(&self) -> HashMap<String, Logic4Val> {
        let mut map = HashMap::new();
        for (full, &id) in &self.net_ids {
            let short = full.rsplit('.').next().unwrap_or(full).to_string();
            let v = self.netlist.read_net(id);
            map.insert(short, v);
        }
        map
    }

    fn flush_vcd_timestep(&mut self) {
        self.flush_vcd_timestep_inner(false);
    }

    fn flush_vcd_timestep_inner(&mut self, force_header: bool) {
        use std::fmt::Write as _;
        const MAX_VCD_BODY_BYTES: usize = 8 * 1024 * 1024;
        if (!force_header && self.vcd_dump_file.is_none()) || self.id_to_name.is_empty() {
            return;
        }
        if self.vcd_body.len() >= MAX_VCD_BODY_BYTES {
            return;
        }
        if !self.vcd_header_written {
            self.vcd_header_written = true;
            let _ = writeln!(self.vcd_body, "$date\n   November 26, 2026\n$end");
            let _ = writeln!(self.vcd_body, "$version\n   UltraSim IEEE 1800-2023 Procedural Engine\n$end");
            let _ = writeln!(self.vcd_body, "$timescale 1ps $end");
            let _ = writeln!(self.vcd_body, "$scope module {} $end", self.system.top_module);
            for (i, full) in self.id_to_name.iter().enumerate() {
                let clean = full.replace('.', "_");
                let w = self.net_widths[i].max(1);
                let _ = writeln!(self.vcd_body, "$var wire {} {} {} $end", w, self.vcd_syms[i], clean);
            }
            let _ = writeln!(self.vcd_body, "$upscope $end");
            let _ = writeln!(self.vcd_body, "$enddefinitions $end");
        }
        if self.vcd_last_time == Some(self.sim_time_ps) {
            return;
        }
        self.vcd_last_time = Some(self.sim_time_ps);
        let _ = writeln!(self.vcd_body, "#{}", self.sim_time_ps);
        for (i, &val) in self.netlist.current_values().iter().enumerate() {
            if i >= self.vcd_syms.len() {
                break;
            }
            if self.vcd_body.len() >= MAX_VCD_BODY_BYTES {
                let _ = writeln!(self.vcd_body, "$comment VCD capture capped at 8 MiB $end");
                break;
            }
            let w = self.net_widths[i].max(1);
            if w == 1 {
                let ch = if val.bval & 1 != 0 {
                    if val.aval & 1 != 0 { 'x' } else { 'z' }
                } else if val.aval & 1 != 0 {
                    '1'
                } else {
                    '0'
                };
                let _ = writeln!(self.vcd_body, "{ch}{}", self.vcd_syms[i]);
            } else {
                let _ = write!(self.vcd_body, "b");
                for b in (0..w).rev() {
                    let av = (val.aval >> b) & 1;
                    let bv = (val.bval >> b) & 1;
                    let c = match (av, bv) {
                        (0, 0) => '0',
                        (1, 0) => '1',
                        (0, 1) => 'z',
                        _ => 'x',
                    };
                    let _ = write!(self.vcd_body, "{c}");
                }
                let _ = writeln!(self.vcd_body, " {}", self.vcd_syms[i]);
            }
            self.vcd_changes += 1;
        }
    }

    /// Return the full IEEE 1364 VCD text captured during live execution.
    pub fn export_vcd_string(&mut self) -> String {
        if !self.vcd_header_written {
            self.flush_vcd_timestep_inner(true);
        }
        self.vcd_body.clone()
    }

    /// Collect live IEEE 1801 SAIF switching activity stats per net and render `.saif` file text.
    pub fn export_saif_string(&self) -> (Vec<SaifNetStats>, String) {
        use std::fmt::Write as _;
        let mut stats = Vec::with_capacity(self.id_to_name.len());
        let mut out = String::new();
        let _ = writeln!(out, "(SAIFILE");
        let _ = writeln!(out, "(SAIFVERSION \"2.0\")");
        let _ = writeln!(out, "(TIMESCALE 1 ps)");
        let _ = writeln!(out, "(DURATION {})", self.sim_time_ps);
        let _ = writeln!(out, "(INSTANCE {}", self.system.top_module);
        let _ = writeln!(out, "  (NET");
        for (i, full) in self.id_to_name.iter().enumerate() {
            let item = SaifNetStats {
                signal_path: full.clone(),
                width: self.net_widths[i],
                t0_ps: self.saif_t0_ps[i],
                t1_ps: self.saif_t1_ps[i],
                tx_ps: self.saif_tx_ps[i],
                tc_toggles: self.toggle_counts[i],
            };
            let _ = writeln!(
                out,
                "    ({} (T0 {}) (T1 {}) (TX {}) (TC {}))",
                full, item.t0_ps, item.t1_ps, item.tx_ps, item.tc_toggles
            );
            stats.push(item);
        }
        let _ = writeln!(out, "  )\n)\n)");
        (stats, out)
    }

    /// Finalize UCDB assertion stats & return a live multi-domain summary.
    pub fn summary(&mut self) -> UltraSimSummary {
        self.flush_coverage_to_ucdb();
        let stats = self.sva_engine.get_stats();
        self.ucdb.assertion_metrics.total_assertions = stats.len();
        self.ucdb.assertion_metrics.passed_assertions = stats
            .iter()
            .filter(|s| s.2.passes > 0 && s.2.failures == 0)
            .count();
        self.ucdb.assertion_metrics.failed_assertions =
            stats.iter().filter(|s| s.2.failures > 0).count();
        self.ucdb.assertion_metrics.vacuous_passes =
            stats.iter().map(|s| s.2.vacuous_passes as usize).sum();

        let pstats = self.parallel_sched.stats();
        let (_, _, l_pct) = self.ucdb.line_coverage_summary();
        let (_, _, b_pct) = self.ucdb.branch_coverage_summary();
        let (_, _, t_pct) = self.ucdb.toggle_coverage_summary();
        let (_, _, fs_pct) = self.ucdb.fsm_state_summary();
        let overall = self.ucdb.overall_cumulative_coverage();

        UltraSimSummary {
            top_module: self.system.top_module.clone(),
            finished_by_stmt: self.finished,
            tb_failed: self.tb_failed,
            sim_time_ps: self.sim_time_ps,
            delta_cycles: self.total_delta_cycles,
            events_executed: self.total_events_executed,
            nba_commits: self.total_nba_commits,
            active_evaluations: self.total_active_evals,
            sequential_pdes_batches: pstats.sequential_batches,
            parallel_pdes_batches: pstats.parallel_batches,
            sva_assertions_total: self.ucdb.assertion_metrics.total_assertions,
            sva_assertions_passed: self.ucdb.assertion_metrics.passed_assertions,
            sva_assertions_failed: self.ucdb.assertion_metrics.failed_assertions,
            ucis_line_pct: l_pct,
            ucis_branch_pct: b_pct,
            ucis_toggle_pct: t_pct,
            ucis_fsm_state_pct: fs_pct,
            ucis_overall_pct: overall,
            timing_violations: self.timing_violations_log.len(),
            display_lines: self.display_logs.len(),
            vcd_changes_recorded: self.vcd_changes,
        }
    }

    fn eval_fast_expr(&self, expr: &FastExpr) -> Logic4Val {
        match expr {
            FastExpr::Lit { val, .. } => *val,
            FastExpr::Net { id, .. } => self.netlist.read_net(*id),
            FastExpr::BitSelect { id, idx } => {
                let i = self.eval_fast_expr(idx).aval as u32;
                if i >= 64 {
                    Logic4Val::SCALAR_X
                } else {
                    let base = self.netlist.read_net(*id);
                    Logic4Val::new((base.aval >> i) & 1, (base.bval >> i) & 1)
                }
            }
            FastExpr::PartSelect { id, lo, mask, .. } => {
                let base = self.netlist.read_net(*id);
                Logic4Val::new((base.aval >> lo) & mask, (base.bval >> lo) & mask)
            }
            FastExpr::Unary { op, expr, width, .. } => {
                let v = self.eval_fast_expr(expr);
                let mask = width_mask(*width);
                match op {
                    UnaryOp::Not => {
                        if (v.bval & mask) != 0 {
                            Logic4Val::SCALAR_X
                        } else {
                            Logic4Val::scalar_bool((v.aval & mask) == 0)
                        }
                    }
                    UnaryOp::BitNot => v.bit_not(),
                    UnaryOp::Plus => v,
                    UnaryOp::Neg => {
                        if (v.bval & mask) != 0 {
                            Logic4Val::X
                        } else {
                            Logic4Val::from_u64((-(v.aval as i64)) as u64)
                        }
                    }
                    UnaryOp::RedAnd => sim_core::reductions::reduction_and(&v, mask),
                    UnaryOp::RedOr => sim_core::reductions::reduction_or(&v, mask),
                    UnaryOp::RedXor => sim_core::reductions::reduction_xor(&v, mask),
                    UnaryOp::RedNand => {
                        let all1 = (v.bval & mask) == 0 && (v.aval & mask) == mask;
                        Logic4Val::scalar_bool(!all1)
                    }
                    UnaryOp::RedNor => Logic4Val::scalar_bool((v.aval & mask) == 0),
                    UnaryOp::RedXnor => {
                        Logic4Val::scalar_bool((((v.aval & mask).count_ones()) & 1) == 0)
                    }
                }
            }
            FastExpr::Binary {
                op,
                lhs,
                rhs,
                lw,
                rw,
                both_signed,
                ..
            } => {
                if matches!(op, BinaryOp::LogAnd | BinaryOp::LogOr) {
                    let lv = self.eval_fast_expr(lhs);
                    let lt = Self::val_logical_truth(lv, *lw);
                    match (op, lt) {
                        (BinaryOp::LogAnd, Some(false)) => return Logic4Val::scalar_bool(false),
                        (BinaryOp::LogOr, Some(true)) => return Logic4Val::scalar_bool(true),
                        _ => {}
                    }
                    let rv = self.eval_fast_expr(rhs);
                    let rt = Self::val_logical_truth(rv, *rw);
                    return match (op, lt, rt) {
                        (BinaryOp::LogAnd, Some(true), Some(b)) => Logic4Val::scalar_bool(b),
                        (BinaryOp::LogAnd, _, Some(false)) => Logic4Val::scalar_bool(false),
                        (BinaryOp::LogOr, Some(false), Some(b)) => Logic4Val::scalar_bool(b),
                        (BinaryOp::LogOr, _, Some(true)) => Logic4Val::scalar_bool(true),
                        _ => Logic4Val::SCALAR_X,
                    };
                }
                let l = self.eval_fast_expr(lhs);
                let r = self.eval_fast_expr(rhs);
                let ml = width_mask(*lw);
                let mr = width_mask(*rw);
                match op {
                    BinaryOp::BitAnd => l.bit_and(&r),
                    BinaryOp::BitOr => l.bit_or(&r),
                    BinaryOp::BitXor => l.bit_xor(&r),
                    BinaryOp::BitXnor => l.bit_xor(&r).bit_not(),
                    BinaryOp::Add => {
                        if (l.bval & ml) != 0 || (r.bval & mr) != 0 {
                            Logic4Val::X
                        } else {
                            Logic4Val::from_u64((l.aval & ml).wrapping_add(r.aval & mr))
                        }
                    }
                    BinaryOp::Sub => {
                        if (l.bval & ml) != 0 || (r.bval & mr) != 0 {
                            Logic4Val::X
                        } else {
                            Logic4Val::from_u64((l.aval & ml).wrapping_sub(r.aval & mr))
                        }
                    }
                    BinaryOp::Mul => {
                        if (l.bval & ml) != 0 || (r.bval & mr) != 0 {
                            Logic4Val::X
                        } else {
                            Logic4Val::from_u64((l.aval & ml).wrapping_mul(r.aval & mr))
                        }
                    }
                    BinaryOp::Shl => {
                        if (r.bval & mr) != 0 {
                            Logic4Val::X
                        } else {
                            let s = r.aval & mr;
                            if s >= 64 {
                                Logic4Val::ZERO
                            } else {
                                Logic4Val::new(l.aval << s, l.bval << s)
                            }
                        }
                    }
                    BinaryOp::Shr | BinaryOp::AShr => {
                        if (r.bval & mr) != 0 {
                            Logic4Val::X
                        } else {
                            let s = r.aval & mr;
                            if matches!(op, BinaryOp::AShr) && lhs.is_signed() {
                                if s >= 64 {
                                    let sign = if (l.aval >> (*lw - 1)) & 1 != 0 { !0u64 } else { 0 };
                                    Logic4Val::from_u64(sign)
                                } else {
                                    let la = sign_extend_i64(l.aval, *lw) >> s;
                                    Logic4Val::new((la as u64) & ml, (l.bval & ml) >> s)
                                }
                            } else if s >= 64 {
                                Logic4Val::ZERO
                            } else {
                                Logic4Val::new((l.aval & ml) >> s, (l.bval & ml) >> s)
                            }
                        }
                    }
                    BinaryOp::Eq | BinaryOp::Neq => {
                        if (l.bval & ml) != 0 || (r.bval & mr) != 0 {
                            Logic4Val::SCALAR_X
                        } else {
                            let eq = if *both_signed {
                                sign_extend_i64(l.aval, *lw) == sign_extend_i64(r.aval, *rw)
                            } else {
                                (l.aval & ml) == (r.aval & mr)
                            };
                            Logic4Val::scalar_bool(if matches!(op, BinaryOp::Eq) { eq } else { !eq })
                        }
                    }
                    BinaryOp::CaseEq | BinaryOp::CaseNeq => {
                        let mw = (*lw).max(*rw);
                        let mm = width_mask(mw);
                        let (la, lb) = if *both_signed {
                            (
                                (sign_extend_i64(l.aval, *lw) as u64) & mm,
                                (sign_extend_i64(l.bval, *lw) as u64) & mm,
                            )
                        } else {
                            (l.aval & ml, l.bval & ml)
                        };
                        let (ra, rb) = if *both_signed {
                            (
                                (sign_extend_i64(r.aval, *rw) as u64) & mm,
                                (sign_extend_i64(r.bval, *rw) as u64) & mm,
                            )
                        } else {
                            (r.aval & mr, r.bval & mr)
                        };
                        let eq = la == ra && lb == rb;
                        Logic4Val::scalar_bool(if matches!(op, BinaryOp::CaseEq) { eq } else { !eq })
                    }
                    BinaryOp::Lt | BinaryOp::Le | BinaryOp::Gt | BinaryOp::Ge => {
                        if (l.bval & ml) != 0 || (r.bval & mr) != 0 {
                            Logic4Val::SCALAR_X
                        } else if *both_signed {
                            let ls = sign_extend_i64(l.aval, *lw);
                            let rs = sign_extend_i64(r.aval, *rw);
                            let res = match op {
                                BinaryOp::Lt => ls < rs,
                                BinaryOp::Le => ls <= rs,
                                BinaryOp::Gt => ls > rs,
                                BinaryOp::Ge => ls >= rs,
                                _ => unreachable!(),
                            };
                            Logic4Val::scalar_bool(res)
                        } else {
                            let lu = l.aval & ml;
                            let ru = r.aval & mr;
                            let res = match op {
                                BinaryOp::Lt => lu < ru,
                                BinaryOp::Le => lu <= ru,
                                BinaryOp::Gt => lu > ru,
                                BinaryOp::Ge => lu >= ru,
                                _ => unreachable!(),
                            };
                            Logic4Val::scalar_bool(res)
                        }
                    }
                    _ => Logic4Val::X,
                }
            }
            FastExpr::Ternary {
                cond,
                cond_w,
                t,
                f,
                ..
            } => {
                let cv = self.eval_fast_expr(cond);
                let cm = width_mask(*cond_w);
                if (cv.bval & cm) == 0 && (cv.aval & cm) != 0 {
                    self.eval_fast_expr(t)
                } else {
                    self.eval_fast_expr(f)
                }
            }
        }
    }

    fn exec_fast_assign(&mut self, fa: &FastAssign) -> bool {
        let raw = self.eval_fast_expr(&fa.expr);
        let cast = Self::cast_logic_val(
            raw,
            fa.expr.width(),
            false,
            fa.expr.is_signed(),
            fa.dst_w,
            false,
            fa.dst_two_state,
        );
        self.netlist.set_active_direct(fa.dst, cast)
    }

    fn exec_fast_stmts(&mut self, stmts: &[FastStmt]) -> bool {
        let mut changed = false;
        for s in stmts {
            match s {
                FastStmt::Blocking(fa) => {
                    if self.exec_fast_assign(fa) {
                        changed = true;
                    }
                }
                FastStmt::NonBlocking(fa) => {
                    let raw = self.eval_fast_expr(&fa.expr);
                    let cast = Self::cast_logic_val(
                        raw,
                        fa.expr.width(),
                        false,
                        fa.expr.is_signed(),
                        fa.dst_w,
                        false,
                        fa.dst_two_state,
                    );
                    self.netlist.stage_nba_update(fa.dst, cast);
                }
                FastStmt::If {
                    cond,
                    cond_w,
                    then_body,
                    else_body,
                } => {
                    let cv = self.eval_fast_expr(cond);
                    let cm = width_mask(*cond_w);
                    let branch = if (cv.bval & cm) == 0 && (cv.aval & cm) != 0 {
                        then_body
                    } else {
                        else_body
                    };
                    if self.exec_fast_stmts(branch) {
                        changed = true;
                    }
                }
            }
        }
        changed
    }
}

fn try_lower_fast_expr<F>(expr: &ProcExpr, resolve: &F) -> Option<FastExpr>
where
    F: Fn(&str) -> Option<(FlatNetId, u32, bool, bool)>,
{
    match expr {
        ProcExpr::Literal {
            aval,
            bval,
            width,
            is_unsized_fill: false,
            is_signed,
        } => {
            let w = (*width).clamp(1, 64);
            Some(FastExpr::Lit {
                val: mask_to_width(Logic4Val::new(*aval, *bval), w),
                width: w,
                is_signed: *is_signed,
            })
        }
        ProcExpr::Ident(n) => {
            let (id, width, is_signed, _) = resolve(n)?;
            Some(FastExpr::Net {
                id,
                width,
                is_signed,
            })
        }
        ProcExpr::BitSelect { name, index } => {
            let (id, _, _, _) = resolve(name)?;
            let idx = Box::new(try_lower_fast_expr(index, resolve)?);
            Some(FastExpr::BitSelect { id, idx })
        }
        ProcExpr::PartSelect { name, msb, lsb } => {
            let (id, _, _, _) = resolve(name)?;
            let lo = (*lsb).min(*msb) as u32;
            let width = ((*msb).abs_diff(*lsb) + 1).clamp(1, 64) as u32;
            if lo >= 64 {
                return None;
            }
            Some(FastExpr::PartSelect {
                id,
                lo,
                mask: width_mask(width),
                width,
            })
        }
        ProcExpr::Unary { op, expr } => {
            let inner = Box::new(try_lower_fast_expr(expr, resolve)?);
            let width = match op {
                UnaryOp::Not
                | UnaryOp::RedAnd
                | UnaryOp::RedNand
                | UnaryOp::RedOr
                | UnaryOp::RedNor
                | UnaryOp::RedXor
                | UnaryOp::RedXnor => 1,
                UnaryOp::Plus | UnaryOp::BitNot | UnaryOp::Neg => inner.width(),
            };
            let is_signed = matches!(op, UnaryOp::Plus | UnaryOp::BitNot | UnaryOp::Neg)
                && inner.is_signed();
            Some(FastExpr::Unary {
                op: *op,
                expr: inner,
                width,
                is_signed,
            })
        }
        ProcExpr::Binary { op, lhs, rhs } => {
            if !matches!(
                op,
                BinaryOp::BitAnd
                    | BinaryOp::BitOr
                    | BinaryOp::BitXor
                    | BinaryOp::BitXnor
                    | BinaryOp::Add
                    | BinaryOp::Sub
                    | BinaryOp::Mul
                    | BinaryOp::Shl
                    | BinaryOp::Shr
                    | BinaryOp::AShr
                    | BinaryOp::Eq
                    | BinaryOp::Neq
                    | BinaryOp::CaseEq
                    | BinaryOp::CaseNeq
                    | BinaryOp::Lt
                    | BinaryOp::Le
                    | BinaryOp::Gt
                    | BinaryOp::Ge
                    | BinaryOp::LogAnd
                    | BinaryOp::LogOr
            ) {
                return None;
            }
            let l = Box::new(try_lower_fast_expr(lhs, resolve)?);
            let r = Box::new(try_lower_fast_expr(rhs, resolve)?);
            let lw = l.width();
            let rw = r.width();
            let both_signed = l.is_signed() && r.is_signed();
            let width = match op {
                BinaryOp::Eq
                | BinaryOp::Neq
                | BinaryOp::CaseEq
                | BinaryOp::CaseNeq
                | BinaryOp::Lt
                | BinaryOp::Le
                | BinaryOp::Gt
                | BinaryOp::Ge
                | BinaryOp::LogAnd
                | BinaryOp::LogOr => 1,
                BinaryOp::Shl | BinaryOp::Shr | BinaryOp::AShr => lw,
                _ => lw.max(rw),
            };
            let is_signed = !matches!(
                op,
                BinaryOp::Eq
                    | BinaryOp::Neq
                    | BinaryOp::CaseEq
                    | BinaryOp::CaseNeq
                    | BinaryOp::Lt
                    | BinaryOp::Le
                    | BinaryOp::Gt
                    | BinaryOp::Ge
                    | BinaryOp::LogAnd
                    | BinaryOp::LogOr
            ) && both_signed;
            Some(FastExpr::Binary {
                op: *op,
                lhs: l,
                rhs: r,
                lw,
                rw,
                both_signed,
                width,
                is_signed,
            })
        }
        ProcExpr::Ternary {
            cond,
            then_expr,
            else_expr,
        } => {
            let c = Box::new(try_lower_fast_expr(cond, resolve)?);
            let cw = c.width();
            let t = Box::new(try_lower_fast_expr(then_expr, resolve)?);
            let f = Box::new(try_lower_fast_expr(else_expr, resolve)?);
            let width = t.width().max(f.width());
            let is_signed = t.is_signed() && f.is_signed();
            Some(FastExpr::Ternary {
                cond: c,
                cond_w: cw,
                t,
                f,
                width,
                is_signed,
            })
        }
        _ => None,
    }
}

fn try_lower_fast_assign<F>(
    target: &AssignTarget,
    expr: &ProcExpr,
    resolve: &F,
) -> Option<FastAssign>
where
    F: Fn(&str) -> Option<(FlatNetId, u32, bool, bool)>,
{
    let AssignTarget::Signal(name) = target else {
        return None;
    };
    let (dst, dst_w, _, dst_two_state) = resolve(name)?;
    let fexpr = try_lower_fast_expr(expr, resolve)?;
    Some(FastAssign {
        dst,
        dst_w,
        dst_two_state,
        expr: fexpr,
    })
}

fn try_lower_fast_stmts<F>(stmts: &[ProcStmt], resolve: &F) -> Option<Vec<FastStmt>>
where
    F: Fn(&str) -> Option<(FlatNetId, u32, bool, bool)>,
{
    let mut out = Vec::with_capacity(stmts.len());
    for s in stmts {
        match s {
            ProcStmt::BlockingAssign { target, expr, .. } => {
                out.push(FastStmt::Blocking(try_lower_fast_assign(
                    target, expr, resolve,
                )?));
            }
            ProcStmt::NonBlockingAssign { target, expr, .. } => {
                out.push(FastStmt::NonBlocking(try_lower_fast_assign(
                    target, expr, resolve,
                )?));
            }
            ProcStmt::IfElse {
                cond,
                then_body,
                else_body,
                ..
            } => {
                let fcond = try_lower_fast_expr(cond, resolve)?;
                let cw = fcond.width();
                out.push(FastStmt::If {
                    cond: fcond,
                    cond_w: cw,
                    then_body: try_lower_fast_stmts(then_body, resolve)?,
                    else_body: try_lower_fast_stmts(else_body, resolve)?,
                });
            }
            _ => return None,
        }
    }
    Some(out)
}

/// Packs the first eight bytes of a string into a `u64`, most-significant byte
/// first, which is the numeric value SystemVerilog assigns to a string in a
/// packed-vector context.
fn pack_string(s: &str) -> u64 {
    // Only the low 64 bits are representable; SystemVerilog right-aligns the
    // string, so keep the *last* eight bytes.
    let all: Vec<u8> = s.bytes().collect();
    let start = all.len().saturating_sub(8);
    let bytes = &all[start..];
    let mut acc = 0u64;
    for (i, b) in bytes.iter().enumerate() {
        let shift = 8 * (bytes.len() - 1 - i);
        acc |= (*b as u64) << shift;
    }
    acc
}

fn width_mask(width: u32) -> u64 {
    if width >= 64 {
        !0u64
    } else if width == 0 {
        0
    } else {
        (1u64 << width) - 1
    }
}

fn mask_to_width(val: Logic4Val, width: u32) -> Logic4Val {
    let m = width_mask(width);
    Logic4Val::new(val.aval & m, val.bval & m)
}

fn vcd_symbol_for_id(mut idx: usize) -> String {
    let mut s = String::new();
    loop {
        let ch = (b'!' + ((idx % 94) as u8)) as char;
        s.push(ch);
        if idx < 94 {
            break;
        }
        idx = idx / 94 - 1;
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_binary_nand_nor_xnor_four_state_results() {
        let sv = r#"
module tb_ops;
    logic a, b;
    wire nand_o, nor_o, xnor_o;
    assign nand_o = a ~& b;
    assign nor_o = a ~| b;
    assign xnor_o = a ~^ b;
    initial begin a = 1'b0; b = 1'b0; #1; $finish; end
endmodule
"#;
        let mut engine = UltraSimEngine::from_sources(&[("ops.sv", sv)], &[], None)
            .expect("compile bitwise operator test");
        let summary = engine.run_until(10_000).expect("run bitwise operator test");
        assert!(summary.finished_by_stmt);
        assert_eq!(engine.read_signal("nand_o").unwrap().1.aval & 1, 1);
        assert_eq!(engine.read_signal("nor_o").unwrap().1.aval & 1, 1);
        assert_eq!(engine.read_signal("xnor_o").unwrap().1.aval & 1, 1);

        let unknown = r#"
module tb_unknown;
    logic a, b;
    wire xnor_o;
    assign xnor_o = a ~^ b;
endmodule
"#;
        let mut engine = UltraSimEngine::from_sources(&[("unknown.sv", unknown)], &[], None)
            .expect("compile unknown XNOR test");
        engine.run_until(1).expect("run unknown XNOR test");
        assert_ne!(engine.read_signal("xnor_o").unwrap().1.bval & 1, 0);
    }

    #[test]
    fn test_execute_fifo_controller_tb_with_real_fsm_memory_and_coverage() {
        let dut_sv = include_str!("../../../fifo_controller.sv");
        let tb_sv = include_str!("../../../tb_fifo_controller.sv");
        let mut engine = UltraSimEngine::from_sources(
            &[
                ("fifo_controller.sv", dut_sv),
                ("tb_fifo_controller.sv", tb_sv),
            ],
            &[],
            None,
        )
        .expect("build UltraSimEngine");
        engine.enable_vcd_capture("work/vsim.vcd");

        let summary = engine.run_until(2_000_000).expect("run fifo tb");
        assert!(summary.finished_by_stmt, "$finish should terminate simulation");
        assert!(summary.sim_time_ps > 20_000);
        assert!(summary.nba_commits > 10);
        assert!(summary.ucis_line_pct > 50.0);
        assert!(summary.ucis_fsm_state_pct > 50.0);

        // Verify real hardware XOR readback (`wdata ^ 32'h55555555`) occurred on last burst write!
        // Last burst write i=7 wrote 32'hA000_0007 -> rdata should equal 0xA000_0007 ^ 0x5555_5555 = 0xF555_5552!
        let (_, rdata_val, _) = engine.read_signal("dut.rdata").expect("read dut.rdata");
        assert_eq!(rdata_val.aval, 0xA000_0007 ^ 0x5555_5555);
        assert!(engine.display_logs.iter().any(|l| l.contains("Simulation completed successfully")));

        let vcd = engine.export_vcd_string();
        assert!(vcd.contains("$dumpvars") || vcd.contains("$var wire"));
        let (_, saif) = engine.export_saif_string();
        assert!(saif.contains("(SAIFILE") && saif.contains("(TC "));
    }

    #[test]
    fn test_localparam_case_fsm_and_apb_execution() {
        let apb_sv = r#"
module apb_param_slave #(
    parameter int DATA_WIDTH = 32
)(
    input  logic pclk,
    input  logic presetn,
    input  logic psel,
    input  logic penable,
    input  logic pwrite,
    input  logic [7:0] paddr,
    input  logic [DATA_WIDTH-1:0] pwdata,
    output logic [DATA_WIDTH-1:0] prdata,
    output logic pready
);
    localparam logic [1:0] IDLE = 2'd0, SETUP = 2'd1, ACCESS = 2'd2;
    logic [1:0] apb_state, next_state;
    logic [DATA_WIDTH-1:0] regs [0:15];

    always_comb begin
        next_state = apb_state;
        pready = 1'b0;
        case (apb_state)
            IDLE:   if (psel && !penable) next_state = SETUP;
            SETUP:  if (psel && penable)  next_state = ACCESS;
            ACCESS: begin
                pready = 1'b1;
                if (psel && !penable) next_state = SETUP;
                else next_state = IDLE;
            end
            default: next_state = IDLE;
        endcase
    end

    always_ff @(posedge pclk or negedge presetn) begin
        if (!presetn) begin
            apb_state <= IDLE;
            prdata <= 32'd0;
        end else begin
            apb_state <= next_state;
            if (apb_state == ACCESS) begin
                if (pwrite) regs[paddr[5:2]] <= pwdata;
                else prdata <= regs[paddr[5:2]];
            end
        end
    end
endmodule

module tb_apb_param;
    logic pclk, presetn, psel, penable, pwrite, pready;
    logic [7:0] paddr;
    logic [31:0] pwdata, prdata;

    apb_param_slave dut (
        .pclk(pclk), .presetn(presetn), .psel(psel), .penable(penable),
        .pwrite(pwrite), .paddr(paddr), .pwdata(pwdata), .prdata(prdata), .pready(pready)
    );

    always #5 pclk = ~pclk;

    initial begin
        pclk = 0; presetn = 0; psel = 0; penable = 0; pwrite = 0; paddr = 0; pwdata = 0;
        #15 presetn = 1;
        // APB Write 0xCAFE_1234 to 0x04
        @(posedge pclk); psel = 1; pwrite = 1; paddr = 8'h04; pwdata = 32'hCAFE_1234;
        @(posedge pclk); penable = 1;
        @(posedge pclk); while (!pready) @(posedge pclk);
        psel = 0; penable = 0;
        // APB Read back from 0x04
        @(posedge pclk); psel = 1; pwrite = 0; paddr = 8'h04;
        @(posedge pclk); penable = 1;
        @(posedge pclk); while (!pready) @(posedge pclk);
        psel = 0; penable = 0;
        repeat(4) @(posedge pclk);
        $finish;
    end
endmodule
"#;
        let mut engine = UltraSimEngine::from_sources(&[("apb_param.sv", apb_sv)], &[], None)
            .expect("compile APB localparam design");
        let summary = engine.run_until(500_000).expect("run APB simulation");
        assert!(summary.finished_by_stmt);
        let (_, rdata, _) = engine.read_signal("dut.prdata").expect("read dut.prdata");
        assert_eq!(rdata.aval, 0xCAFE_1234);
        let fsm = engine
            .ucdb
            .fsm_db
            .fsms
            .get("tb_apb_param.dut.apb_state")
            .expect("localparam FSM auto-registered");
        assert!(fsm.visited_states.contains("IDLE"));
        assert!(fsm.visited_states.contains("SETUP"));
        assert!(fsm.visited_states.contains("ACCESS"));
        assert_eq!(fsm.state_coverage_percentage(), 100.0);
    }

    #[test]
    fn test_corner_case_rtl_constructs_execution() {
        let corner_sv = r#"
`define PACK_NIBBLES(hi, lo) {hi, lo}

module param_adder #(parameter W = 4) (a, b, cin, sum, cout);
    input [W-1:0] a, b;
    input cin;
    output reg [W-1:0] sum;
    output reg cout;
    always @(a or b or cin) begin
        {cout, sum} = a + b + cin;
    end
endmodule

module tb_corners;
    logic [7:0] a, b, res_sum;
    logic cout;
    logic [15:0] vec;
    logic [7:0] rep_val;
    logic [3:0] ps_up, ps_dn;
    logic [7:0] mem [0:3];
    logic signed [7:0] s_neg;
    logic [63:0] u64_big, sh_big;
    logic [3:0] cz_out, cx_out;
    logic [3:0] all_ones;
    logic red_and, red_nand, red_nor, red_xnor;
    logic [7:0] fn_out, task_out;
    integer idx, clog_v;
    int rev_acc;
    logic [7:0] xnor_v, pow_v;

    function automatic [7:0] parity_mix(input [7:0] x);
        reg [7:0] tmp;
        begin
            tmp = x ^ 8'h5A;
            return tmp + 8'd1;
        end
    endfunction

    task automatic double_plus(input [7:0] v, output [7:0] y);
        begin
            y = (v << 1) + 8'd3;
        end
    endtask

    param_adder #(.W(8)) u_add (a, b, 1'b1, res_sum, cout);

    initial begin
        a = 8'hF0;
        b = 8'h20;
        #1;
        // Signed/unsigned, shifts >= 64, reductions, concat/replication, part-selects
        rep_val = {4{2'b10}};
        vec = 16'h0000;
        vec[8 +: 4] = 4'hC;
        vec[3 -: 4] = 4'hA;
        ps_up = vec[11 -: 4];
        ps_dn = `PACK_NIBBLES(2'b01, 2'b01);

        for (idx = 0; idx < 4; idx = idx + 1) begin
            mem[idx] = 8'h10 + idx;
        end
        rev_acc = 0;
        for (idx = 3; idx >= 0; idx = idx - 1) begin
            rev_acc = rev_acc + mem[idx];
        end

        s_neg = -8'sd16;
        u64_big = 64'h8000_0000_0000_0001;
        sh_big = (64'd1 << 64) | (64'hF000_0000_0000_0000 >> 60);
        all_ones = 4'b1111;
        red_and = &all_ones;
        red_nand = ~&all_ones;
        red_nor = ~|4'b0000;
        red_xnor = ~^4'b1100;
        clog_v = $clog2(17);
        xnor_v = 8'h0F ~^ 8'hF0;
        pow_v = 2 ** 6;

        casez (4'b1010)
            4'b0???: cz_out = 4'd1;
            4'b1?1?: cz_out = 4'd7;
            default: cz_out = 4'd9;
        endcase
        casex (4'b1x01)
            4'b1001: cx_out = 4'd5;
            default: cx_out = 4'd0;
        endcase

        fn_out = parity_mix(8'h05);
        double_plus(8'd10, task_out);
        #5;
        $finish;
    end
endmodule
"#;
        let mut engine = UltraSimEngine::from_sources(&[("tb_corners.sv", corner_sv)], &[], None)
            .expect("compile corner cases");
        let summary = engine.run_until(100_000).expect("run corner cases");
        assert!(summary.finished_by_stmt);
        assert!(!summary.tb_failed);
        assert_eq!(engine.read_signal("res_sum").unwrap().1.aval, 0x11);
        assert_eq!(engine.read_signal("cout").unwrap().1.aval, 1);
        assert_eq!(engine.read_signal("rep_val").unwrap().1.aval, 0b10_10_10_10);
        assert_eq!(engine.read_signal("ps_up").unwrap().1.aval, 0xC);
        assert_eq!(engine.read_signal("vec").unwrap().1.aval, 0x0C0A);
        assert_eq!(engine.read_signal("ps_dn").unwrap().1.aval, 0b0101);
        // 0x10 + 0x11 + 0x12 + 0x13 = 0x46 = 70
        assert_eq!(engine.read_signal("rev_acc").unwrap().1.aval, 70);
        assert_eq!(engine.read_signal("sh_big").unwrap().1.aval, 0xF);
        assert_eq!(engine.read_signal("red_and").unwrap().1.aval, 1);
        assert_eq!(engine.read_signal("red_nand").unwrap().1.aval, 0);
        assert_eq!(engine.read_signal("red_nor").unwrap().1.aval, 1);
        assert_eq!(engine.read_signal("red_xnor").unwrap().1.aval, 1);
        assert_eq!(engine.read_signal("clog_v").unwrap().1.aval, 5);
        assert_eq!(engine.read_signal("xnor_v").unwrap().1.aval & 0xFF, 0x00);
        assert_eq!(engine.read_signal("pow_v").unwrap().1.aval, 64);
        assert_eq!(engine.read_signal("cz_out").unwrap().1.aval, 7);
        assert_eq!(engine.read_signal("cx_out").unwrap().1.aval, 5);
        assert_eq!(engine.read_signal("fn_out").unwrap().1.aval, (0x05 ^ 0x5A) + 1);
        assert_eq!(engine.read_signal("task_out").unwrap().1.aval, 23);
        assert_eq!(
            engine
                .eval_expr("tb_corners", &HashMap::new(), &ProcExpr::Binary {
                    op: BinaryOp::Gt,
                    lhs: Box::new(ProcExpr::Ident("u64_big".into())),
                    rhs: Box::new(ProcExpr::Literal {
                        aval: 1,
                        bval: 0,
                        width: 64,
                        is_unsized_fill: false,
                        is_signed: false,
                    }),
                })
                .aval,
            1
        );
        assert_eq!(
            engine
                .eval_expr("tb_corners", &HashMap::new(), &ProcExpr::Binary {
                    op: BinaryOp::Lt,
                    lhs: Box::new(ProcExpr::Ident("s_neg".into())),
                    rhs: Box::new(ProcExpr::Literal {
                        aval: 0,
                        bval: 0,
                        width: 32,
                        is_unsized_fill: false,
                        is_signed: true,
                    }),
                })
                .aval,
            1
        );
    }

    #[test]
    fn test_fatal_sets_tb_failed_flag() {
        let fatal_sv = r#"
module tb_fail;
    initial begin
        #5;
        $fatal(1, "intentional failure %d", 42);
    end
endmodule
"#;
        let mut engine = UltraSimEngine::from_sources(&[("tb_fail.sv", fatal_sv)], &[], None)
            .expect("compile fatal tb");
        let summary = engine.run_until(100_000).expect("run fatal tb");
        assert!(summary.finished_by_stmt);
        assert!(summary.tb_failed);
        assert!(engine.display_logs.iter().any(|l| l.contains("42")));
    }

    #[test]
    fn test_pass3_array_oob_2d_spaced_literal_and_sens_parens() {
        let sv = r#"
module tb_arr_p3;
    reg arr1 [2:1];
    reg [7:0] arr2 [0:3][0:3];
    reg [7:0] vec1 [0:1];
    reg [7:0] out_a2, sp_val;
    reg oob_is_x, kept_1, clk, d, q;
    integer idx;

    always #(1:2:4) clk = ~clk;
    always @(posedge (clk)) q <= d;
    always @((d)) sp_val = 8 'D 55;

    initial begin
        clk = 0;
        d = 1;
        arr1[1] = 1'b0;
        arr1[2] = 1'b1;
        idx = 0;
        arr1[idx] = 1'b1; // OOB write must NOT overwrite arr1[1]
        kept_1 = (arr1[1] === 1'b0) && (arr1[2] === 1'b1);
        oob_is_x = (arr1[0] === 1'bx) && (arr1[3] === 1'bx);

        arr2[2][3] = 8'hA7;
        out_a2 = arr2[2][3];
        arr2[4][0] = 8'hFF; // OOB 2D write must not clobber

        vec1[1] = 8'h00;
        vec1[1][5] = 1'b1;

        #6;
        if (!kept_1 || !oob_is_x || out_a2 !== 8'hA7 || arr2[0][0] !== 8'h00 || vec1[1] !== 8'h20 || q !== 1'b1 || sp_val !== 8'd55) begin
            $fatal(1, "pass3 check failed");
        end
        $finish;
    end
endmodule
"#;
        let mut engine =
            UltraSimEngine::from_sources(&[("tb_arr_p3.sv", sv)], &[], None).expect("compile p3");
        let summary = engine.run_until(100_000).expect("run p3");
        assert!(summary.finished_by_stmt);
        assert!(!summary.tb_failed);
    }

    #[test]
    fn test_m1_param_override_multi_root_final_and_always_delay() {
        let param_sv = r#"
module test #(parameter int foo = 8, parameter int bar = 2, parameter int math = bar * foo);
    initial begin
        $display("foo=%0d bar=%0d math=%0d", foo, bar, math);
    end
endmodule
"#;
        let mut p_eng = UltraSimEngine::from_sources_with_options(
            &[("br_gh451.sv", param_sv)],
            &[],
            &[],
            &["test.foo=4"],
            None,
        )
        .expect("compile param override");
        let _ = p_eng.run_until(10_000).expect("run param override");
        assert_eq!(p_eng.display_logs, vec!["foo=4 bar=2 math=8"]);

        let multi_sv = r#"
module t;
    final $display("Final in %m");
endmodule
module t2;
    final $display("Final in %m");
endmodule
"#;
        let mut m_eng =
            UltraSimEngine::from_sources(&[("final2.sv", multi_sv)], &[], None).expect("compile multi");
        let _ = m_eng.run_until(10_000).expect("run multi");
        assert_eq!(m_eng.display_logs, vec!["Final in t", "Final in t2"]);

        let final_sv = r#"
module t;
    reg [7:0] x = 1;
    initial #5 x = 2;
    always @(x) #5 x = 3;
    final begin
        if (x == 3) $display("x =%d, PASSED", x);
        $finish(0);
        $display("FAILED! Executed past $finish in final block!");
    end
endmodule
module t2;
    final $display("t2 final");
endmodule
"#;
        let mut f_eng =
            UltraSimEngine::from_sources(&[("final.sv", final_sv)], &[], None).expect("compile final");
        let f_sum = f_eng.run_until(5_000_000).expect("run final");
        assert!(
            f_sum.sim_time_ps >= 10_000 && f_sum.sim_time_ps <= 15_000,
            "expected finite termination well below 5_000_000 ps, got {}",
            f_sum.sim_time_ps
        );
        assert_eq!(f_eng.display_logs, vec!["x =  3, PASSED"]);

        let init_fin_sv = r#"
module init_fin;
    initial $finish;
    final $display("RAN_FINAL");
endmodule
"#;
        let mut if_eng = UltraSimEngine::from_sources(&[("if.sv", init_fin_sv)], &[], None)
            .expect("compile init finish");
        let _ = if_eng.run_until(10_000).expect("run init finish");
        assert_eq!(if_eng.display_logs, vec!["RAN_FINAL"]);

        let untyped_task_sv = r#"
module untyped_t;
    task t(a, b);
        $display(a,,b);
    endtask
    initial t(0, 1);
endmodule
"#;
        let mut ut_eng = UltraSimEngine::from_sources(&[("ut.sv", untyped_task_sv)], &[], None)
            .expect("compile untyped task");
        let _ = ut_eng.run_until(10_000).expect("run untyped task");
        assert_eq!(ut_eng.display_logs, vec!["0 1"]);

        let real_arr_sv = r#"
module real_arr;
    real x[];
    initial begin
        x = new[2];
        x[0] = 1.0;
        x[1] = 2.5;
        $display(x[0],,x[1]);
    end
endmodule
"#;
        let mut ra_eng = UltraSimEngine::from_sources(&[("ra.sv", real_arr_sv)], &[], None)
            .expect("compile real array");
        let _ = ra_eng.run_until(10_000).expect("run real array");
        assert_eq!(ra_eng.display_logs, vec!["1 2.5"]);

        let real_oob_sv = r#"
module real_oob;
    wire real arr[1:0];
    real v;
    initial begin
        v = arr[3];
        $display(v);
    end
endmodule
"#;
        let mut ro_eng = UltraSimEngine::from_sources(&[("ro.sv", real_oob_sv)], &[], None)
            .expect("compile real oob");
        let _ = ro_eng.run_until(10_000).expect("run real oob");
        assert_eq!(ro_eng.display_logs, vec!["0"]);
    }

    #[test]
    fn test_fn_string_args_cleanup_and_m1_edge_fixes() {
        let rec_sv = r#"
module rec_str;
    function automatic int rec_fn(input int n, input string s);
        if (n <= 0) return 0;
        return 1 + rec_fn(n - 1, s);
    endfunction
    int res;
    initial begin
        res = rec_fn(40, "hello");
        $display("res=%0d", res);
    end
endmodule
"#;
        let mut r_eng =
            UltraSimEngine::from_sources(&[("rec.sv", rec_sv)], &[], None).expect("compile rec");
        let _ = r_eng.run_until(10_000).expect("run rec");
        assert_eq!(r_eng.fn_string_args_active.load(Ordering::Relaxed), 0);
        assert!(r_eng.fn_string_args.lock().unwrap().is_empty());

        let nested_real_sv = r#"
module leaf #(parameter real R = 1.5);
    initial $display("%m R=%g", R);
endmodule
module mid;
    leaf l1();
    leaf l2();
endmodule
module top;
    mid m1();
    mid m2();
endmodule
"#;
        let mut nr_eng = UltraSimEngine::from_sources_with_options(
            &[("nr.sv", nested_real_sv)],
            &[],
            &[],
            &["top.m1.l1.R=9.25"],
            None,
        )
        .expect("compile nested real");
        let _ = nr_eng.run_until(10_000).expect("run nested real");
        assert_eq!(
            nr_eng.display_logs,
            vec![
                "top.m1.l1 R=9.25",
                "top.m1.l2 R=1.5",
                "top.m2.l1 R=1.5",
                "top.m2.l2 R=1.5",
            ]
        );

        let pos_delay_sv = r#"
module pos_delay;
    reg clk = 0;
    always #10 clk = ~clk;
    always @(posedge clk) #3 $display("t=%0t", $time);
    initial #35 $finish;
endmodule
"#;
        let mut pd_eng = UltraSimEngine::from_sources(&[("pd.sv", pos_delay_sv)], &[], None)
            .expect("compile posedge delay");
        let _ = pd_eng.run_until(100_000).expect("run posedge delay");
        assert_eq!(pd_eng.display_logs, vec!["t=13", "t=33"]);
    }
}

/// Fast zero-allocation check for `x++`/`--x` inside an assignment target.
fn target_has_incdec(target: &AssignTarget) -> bool {
    match target {
        AssignTarget::BitSelect { index, .. } => expr_has_incdec(index),
        AssignTarget::IndexedPartSelect { base, width, .. } => {
            expr_has_incdec(base) || expr_has_incdec(width)
        }
        AssignTarget::ArrayIndex { index, index2, .. } => {
            expr_has_incdec(index) || index2.as_deref().map(expr_has_incdec).unwrap_or(false)
        }
        AssignTarget::Concat(parts) => parts.iter().any(target_has_incdec),
        AssignTarget::Signal(_) | AssignTarget::PartSelect { .. } => false,
    }
}

/// Fast zero-allocation check for `x++`/`--x` inside an expression tree.
fn expr_has_incdec(expr: &ProcExpr) -> bool {
    match expr {
        ProcExpr::IncDec { .. } => true,
        ProcExpr::BitSelect { index, .. } => expr_has_incdec(index),
        ProcExpr::IndexedPartSelect { base, width, .. } => {
            expr_has_incdec(base) || expr_has_incdec(width)
        }
        ProcExpr::ArrayIndex { index, index2, .. } => {
            expr_has_incdec(index) || index2.as_deref().map(expr_has_incdec).unwrap_or(false)
        }
        ProcExpr::Concat(parts) => parts.iter().any(expr_has_incdec),
        ProcExpr::RepeatConcat { count, parts } => {
            expr_has_incdec(count) || parts.iter().any(expr_has_incdec)
        }
        ProcExpr::Clog2(e) | ProcExpr::BitsFn(e) | ProcExpr::RealCast(e) => expr_has_incdec(e),
        ProcExpr::CastSigned { expr, .. } | ProcExpr::WidthCast { expr, .. } => {
            expr_has_incdec(expr)
        }
        ProcExpr::ExprBitSelect { base, index } => expr_has_incdec(base) || expr_has_incdec(index),
        ProcExpr::ExprPartSelect { base, .. } => expr_has_incdec(base),
        ProcExpr::Call { args, .. } => args.iter().any(expr_has_incdec),
        ProcExpr::StrMethod { recv, args, .. } => {
            expr_has_incdec(recv) || args.iter().any(expr_has_incdec)
        }
        ProcExpr::Unary { expr, .. } => expr_has_incdec(expr),
        ProcExpr::Binary { lhs, rhs, .. } => expr_has_incdec(lhs) || expr_has_incdec(rhs),
        ProcExpr::Ternary {
            cond,
            then_expr,
            else_expr,
        } => expr_has_incdec(cond) || expr_has_incdec(then_expr) || expr_has_incdec(else_expr),
        ProcExpr::NewObj { args, copy_of, .. } => {
            args.iter().any(expr_has_incdec)
                || copy_of.as_deref().map(expr_has_incdec).unwrap_or(false)
        }
        ProcExpr::Literal { .. }
        | ProcExpr::WideLiteral { .. }
        | ProcExpr::StrLiteral(_)
        | ProcExpr::RealLiteral(_)
        | ProcExpr::TimeFn { .. }
        | ProcExpr::EnumMethod { .. }
        | ProcExpr::Ident(_)
        | ProcExpr::PartSelect { .. }
        | ProcExpr::Random { .. } => false,
    }
}

/// Collect `x++`/`--x` nodes from an assignment target index.
fn collect_target_incdecs(target: &AssignTarget, out: &mut Vec<(String, i64)>) {
    match target {
        AssignTarget::BitSelect { index, .. } => collect_expr_incdecs(index, out),
        AssignTarget::IndexedPartSelect { base, width, .. } => {
            collect_expr_incdecs(base, out);
            collect_expr_incdecs(width, out);
        }
        AssignTarget::ArrayIndex { index, index2, .. } => {
            collect_expr_incdecs(index, out);
            if let Some(i2) = index2 {
                collect_expr_incdecs(i2, out);
            }
        }
        AssignTarget::Concat(parts) => {
            for p in parts {
                collect_target_incdecs(p, out);
            }
        }
        AssignTarget::Signal(_) | AssignTarget::PartSelect { .. } => {}
    }
}

/// Collect `x++`/`--x` nodes from an expression tree.
fn collect_expr_incdecs(expr: &ProcExpr, out: &mut Vec<(String, i64)>) {
    match expr {
        ProcExpr::IncDec { name, delta, .. } => out.push((name.clone(), *delta)),
        ProcExpr::BitSelect { index, .. } => collect_expr_incdecs(index, out),
        ProcExpr::IndexedPartSelect { base, width, .. } => {
            collect_expr_incdecs(base, out);
            collect_expr_incdecs(width, out);
        }
        ProcExpr::ArrayIndex { index, index2, .. } => {
            collect_expr_incdecs(index, out);
            if let Some(i2) = index2 {
                collect_expr_incdecs(i2, out);
            }
        }
        ProcExpr::Concat(parts) => {
            for p in parts {
                collect_expr_incdecs(p, out);
            }
        }
        ProcExpr::RepeatConcat { count, parts } => {
            collect_expr_incdecs(count, out);
            for p in parts {
                collect_expr_incdecs(p, out);
            }
        }
        ProcExpr::Clog2(e) | ProcExpr::BitsFn(e) | ProcExpr::RealCast(e) => {
            collect_expr_incdecs(e, out)
        }
        ProcExpr::CastSigned { expr, .. } | ProcExpr::WidthCast { expr, .. } => {
            collect_expr_incdecs(expr, out)
        }
        ProcExpr::ExprBitSelect { base, index } => {
            collect_expr_incdecs(base, out);
            collect_expr_incdecs(index, out);
        }
        ProcExpr::ExprPartSelect { base, .. } => collect_expr_incdecs(base, out),
        ProcExpr::Call { args, .. } => {
            for a in args {
                collect_expr_incdecs(a, out);
            }
        }
        ProcExpr::StrMethod { recv, args, .. } => {
            collect_expr_incdecs(recv, out);
            for a in args {
                collect_expr_incdecs(a, out);
            }
        }
        ProcExpr::Unary { expr, .. } => collect_expr_incdecs(expr, out),
        ProcExpr::Binary { lhs, rhs, .. } => {
            collect_expr_incdecs(lhs, out);
            collect_expr_incdecs(rhs, out);
        }
        ProcExpr::Ternary {
            cond,
            then_expr,
            else_expr,
        } => {
            collect_expr_incdecs(cond, out);
            collect_expr_incdecs(then_expr, out);
            collect_expr_incdecs(else_expr, out);
        }
        ProcExpr::NewObj { args, copy_of, .. } => {
            for a in args {
                collect_expr_incdecs(a, out);
            }
            if let Some(c) = copy_of {
                collect_expr_incdecs(c, out);
            }
        }
        ProcExpr::Literal { .. }
        | ProcExpr::WideLiteral { .. }
        | ProcExpr::StrLiteral(_)
        | ProcExpr::RealLiteral(_)
        | ProcExpr::TimeFn { .. }
        | ProcExpr::EnumMethod { .. }
        | ProcExpr::Ident(_)
        | ProcExpr::PartSelect { .. }
        | ProcExpr::Random { .. } => {}
    }
}

impl UltraSimEngine {
    fn expr_raw_bit_width(
        &self,
        inst_path: &str,
        locals: &HashMap<String, i64>,
        expr: &ProcExpr,
    ) -> u32 {
        match expr {
            ProcExpr::WideLiteral { width, .. } => *width,
            ProcExpr::PartSelect { msb, lsb, .. } => ((*msb).abs_diff(*lsb) + 1) as u32,
            ProcExpr::IndexedPartSelect { width, .. } => {
                self.eval_expr(inst_path, locals, width).aval.max(1) as u32
            }
            ProcExpr::Concat(parts) => parts
                .iter()
                .map(|p| self.expr_raw_bit_width(inst_path, locals, p))
                .sum::<u32>()
                .max(1),
            ProcExpr::Ident(n) => {
                if !locals.is_empty() && locals.contains_key(n) {
                    return 32;
                }
                self.resolve_net_width(inst_path, n)
            }
            _ => self.expr_bit_width(inst_path, locals, expr),
        }
    }

    fn eval_wide_expr(
        &self,
        inst_path: &str,
        locals: &HashMap<String, i64>,
        expr: &ProcExpr,
    ) -> WideLogic4Val {
        match expr {
            ProcExpr::WideLiteral { words, width, .. } => {
                let wv: Vec<Logic4Val> = words
                    .iter()
                    .map(|&(a, b)| Logic4Val::new(a, b))
                    .collect();
                WideLogic4Val::from_words(wv, *width)
            }
            ProcExpr::Ident(n) => {
                if let Some(id) = self.resolve_net_id_scoped(inst_path, n) {
                    let nw = self.net_widths[id.0 as usize];
                    if nw > 64 {
                        return self.netlist.read_wide_net(id, nw);
                    }
                }
                let w = self.expr_raw_bit_width(inst_path, locals, expr);
                WideLogic4Val::from_logic4(self.eval_expr(inst_path, locals, expr), w)
            }
            ProcExpr::PartSelect { name, msb, lsb } => {
                let lo = (*lsb).min(*msb);
                let w = (*msb).abs_diff(*lsb) + 1;
                if let Some(id) = self.resolve_net_id_scoped(inst_path, name) {
                    let nw = self.net_widths[id.0 as usize];
                    if nw > 64 {
                        return self.netlist.read_wide_net(id, nw).slice(lo, w);
                    }
                }
                WideLogic4Val::from_logic4(self.eval_expr(inst_path, locals, expr), w as u32)
            }
            ProcExpr::IndexedPartSelect {
                name,
                base,
                width,
                ascending,
            } => {
                let b = self.eval_expr(inst_path, locals, base).aval as i64;
                let w = self.eval_expr(inst_path, locals, width).aval.max(1) as usize;
                let lo_i = if *ascending { b } else { b - (w as i64) + 1 };
                if lo_i >= 0 {
                    if let Some(id) = self.resolve_net_id_scoped(inst_path, name) {
                        let nw = self.net_widths[id.0 as usize];
                        if nw > 64 {
                            return self.netlist.read_wide_net(id, nw).slice(lo_i as usize, w);
                        }
                    }
                }
                WideLogic4Val::from_logic4(self.eval_expr(inst_path, locals, expr), w as u32)
            }
            ProcExpr::Concat(parts) => {
                let total_w: u32 = parts
                    .iter()
                    .map(|p| self.expr_raw_bit_width(inst_path, locals, p))
                    .sum();
                let mut out = WideLogic4Val::zero(total_w.max(1));
                let mut bit_off = 0usize;
                for p in parts.iter().rev() {
                    let pw = self.expr_raw_bit_width(inst_path, locals, p) as usize;
                    let pv = self.eval_wide_expr(inst_path, locals, p);
                    out.write_slice(bit_off, pw, &pv);
                    bit_off += pw;
                }
                out
            }
            _ => {
                let w = self.expr_raw_bit_width(inst_path, locals, expr);
                WideLogic4Val::from_logic4(self.eval_expr(inst_path, locals, expr), w)
            }
        }
    }

    fn try_write_wide_target(
        &mut self,
        inst_path: &str,
        locals: &HashMap<String, i64>,
        target: &AssignTarget,
        expr: &ProcExpr,
        is_nba: bool,
    ) -> Option<bool> {
        match target {
            AssignTarget::Signal(name) => {
                let id = self.resolve_net_id_scoped(inst_path, name)?;
                let nw = self.net_widths[id.0 as usize];
                if nw <= 64 {
                    return None;
                }
                let mut wv = self.eval_wide_expr(inst_path, locals, expr);
                wv.width = nw;
                wv.truncate();
                if is_nba {
                    self.netlist.stage_wide_nba(id, wv);
                    Some(false)
                } else {
                    Some(self.netlist.set_wide_direct(id, wv))
                }
            }
            AssignTarget::PartSelect { name, msb, lsb } => {
                let id = self.resolve_net_id_scoped(inst_path, name)?;
                let nw = self.net_widths[id.0 as usize];
                if nw <= 64 {
                    return None;
                }
                let lo = (*lsb).min(*msb);
                let w = (*msb).abs_diff(*lsb) + 1;
                let rhs_w = self.eval_wide_expr(inst_path, locals, expr);
                let mut cur = self.netlist.read_wide_net(id, nw);
                cur.write_slice(lo, w, &rhs_w);
                if is_nba {
                    self.netlist.stage_wide_nba(id, cur);
                    Some(false)
                } else {
                    Some(self.netlist.set_wide_direct(id, cur))
                }
            }
            AssignTarget::IndexedPartSelect {
                name,
                base,
                width,
                ascending,
            } => {
                let id = self.resolve_net_id_scoped(inst_path, name)?;
                let nw = self.net_widths[id.0 as usize];
                if nw <= 64 {
                    return None;
                }
                let b = self.eval_expr(inst_path, locals, base).aval as i64;
                let w = self.eval_expr(inst_path, locals, width).aval.max(1) as usize;
                let lo_i = if *ascending { b } else { b - (w as i64) + 1 };
                if lo_i < 0 {
                    return Some(false);
                }
                let rhs_w = self.eval_wide_expr(inst_path, locals, expr);
                let mut cur = self.netlist.read_wide_net(id, nw);
                cur.write_slice(lo_i as usize, w, &rhs_w);
                if is_nba {
                    self.netlist.stage_wide_nba(id, cur);
                    Some(false)
                } else {
                    Some(self.netlist.set_wide_direct(id, cur))
                }
            }
            _ => None,
        }
    }
}
