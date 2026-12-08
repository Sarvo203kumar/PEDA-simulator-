//! Pure-Rust IEEE 1800-2023 Procedural AST Compiler
//!
//! Compiles SystemVerilog behavioral/procedural modules (`initial`, `always #N`,
//! `always_comb`, `always_ff`, `assign`), expressions (4-state literals, slices,
//! indexed unpacked arrays, arithmetic/bitwise/relational/ternary ops), enum FSMs,
//! module instantiations, system tasks (`$display`, `$finish`, `$dumpfile`, `$dumpvars`,
//! `$sdf_annotate`, `$time`), and source line/branch/FSM coverage descriptors.

use serde::{Deserialize, Serialize};
use sim_core::logic4::Logic4Val;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum EdgeKind {
    Posedge,
    Negedge,
    Edge,
    Any,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum UnaryOp {
    Not,
    Plus,
    BitNot,
    RedAnd,
    RedNand,
    RedOr,
    RedNor,
    RedXor,
    RedXnor,
    Neg,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum BinaryOp {
    Add,
    Sub,
    Mul,
    Div,
    Mod,
    Pow,
    BitAnd,
    BitNand,
    BitOr,
    BitNor,
    BitXor,
    BitXnor,
    LogAnd,
    LogOr,
    Eq,
    Neq,
    CaseEq,
    CaseNeq,
    WildEq,
    WildNeq,
    Lt,
    Le,
    Gt,
    Ge,
    Shl,
    Shr,
    AShr,
    /// Logical equivalence (`<->`): 1 when both operands are logically equal,
    /// 0 when they differ, and x when either operand is x/z.
    Equiv,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum ProcExpr {
    Literal {
        aval: u64,
        bval: u64,
        width: u32,
        is_unsized_fill: bool,
        #[serde(default)]
        is_signed: bool,
    },
    WideLiteral {
        words: Vec<(u64, u64)>,
        width: u32,
        #[serde(default)]
        is_signed: bool,
    },
    StrLiteral(String),
    RealLiteral(f64),
    TimeFn {
        is_realtime: bool,
    },
    Ident(String),
    BitSelect {
        name: String,
        index: Box<ProcExpr>,
    },
    PartSelect {
        name: String,
        msb: usize,
        lsb: usize,
    },
    IndexedPartSelect {
        name: String,
        base: Box<ProcExpr>,
        width: Box<ProcExpr>,
        ascending: bool,
    },
    ArrayIndex {
        name: String,
        index: Box<ProcExpr>,
        #[serde(default)]
        index2: Option<Box<ProcExpr>>,
    },
    Concat(Vec<ProcExpr>),
    RepeatConcat {
        count: Box<ProcExpr>,
        parts: Vec<ProcExpr>,
    },
    Clog2(Box<ProcExpr>),
    BitsFn(Box<ProcExpr>),
    CastSigned {
        is_signed: bool,
        expr: Box<ProcExpr>,
    },
    WidthCast {
        width: u32,
        is_signed: Option<bool>,
        expr: Box<ProcExpr>,
    },
    RealCast(Box<ProcExpr>),
    ExprBitSelect {
        base: Box<ProcExpr>,
        index: Box<ProcExpr>,
    },
    ExprPartSelect {
        base: Box<ProcExpr>,
        msb: usize,
        lsb: usize,
    },
    /// Increment/decrement used as an expression (`++x`, `x++`, `--x`, `x--`).
    /// `prefix` selects whether the updated (`true`) or original (`false`)
    /// value is yielded.
    IncDec {
        name: String,
        delta: i64,
        prefix: bool,
    },
    Call {
        name: String,
        args: Vec<ProcExpr>,
    },
    NewObj {
        class_type: Option<String>,
        args: Vec<ProcExpr>,
        copy_of: Option<Box<ProcExpr>>,
    },
    /// Enumeration query (`color.first`, `color.next`, ...).
    EnumMethod {
        name: String,
        method: String,
        args: Vec<ProcExpr>,
    },
    /// String method on an arbitrary receiver (`s.substr(a, b)`,
    /// `arr[i].len()`), plus the common `len`/`atoi` numeric methods.
    StrMethod {
        recv: Box<ProcExpr>,
        method: String,
        args: Vec<ProcExpr>,
    },
    Random {
        unsigned: bool,
    },
    Unary {
        op: UnaryOp,
        expr: Box<ProcExpr>,
    },
    Binary {
        op: BinaryOp,
        lhs: Box<ProcExpr>,
        rhs: Box<ProcExpr>,
    },
    Ternary {
        cond: Box<ProcExpr>,
        then_expr: Box<ProcExpr>,
        else_expr: Box<ProcExpr>,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum AssignTarget {
    Signal(String),
    BitSelect { name: String, index: Box<ProcExpr> },
    PartSelect { name: String, msb: usize, lsb: usize },
    IndexedPartSelect {
        name: String,
        base: Box<ProcExpr>,
        width: Box<ProcExpr>,
        ascending: bool,
    },
    ArrayIndex {
        name: String,
        index: Box<ProcExpr>,
        #[serde(default)]
        index2: Option<Box<ProcExpr>>,
    },
    Concat(Vec<AssignTarget>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ForkJoinKind {
    Join,
    JoinAny,
    JoinNone,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum ProcStmt {
    BlockingAssign {
        target: AssignTarget,
        expr: ProcExpr,
        line: usize,
    },
    NonBlockingAssign {
        target: AssignTarget,
        expr: ProcExpr,
        line: usize,
    },
    IfElse {
        branch_id: u32,
        cond: ProcExpr,
        then_body: Vec<ProcStmt>,
        else_body: Vec<ProcStmt>,
        line: usize,
    },
    Case {
        branch_id: u32,
        #[serde(default)]
        kind: CaseKind,
        expr: ProcExpr,
        arms: Vec<(Option<ProcExpr>, Vec<ProcStmt>)>,
        line: usize,
    },
    ForLoop {
        init_var: String,
        start_expr: ProcExpr,
        cond_expr: ProcExpr,
        step_delta: i64,
        #[serde(default)]
        step_expr: Option<ProcExpr>,
        body: Vec<ProcStmt>,
        line: usize,
    },
    Repeat {
        count_expr: ProcExpr,
        body: Vec<ProcStmt>,
        line: usize,
    },
    WhileWait {
        cond: ProcExpr,
        body: Vec<ProcStmt>,
        line: usize,
    },
    Delay {
        ticks: u64,
        line: usize,
    },
    DelayPs {
        delay_ps: u64,
        line: usize,
    },
    WaitEvent {
        sens: Vec<(String, EdgeKind)>,
        line: usize,
    },
    Display {
        fmt: String,
        args: Vec<ProcExpr>,
        line: usize,
    },
    Fatal {
        stop_sim: bool,
        fail_sim: bool,
        fmt: String,
        args: Vec<ProcExpr>,
        line: usize,
    },
    Return(Option<ProcExpr>),
    CallTask {
        name: String,
        args: Vec<ProcExpr>,
        line: usize,
    },
    ArrayDelete {
        name: String,
        line: usize,
    },
    TriggerEvent {
        name: String,
        line: usize,
    },
    Finish {
        line: usize,
    },
    DumpFile {
        path: String,
        line: usize,
    },
    DumpVars {
        level: usize,
        scope: String,
        line: usize,
    },
    SdfAnnotate {
        sdf_path: String,
        instance: String,
        line: usize,
    },
    /// `force lhs = rhs;` — drives a net regardless of its other drivers.
    ForceAssign {
        target: AssignTarget,
        expr: ProcExpr,
        line: usize,
    },
    /// `release name;` — removes a previous `force`.
    Release {
        name: String,
        line: usize,
    },
    Fork {
        branches: Vec<Vec<ProcStmt>>,
        kind: ForkJoinKind,
        line: usize,
    },
    WaitFork {
        line: usize,
    },
    DisableFork {
        line: usize,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum ProcProcess {
    ContinuousAssign {
        target: AssignTarget,
        expr: ProcExpr,
        line: usize,
    },
    AlwaysComb {
        body: Vec<ProcStmt>,
        line: usize,
        /// True for `always_comb`/`always_latch`/`always` (no sensitivity
        /// list), which must execute once at time zero. Plain
        /// `always @(...)` blocks only run when their inputs change.
        #[serde(default)]
        run_at_t0: bool,
    },
    AlwaysFf {
        sensitivity: Vec<(String, EdgeKind)>,
        body: Vec<ProcStmt>,
        line: usize,
    },
    AlwaysPeriodic {
        delay_ticks: u64,
        body: Vec<ProcStmt>,
        line: usize,
    },
    Initial {
        body: Vec<ProcStmt>,
        line: usize,
    },
    VarInit {
        body: Vec<ProcStmt>,
        line: usize,
    },
    Final {
        body: Vec<ProcStmt>,
        line: usize,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EnumTypeDef {
    pub type_name: String,
    pub width: u32,
    pub variants: BTreeMap<String, i64>,
    #[serde(default)]
    pub ordered_values: Vec<i64>,
    #[serde(default)]
    pub is_two_state: bool,
    #[serde(default)]
    pub is_signed: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SignalDecl {
    pub name: String,
    pub width: u32,
    pub is_input: bool,
    pub is_output: bool,
    pub type_name: String,
    #[serde(default)]
    pub is_signed: bool,
    #[serde(default)]
    pub is_two_state: bool,
    #[serde(default)]
    pub default_expr: Option<ProcExpr>,
}

/// One member of a packed `struct`/`union`.
#[derive(Debug, Clone)]
pub struct StructMemberInfo {
    /// Bit offset of the member's LSB inside the enclosing type.
    pub lsb: u32,
    pub width: u32,
    /// When the member is itself a struct/union, the name of that type.
    pub ty: Option<String>,
    /// When the member is a packed array of a struct type: element type name,
    /// element width, and the array's left-hand (lowest) index.
    pub arr: Option<(String, u32, i64)>,
    /// When the member is a multi-dimensional packed vector
    /// (`logic [1:0][7:0] p`): the width of one element and the left-most
    /// dimension's lower index.
    pub packed_elem: Option<(u32, i64)>,
}

/// A packed `struct`/`union` type definition.
#[derive(Debug, Clone)]
pub struct StructTypeDef {
    pub width: u32,
    pub members: BTreeMap<String, StructMemberInfo>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct ArrayDecl {
    pub name: String,
    pub elem_width: u32,
    pub depth: usize,
    #[serde(default)]
    pub is_dynamic: bool,
    #[serde(default)]
    pub lo_idx: i64,
    #[serde(default)]
    pub dim2_lo: i64,
    #[serde(default)]
    pub dim2_depth: usize,
    /// True when the element type is signed (`byte`, `int`, `shortint`,
    /// `longint`, or an explicit `signed` keyword).
    #[serde(default)]
    pub is_signed: bool,
    /// True when the element type is `real`, `realtime`, or `shortreal`.
    #[serde(default)]
    pub is_real: bool,
    #[serde(default)]
    pub is_queue: bool,
    #[serde(default)]
    pub max_len: Option<usize>,
    #[serde(default)]
    pub is_string: bool,
    #[serde(default)]
    pub left_idx: i64,
    #[serde(default)]
    pub right_idx: i64,
    #[serde(default)]
    pub is_two_state: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum CaseKind {
    #[default]
    Normal,
    Casez,
    Casex,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CallableArg {
    pub name: String,
    pub width: u32,
    pub is_output: bool,
    #[serde(default)]
    pub default_expr: Option<ProcExpr>,
    #[serde(default)]
    pub is_string: bool,
    #[serde(default)]
    pub is_real: bool,
    #[serde(default)]
    pub is_signed: bool,
    #[serde(default)]
    pub is_two_state: bool,
    #[serde(default)]
    pub class_type: Option<String>,
    #[serde(default)]
    pub is_array: bool,
    #[serde(default)]
    pub is_darray: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ClassFieldDecl {
    pub name: String,
    pub width: u32,
    #[serde(default)]
    pub is_signed: bool,
    #[serde(default)]
    pub is_two_state: bool,
    #[serde(default)]
    pub is_string: bool,
    #[serde(default)]
    pub is_real: bool,
    #[serde(default)]
    pub is_static: bool,
    #[serde(default)]
    pub class_type: Option<String>,
    #[serde(default)]
    pub init_expr: Option<ProcExpr>,
    #[serde(default)]
    pub array_dims: Option<(i64, usize, i64, usize)>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ClassDef {
    pub name: String,
    #[serde(default)]
    pub base_class: Option<String>,
    #[serde(default)]
    pub base_new_args: Vec<ProcExpr>,
    #[serde(default)]
    pub fields: Vec<ClassFieldDecl>,
    #[serde(default)]
    pub methods: BTreeMap<String, CallableDecl>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CallableDecl {
    pub name: String,
    pub is_function: bool,
    pub return_width: u32,
    #[serde(default)]
    pub return_is_real: bool,
    #[serde(default)]
    pub return_is_signed: bool,
    #[serde(default)]
    pub return_is_two_state: bool,
    #[serde(default)]
    pub return_is_darray: bool,
    pub args: Vec<CallableArg>,
    pub local_vars: Vec<(String, u32)>,
    #[serde(default)]
    pub local_class_vars: BTreeMap<String, String>,
    #[serde(default)]
    pub local_real_vars: HashSet<String>,
    #[serde(default)]
    pub local_signed_vars: HashSet<String>,
    #[serde(default)]
    pub local_darrays: Vec<ArrayDecl>,
    pub body: Vec<ProcStmt>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ModuleInstantiation {
    pub module_type: String,
    pub instance_name: String,
    pub param_overrides: BTreeMap<String, i64>,
    #[serde(default)]
    pub real_param_overrides: BTreeMap<String, f64>,
    #[serde(default)]
    pub positional_param_overrides: Vec<i64>,
    pub port_connections: BTreeMap<String, String>,
    #[serde(default)]
    pub expr_port_connections: BTreeMap<String, ProcExpr>,
    #[serde(default)]
    pub positional_ports: Vec<Option<ProcExpr>>,
    #[serde(default)]
    pub wildcard_ports: bool,
    #[serde(default)]
    pub unconnected_ports: Vec<String>,
    #[serde(default)]
    pub array_slice: Option<(usize, usize)>,
    pub line: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CoverageBranchDecl {
    pub id: u32,
    pub line: usize,
    pub expression: String,
    pub arm_names: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SvaDirectiveInfo {
    pub label: String,
    pub expression: String,
    pub line: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CompiledModule {
    pub name: String,
    pub file_name: String,
    pub timescale_unit_ps: u64,
    pub timescale_prec_ps: u64,
    pub parameters: BTreeMap<String, i64>,
    #[serde(default)]
    pub parameters_4state: BTreeMap<String, (u64, u64, u32, bool)>,
    #[serde(default)]
    pub real_parameters: BTreeMap<String, f64>,
    #[serde(default)]
    pub signal_ranges: BTreeMap<String, (i64, i64)>,
    #[serde(default)]
    pub param_order: Vec<String>,
    #[serde(default)]
    pub port_count: usize,
    pub enums: BTreeMap<String, EnumTypeDef>,
    pub enum_constants: BTreeMap<String, i64>,
    pub signals: Vec<SignalDecl>,
    #[serde(default)]
    pub wire_signals: HashSet<String>,
    pub arrays: Vec<ArrayDecl>,
    #[serde(default)]
    pub callables: BTreeMap<String, CallableDecl>,
    #[serde(default)]
    pub classes: BTreeMap<String, ClassDef>,
    #[serde(default)]
    pub class_vars: BTreeMap<String, String>,
    pub instances: Vec<ModuleInstantiation>,
    pub processes: Vec<ProcProcess>,
    pub sva_assertions: Vec<SvaDirectiveInfo>,
    pub executable_lines: BTreeMap<u32, String>,
    pub branch_decls: Vec<CoverageBranchDecl>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CompiledSystem {
    pub top_module: String,
    #[serde(default)]
    pub root_modules: Vec<String>,
    pub modules: BTreeMap<String, CompiledModule>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum TokKind {
    Ident(String),
    SysIdent(String),
    Number(String),
    Str(String),
    Sym(String),
}

/// Placeholder identifier emitted for an empty positional argument slot
/// (`f(5, , 3)`). The evaluator substitutes the callee's declared default.
const DEFAULT_ARG: &str = "__sv_default_arg__";

#[derive(Debug, Clone)]
struct Tok {
    kind: TokKind,
    line: usize,
}

pub struct ProceduralCompiler;

impl ProceduralCompiler {
    /// Compile one or more SystemVerilog `(filename, source)` units into a full procedural IR.
    pub fn compile_sources(
        sources: &[(&str, &str)],
        defines: &[&str],
        explicit_top: Option<&str>,
    ) -> Result<CompiledSystem, String> {
        Self::compile_sources_with_incdirs(sources, defines, &[], explicit_top)
    }

    /// Compile SystemVerilog sources with optional `` `include `` search directories (`-I` / `+incdir+`).
    pub fn compile_sources_with_incdirs(
        sources: &[(&str, &str)],
        defines: &[&str],
        incdirs: &[&str],
        explicit_top: Option<&str>,
    ) -> Result<CompiledSystem, String> {
        Self::compile_sources_with_options(sources, defines, incdirs, &[], explicit_top)
    }

    /// Compile SystemVerilog sources with explicit include search directories and `-P` parameter overrides.
    pub fn compile_sources_with_options(
        sources: &[(&str, &str)],
        defines: &[&str],
        incdirs: &[&str],
        param_overrides: &[&str],
        explicit_top: Option<&str>,
    ) -> Result<CompiledSystem, String> {
        let mut modules = BTreeMap::new();
        let mut decl_order: Vec<String> = Vec::new();
        let mut raw_specs: BTreeMap<String, (String, String, u64, u64, Vec<Tok>, ModuleUnitContext)> =
            BTreeMap::new();
        let mut macros = init_macro_map(defines);
        let mut shared_packages = BTreeMap::new();
        let source_lookup: BTreeMap<String, String> = sources
            .iter()
            .map(|(k, v)| ((*k).to_string(), (*v).to_string()))
            .collect();

        for (fname, content) in sources {
            let (unit_ps, prec_ps) = parse_timescale_ps(content);
            let preprocessed = preprocess_directives_with_incdirs(
                fname,
                content,
                &mut macros,
                incdirs,
                &source_lookup,
            );
            let parsed_with_slices = parse_file_modules_with_context(
                fname,
                &preprocessed,
                unit_ps,
                prec_ps,
                None,
                &mut shared_packages,
            )?;
            for (m, mod_toks, mod_ups, mod_pps, mod_ctx) in parsed_with_slices {
                if !decl_order.contains(&m.name) {
                    decl_order.push(m.name.clone());
                }
                raw_specs.insert(
                    m.name.clone(),
                    (
                        fname.to_string(),
                        preprocessed.clone(),
                        mod_ups,
                        mod_pps,
                        mod_toks,
                        mod_ctx,
                    ),
                );
                modules.insert(m.name.clone(), m);
            }
        }
        if modules.is_empty() {
            return Err("No SystemVerilog modules found in input sources".to_string());
        }

        // Record original instantiated module names before parameter specialization.
        let mut instantiated = HashSet::new();
        for m in modules.values() {
            for inst in &m.instances {
                instantiated.insert(inst.module_type.clone());
            }
        }

        // Parse and apply CLI `-P<hier.param>=<val>` overrides before child specialization.
        let mut mod_top_ov: BTreeMap<String, (BTreeMap<String, i64>, BTreeMap<String, f64>)> =
            BTreeMap::new();
        let mut direct_inst_ov: Vec<(String, String, String, Option<i64>, Option<f64>)> = Vec::new();
        let mut pending_nested_ov: HashMap<
            String,
            Vec<(Vec<String>, String, Option<i64>, Option<f64>)>,
        > = HashMap::new();

        if !param_overrides.is_empty() {
            let orig_roots: Vec<String> = decl_order
                .iter()
                .filter(|n| !instantiated.contains(*n) && modules.contains_key(*n))
                .cloned()
                .collect();

            for &raw_spec in param_overrides {
                let (path, int_ov, real_ov) = parse_cli_param_override(raw_spec)?;
                let pname = path.last().unwrap().clone();
                if path.len() == 1 {
                    let mut matched_any = false;
                    for rname in &orig_roots {
                        if let Some(rm) = modules.get(rname) {
                            if rm.param_order.contains(&pname)
                                || rm.parameters.contains_key(&pname)
                                || rm.real_parameters.contains_key(&pname)
                            {
                                let entry = mod_top_ov.entry(rname.clone()).or_default();
                                if let Some(iv) = int_ov {
                                    entry.0.insert(pname.clone(), iv);
                                }
                                if let Some(rv) = real_ov {
                                    entry.1.insert(pname.clone(), rv);
                                }
                                matched_any = true;
                            }
                        }
                    }
                    if !matched_any {
                        for (mname, mm) in &modules {
                            if mm.param_order.contains(&pname)
                                || mm.parameters.contains_key(&pname)
                                || mm.real_parameters.contains_key(&pname)
                            {
                                let entry = mod_top_ov.entry(mname.clone()).or_default();
                                if let Some(iv) = int_ov {
                                    entry.0.insert(pname.clone(), iv);
                                }
                                if let Some(rv) = real_ov {
                                    entry.1.insert(pname.clone(), rv);
                                }
                            }
                        }
                    }
                } else if path.len() == 2 {
                    let target = &path[0];
                    if modules.contains_key(target) {
                        let entry = mod_top_ov.entry(target.clone()).or_default();
                        if let Some(iv) = int_ov {
                            entry.0.insert(pname, iv);
                        }
                        if let Some(rv) = real_ov {
                            entry.1.insert(path[1].clone(), rv);
                        }
                    } else {
                        for rname in &orig_roots {
                            if let Some(rm) = modules.get(rname) {
                                if rm.instances.iter().any(|i| i.instance_name == *target) {
                                    direct_inst_ov.push((
                                        rname.clone(),
                                        target.clone(),
                                        pname.clone(),
                                        int_ov,
                                        real_ov,
                                    ));
                                }
                            }
                        }
                    }
                } else {
                    let head = &path[0];
                    if modules.contains_key(head) {
                        if path.len() == 3 {
                            direct_inst_ov.push((
                                head.clone(),
                                path[1].clone(),
                                pname,
                                int_ov,
                                real_ov,
                            ));
                        } else {
                            pending_nested_ov
                                .entry(head.clone())
                                .or_default()
                                .push((path[1..path.len() - 1].to_vec(), pname, int_ov, real_ov));
                        }
                    } else {
                        for rname in &orig_roots {
                            if let Some(rm) = modules.get(rname) {
                                if rm.instances.iter().any(|i| i.instance_name == *head) {
                                    pending_nested_ov
                                        .entry(rname.clone())
                                        .or_default()
                                        .push((
                                            path[..path.len() - 1].to_vec(),
                                            pname.clone(),
                                            int_ov,
                                            real_ov,
                                        ));
                                }
                            }
                        }
                    }
                }
            }

            for (mname, (ov_int, ov_real)) in mod_top_ov {
                if let Some((fname, src, ups, pps, toks, ctx)) = raw_specs.get(&mname).cloned() {
                    let mut reparsed = reparse_module_with_context(
                        &fname,
                        &src,
                        ups,
                        pps,
                        &toks,
                        &ctx,
                        &shared_packages,
                        ov_int,
                        ov_real,
                    )?;
                    reparsed.name = mname.clone();
                    modules.insert(mname, reparsed);
                }
            }

            for (parent_mod, inst_name, pname, int_ov, real_ov) in direct_inst_ov {
                if let Some(pm) = modules.get_mut(&parent_mod) {
                    for inst in &mut pm.instances {
                        if inst.instance_name == inst_name {
                            if let Some(iv) = int_ov {
                                inst.param_overrides.insert(pname.clone(), iv);
                            }
                            if let Some(rv) = real_ov {
                                inst.real_param_overrides.insert(pname.clone(), rv);
                            }
                        }
                    }
                }
            }
        }

        // Specialize parameterized child module instances (#(.W(16)) or #(16)).
        let mut work_queue: Vec<String> = modules.keys().cloned().collect();
        let mut visited_mods = HashSet::new();
        let mut spec_budget = 256usize;
        while let Some(mod_key) = work_queue.pop() {
            if !visited_mods.insert(mod_key.clone()) || spec_budget == 0 {
                continue;
            }
            let Some(cur_mod) = modules.get(&mod_key).cloned() else {
                continue;
            };
            let nested_for_mod = pending_nested_ov.get(&mod_key).cloned().unwrap_or_default();
            let mut updated_instances = cur_mod.instances.clone();
            let mut changed = false;
            for inst in &mut updated_instances {
                let mut child_nested: Vec<(Vec<String>, String, Option<i64>, Option<f64>)> =
                    Vec::new();
                let mut direct_nested_overrides: Vec<(String, Option<i64>, Option<f64>)> =
                    Vec::new();
                for (ipath, pname, int_ov, real_ov) in &nested_for_mod {
                    if ipath.first().map(|s| s == &inst.instance_name).unwrap_or(false) {
                        if ipath.len() == 1 {
                            direct_nested_overrides.push((pname.clone(), *int_ov, *real_ov));
                        } else {
                            child_nested.push((
                                ipath[1..].to_vec(),
                                pname.clone(),
                                *int_ov,
                                *real_ov,
                            ));
                        }
                    }
                }
                for (pname, int_ov, real_ov) in direct_nested_overrides {
                    if let Some(iv) = int_ov {
                        inst.param_overrides.insert(pname.clone(), iv);
                    }
                    if let Some(rv) = real_ov {
                        inst.real_param_overrides.insert(pname, rv);
                    }
                }
                if inst.param_overrides.is_empty()
                    && inst.real_param_overrides.is_empty()
                    && inst.positional_param_overrides.is_empty()
                    && child_nested.is_empty()
                {
                    continue;
                }
                let Some(base_mod) = modules.get(&inst.module_type) else {
                    continue;
                };
                let mut overrides = base_mod.parameters.clone();
                let mut real_overrides = base_mod.real_parameters.clone();
                let mut any_diff = !child_nested.is_empty();
                for (idx, &val) in inst.positional_param_overrides.iter().enumerate() {
                    if let Some(pname) = base_mod.param_order.get(idx) {
                        if overrides.get(pname) != Some(&val) {
                            any_diff = true;
                        }
                        overrides.insert(pname.clone(), val);
                    }
                }
                for (pname, &val) in &inst.param_overrides {
                    if overrides.get(pname) != Some(&val) {
                        any_diff = true;
                    }
                    overrides.insert(pname.clone(), val);
                }
                for (pname, &rval) in &inst.real_param_overrides {
                    if real_overrides
                        .get(pname)
                        .map(|existing| existing.to_bits() != rval.to_bits())
                        .unwrap_or(true)
                    {
                        any_diff = true;
                    }
                    real_overrides.insert(pname.clone(), rval);
                }
                if !any_diff {
                    continue;
                }
                let spec_key = if child_nested.is_empty() {
                    format_specialized_mod_name(&inst.module_type, &overrides, &real_overrides)
                } else {
                    format!(
                        "{}__{}",
                        format_specialized_mod_name(&inst.module_type, &overrides, &real_overrides),
                        inst.instance_name
                    )
                };
                instantiated.insert(inst.module_type.clone());
                instantiated.insert(spec_key.clone());
                if !modules.contains_key(&spec_key) {
                    if let Some((fname, src, unit_ps, prec_ps, toks, ctx)) =
                        raw_specs.get(&inst.module_type).cloned()
                    {
                        spec_budget = spec_budget.saturating_sub(1);
                        if let Ok(mut spec_mod) = reparse_module_with_context(
                            &fname,
                            &src,
                            unit_ps,
                            prec_ps,
                            &toks,
                            &ctx,
                            &shared_packages,
                            overrides,
                            real_overrides,
                        ) {
                            spec_mod.name = spec_key.clone();
                            raw_specs.insert(
                                spec_key.clone(),
                                (fname, src, unit_ps, prec_ps, toks, ctx),
                            );
                            modules.insert(spec_key.clone(), spec_mod);
                            if !child_nested.is_empty() {
                                pending_nested_ov.insert(spec_key.clone(), child_nested);
                            }
                            work_queue.push(spec_key.clone());
                        }
                    }
                }
                inst.module_type = spec_key;
                changed = true;
            }
            if changed {
                if let Some(m_mut) = modules.get_mut(&mod_key) {
                    m_mut.instances = updated_instances;
                }
            }
        }

        let (top_module, root_modules) = if let Some(top) = explicit_top {
            if !modules.contains_key(top) {
                return Err(format!("Specified top module '{top}' not found in input sources"));
            }
            let chosen = top.to_string();
            (chosen.clone(), vec![chosen])
        } else {
            // Elaborate all uninstantiated root modules in source declaration order
            // per IEEE 1800-2023 § 23.2; prefer a root with processes for `top_module`.
            let roots: Vec<String> = decl_order
                .iter()
                .filter(|name| !instantiated.contains(*name) && modules.contains_key(*name))
                .cloned()
                .collect();
            let roots = if roots.is_empty() {
                decl_order
                    .first()
                    .cloned()
                    .or_else(|| modules.keys().next().cloned())
                    .into_iter()
                    .collect()
            } else {
                roots
            };
            let chosen = roots
                .iter()
                .find(|n| modules.get(*n).map(|m| !m.processes.is_empty()).unwrap_or(false))
                .cloned()
                .unwrap_or_else(|| roots[0].clone());
            (chosen, roots)
        };

        Ok(CompiledSystem {
            top_module,
            root_modules,
            modules,
        })
    }
}

#[derive(Clone)]
struct ModuleUnitContext {
    unit_end_keyword: String,
    known_modules: HashSet<String>,
    unit_classes: BTreeMap<String, ClassDef>,
    unit_enums: BTreeMap<String, EnumTypeDef>,
    unit_enum_constants: BTreeMap<String, i64>,
    unit_enum_variant_width: BTreeMap<String, u32>,
    pkg_callables: BTreeMap<String, CallableDecl>,
    pkg_callables_by_pkg: BTreeMap<String, BTreeMap<String, CallableDecl>>,
    pkg_structs: BTreeMap<String, BTreeMap<String, StructTypeDef>>,
    pkg_vars: BTreeMap<String, Vec<(SignalDecl, Option<String>, Option<ProcExpr>, bool)>>,
    pkg_classes: BTreeMap<String, BTreeMap<String, ClassDef>>,
    root_callables: BTreeMap<String, CallableDecl>,
    pending_imports: Vec<String>,
    pending_import_callables: BTreeMap<String, CallableDecl>,
    pending_import_classes: BTreeMap<String, ClassDef>,
    pending_import_vars: Vec<(SignalDecl, Option<String>, Option<ProcExpr>, bool)>,
}

fn parse_cli_param_override(spec: &str) -> Result<(Vec<String>, Option<i64>, Option<f64>), String> {
    let Some((lhs_raw, rhs_raw)) = spec.split_once('=') else {
        return Err(format!(
            "Invalid -P parameter override '{spec}': expected <param>=<val>"
        ));
    };
    let lhs = lhs_raw.trim();
    let rhs = rhs_raw.trim();
    if lhs.is_empty() || rhs.is_empty() {
        return Err(format!(
            "Invalid -P parameter override '{spec}': empty parameter name or value"
        ));
    }
    let path: Vec<String> = lhs.split('.').map(|s| s.trim().to_string()).collect();
    if path.iter().any(|s| s.is_empty()) {
        return Err(format!(
            "Invalid -P parameter override '{spec}': malformed hierarchical path"
        ));
    }
    let rhs_toks = tokenize(rhs);
    let mut tp = ModuleParser::new(rhs_toks, rhs, "<cli-param>", 1000, 1);
    if let Ok(expr) = tp.parse_expr() {
        if tp.is_const_real_expr(&expr) {
            if let Some(rf) = tp.eval_const_real(&expr) {
                return Ok((path, Some(rf.round() as i64), Some(rf)));
            }
        }
        if let Some((val, w, is_signed)) = tp.eval_const_4state(&expr) {
            if val.bval == 0 {
                let iv = if is_signed && w > 0 && w < 64 {
                    let shift = 64 - w;
                    ((val.aval << shift) as i64) >> shift
                } else {
                    val.aval as i64
                };
                return Ok((path, Some(iv), None));
            }
        }
    }
    if let Ok(iv) = rhs.parse::<i64>() {
        return Ok((path, Some(iv), None));
    }
    if let Ok(rf) = rhs.parse::<f64>() {
        return Ok((path, Some(rf.round() as i64), Some(rf)));
    }
    Err(format!(
        "Invalid -P parameter value '{rhs}' for '{lhs}'"
    ))
}

fn reparse_module_with_context(
    fname: &str,
    src: &str,
    unit_ps: u64,
    prec_ps: u64,
    toks: &[Tok],
    ctx: &ModuleUnitContext,
    shared_packages: &BTreeMap<
        String,
        (
            BTreeMap<String, i64>,
            BTreeMap<String, EnumTypeDef>,
            BTreeMap<String, i64>,
        ),
    >,
    param_overrides: BTreeMap<String, i64>,
    param_real_overrides: BTreeMap<String, f64>,
) -> Result<CompiledModule, String> {
    let mut p = ModuleParser::new(toks.to_vec(), src, fname, unit_ps, prec_ps);
    p.unit_end_keyword = ctx.unit_end_keyword.clone();
    p.known_modules = ctx.known_modules.clone();
    p.unit_classes = ctx.unit_classes.clone();
    p.unit_enums = ctx.unit_enums.clone();
    p.unit_enum_constants = ctx.unit_enum_constants.clone();
    p.unit_enum_variant_width = ctx.unit_enum_variant_width.clone();
    p.pkg_callables = ctx.pkg_callables.clone();
    p.pkg_callables_by_pkg = ctx.pkg_callables_by_pkg.clone();
    p.pkg_structs = ctx.pkg_structs.clone();
    p.pkg_vars = ctx.pkg_vars.clone();
    p.pkg_classes = ctx.pkg_classes.clone();
    p.root_callables = ctx.root_callables.clone();
    p.pending_imports = ctx.pending_imports.clone();
    p.pending_import_callables = ctx.pending_import_callables.clone();
    p.pending_import_classes = ctx.pending_import_classes.clone();
    p.pending_import_vars = ctx.pending_import_vars.clone();
    p.packages = shared_packages.clone();
    p.param_overrides = param_overrides;
    p.param_real_overrides = param_real_overrides;
    p.parse_single_module()
}

fn format_specialized_mod_name(
    base: &str,
    params: &BTreeMap<String, i64>,
    real_params: &BTreeMap<String, f64>,
) -> String {
    let mut s = format!("{base}__P");
    for (k, v) in params {
        let sign = if *v < 0 { "n" } else { "" };
        s.push_str(&format!("_{}_{}{}", k, sign, v.unsigned_abs()));
    }
    for (k, rv) in real_params {
        s.push_str(&format!("_R_{}_{:016x}", k, rv.to_bits()));
    }
    s
}

#[derive(Debug, Clone)]
struct MacroDef {
    params: Option<Vec<(String, Option<String>)>>,
    body: String,
}

#[derive(Debug, Clone, Copy)]
struct CondFrame {
    parent_active: bool,
    any_taken: bool,
    current_active: bool,
}

fn init_macro_map(defines: &[&str]) -> HashMap<String, MacroDef> {
    let mut map = HashMap::new();
    for &d in defines {
        let trimmed = d.trim();
        if trimmed.is_empty() {
            continue;
        }
        if let Some((k, v)) = trimmed.split_once('=') {
            map.insert(
                k.trim().to_string(),
                MacroDef {
                    params: None,
                    body: v.trim().to_string(),
                },
            );
        } else {
            map.insert(
                trimmed.to_string(),
                MacroDef {
                    params: None,
                    body: "1".to_string(),
                },
            );
        }
    }
    map
}

fn strip_comments_preserve_lines(source: &str) -> String {
    let bytes = source.as_bytes();
    let mut out = String::with_capacity(source.len());
    let mut i = 0usize;
    let mut in_str = false;
    while i < bytes.len() {
        let b = bytes[i];
        if in_str {
            out.push(b as char);
            if b == b'\\' && i + 1 < bytes.len() {
                out.push(bytes[i + 1] as char);
                i += 2;
                continue;
            }
            if b == b'"' {
                in_str = false;
            }
            i += 1;
            continue;
        }
        if b == b'"' {
            in_str = true;
            out.push('"');
            i += 1;
            continue;
        }
        if b == b'/' && i + 1 < bytes.len() && bytes[i + 1] == b'/' {
            while i < bytes.len() && bytes[i] != b'\n' {
                i += 1;
            }
            continue;
        }
        if b == b'/' && i + 1 < bytes.len() && bytes[i + 1] == b'*' {
            i += 2;
            out.push(' ');
            while i < bytes.len() {
                if bytes[i] == b'*' && i + 1 < bytes.len() && bytes[i + 1] == b'/' {
                    i += 2;
                    break;
                }
                if bytes[i] == b'\n' {
                    out.push('\n');
                }
                i += 1;
            }
            continue;
        }
        out.push(b as char);
        i += 1;
    }
    out
}

fn join_continuations_preserve_lines(source: &str) -> Vec<String> {
    let raw_lines: Vec<&str> = source.split('\n').collect();
    let mut logical = Vec::with_capacity(raw_lines.len());
    let mut idx = 0usize;
    while idx < raw_lines.len() {
        let cur = raw_lines[idx].trim_end_matches('\r');
        if let Some(prefix) = cur.strip_suffix('\\') {
            let mut acc = prefix.to_string();
            let mut extra = 0usize;
            while idx + 1 < raw_lines.len() {
                idx += 1;
                extra += 1;
                let next_l = raw_lines[idx].trim_end_matches('\r');
                if let Some(np) = next_l.strip_suffix('\\') {
                    acc.push(' ');
                    acc.push_str(np.trim_start());
                } else {
                    acc.push(' ');
                    acc.push_str(next_l.trim_start());
                    break;
                }
            }
            logical.push(acc);
            for _ in 0..extra {
                logical.push(String::new());
            }
        } else {
            logical.push(cur.to_string());
        }
        idx += 1;
    }
    logical
}

fn resolve_include_content(
    current_file: &str,
    inc_target: &str,
    incdirs: &[&str],
    source_lookup: &BTreeMap<String, String>,
) -> Option<(String, String)> {
    let clean = inc_target.trim().trim_matches('"').trim_matches('<').trim_matches('>');
    if clean.is_empty() {
        return None;
    }
    if let Some(parent) = Path::new(current_file).parent() {
        let cand = parent.join(clean);
        if let Ok(txt) = std::fs::read_to_string(&cand) {
            return Some((cand.to_string_lossy().into_owned(), txt));
        }
    }
    for dir in incdirs {
        let cand = Path::new(dir).join(clean);
        if let Ok(txt) = std::fs::read_to_string(&cand) {
            return Some((cand.to_string_lossy().into_owned(), txt));
        }
    }
    if let Ok(txt) = std::fs::read_to_string(clean) {
        return Some((clean.to_string(), txt));
    }
    if let Some(txt) = source_lookup.get(clean) {
        return Some((clean.to_string(), txt.clone()));
    }
    let inc_base = Path::new(clean).file_name().and_then(|s| s.to_str()).unwrap_or(clean);
    for (k, v) in source_lookup {
        let k_base = Path::new(k).file_name().and_then(|s| s.to_str()).unwrap_or(k);
        if k == clean || k.ends_with(clean) || k_base == inc_base {
            return Some((k.clone(), v.clone()));
        }
    }
    None
}

#[allow(dead_code)]
fn preprocess_directives(source: &str, defines: &[&str]) -> String {
    let mut macros = init_macro_map(defines);
    let empty_lookup = BTreeMap::new();
    preprocess_directives_with_incdirs("<input>", source, &mut macros, &[], &empty_lookup)
}

fn preprocess_directives_with_incdirs(
    current_file: &str,
    source: &str,
    macros: &mut HashMap<String, MacroDef>,
    incdirs: &[&str],
    source_lookup: &BTreeMap<String, String>,
) -> String {
    preprocess_unit_recursive(current_file, source, macros, incdirs, source_lookup, 0)
}

fn preprocess_unit_recursive(
    current_file: &str,
    source: &str,
    macros: &mut HashMap<String, MacroDef>,
    incdirs: &[&str],
    source_lookup: &BTreeMap<String, String>,
    depth: usize,
) -> String {
    if depth >= 32 {
        return String::new();
    }
    let clean = strip_comments_preserve_lines(source);
    let logical_lines = join_continuations_preserve_lines(&clean);
    let mut out = String::with_capacity(source.len());
    let mut if_stack: Vec<CondFrame> = Vec::new();
    let mut virtual_file = current_file.to_string();
    let mut line_offset: isize = 0;

    let all_active = |stack: &[CondFrame]| stack.iter().all(|f| f.current_active);

    for (line_idx, raw) in logical_lines.into_iter().enumerate() {
        let line_no = ((line_idx as isize) + 1 + line_offset).max(1) as usize;
        let trimmed = raw.trim();
        if let Some(rest) = trimmed.strip_prefix("`ifdef") {
            let mac = rest.split_whitespace().next().unwrap_or("");
            let parent = all_active(&if_stack);
            let cond = macros.contains_key(mac);
            if_stack.push(CondFrame {
                parent_active: parent,
                any_taken: cond,
                current_active: parent && cond,
            });
            out.push('\n');
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix("`ifndef") {
            let mac = rest.split_whitespace().next().unwrap_or("");
            let parent = all_active(&if_stack);
            let cond = !macros.contains_key(mac);
            if_stack.push(CondFrame {
                parent_active: parent,
                any_taken: cond,
                current_active: parent && cond,
            });
            out.push('\n');
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix("`elsif") {
            let mac = rest.split_whitespace().next().unwrap_or("");
            if let Some(last) = if_stack.last_mut() {
                if last.parent_active && !last.any_taken && macros.contains_key(mac) {
                    last.any_taken = true;
                    last.current_active = true;
                } else {
                    last.current_active = false;
                }
            }
            out.push('\n');
            continue;
        }
        if trimmed.starts_with("`else") {
            if let Some(last) = if_stack.last_mut() {
                last.current_active = last.parent_active && !last.any_taken;
                last.any_taken = true;
            }
            out.push('\n');
            continue;
        }
        if trimmed.starts_with("`endif") {
            let _ = if_stack.pop();
            out.push('\n');
            continue;
        }

        if !all_active(&if_stack) {
            out.push('\n');
            continue;
        }

        if let Some(rest) = trimmed.strip_prefix("`define") {
            register_macro_define(rest, macros);
            out.push('\n');
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix("`line") {
            let mut parts = rest.trim().splitn(2, char::is_whitespace);
            if let Some(num_s) = parts.next() {
                if let Ok(new_line) = num_s.trim().parse::<isize>() {
                    line_offset = new_line - ((line_idx as isize) + 2);
                }
            }
            if let Some(file_rest) = parts.next() {
                let ft = file_rest.trim();
                if let Some(q1) = ft.find('"') {
                    if let Some(q2) = ft[q1 + 1..].find('"') {
                        virtual_file = ft[q1 + 1..q1 + 1 + q2].to_string();
                    }
                }
            }
            out.push('\n');
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix("`undefineall") {
            let _ = rest;
            macros.clear();
            out.push('\n');
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix("`undef") {
            let mac = rest.split_whitespace().next().unwrap_or("");
            macros.remove(mac);
            out.push('\n');
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix("`include") {
            if let Some((inc_path, inc_content)) =
                resolve_include_content(current_file, rest, incdirs, source_lookup)
            {
                let expanded_inc = preprocess_unit_recursive(
                    &inc_path,
                    &inc_content,
                    macros,
                    incdirs,
                    source_lookup,
                    depth + 1,
                );
                out.push_str(&expanded_inc);
                if !expanded_inc.ends_with('\n') {
                    out.push('\n');
                }
            } else {
                out.push('\n');
            }
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix("`timescale") {
            let parts: Vec<&str> = rest.split('/').collect();
            let unit = parts.first().map(|s| unit_str_to_ps(s.trim())).unwrap_or(1000);
            let prec = parts.get(1).map(|s| unit_str_to_ps(s.trim())).unwrap_or(1);
            out.push_str(&format!("__sv_timescale {unit} {}\n", prec.min(unit).max(1)));
            continue;
        }
        if is_ignored_compiler_directive(trimmed) {
            out.push('\n');
            continue;
        }

        let expanded = expand_macros_in_line(&raw, macros, 0, line_no, &virtual_file);
        let exp_trim = expanded.trim_start();
        if exp_trim.starts_with("`define")
            || exp_trim.starts_with("`ifdef")
            || exp_trim.starts_with("`ifndef")
        {
            if let Some(rest) = exp_trim.strip_prefix("`define") {
                register_macro_define(rest, macros);
                out.push('\n');
            } else {
                let with_nl = expanded
                    .replace("`ifdef", "\n`ifdef")
                    .replace("`ifndef", "\n`ifndef")
                    .replace("`elsif", "\n`elsif")
                    .replace("`else", "\n`else\n")
                    .replace("`endif", "\n`endif\n");
                let sub = preprocess_unit_recursive(
                    &virtual_file,
                    &with_nl,
                    macros,
                    incdirs,
                    source_lookup,
                    depth + 1,
                );
                out.push_str(&sub);
                if !sub.ends_with('\n') {
                    out.push('\n');
                }
            }
            continue;
        }
        out.push_str(&expanded);
        out.push('\n');
    }
    out
}

fn register_macro_define(rest: &str, macros: &mut HashMap<String, MacroDef>) {
    let rest = rest.trim_start();
    let escaped = rest.starts_with('\\');
    let name_end = if escaped {
        rest.find(char::is_whitespace).unwrap_or(rest.len())
    } else {
        rest.find(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
            .unwrap_or(rest.len())
    };
    if name_end > 0 {
        let name = &rest[..name_end];
        let after = &rest[name_end..];
        let after_scan = if escaped { after.trim_start() } else { after };
        if let Some(paren_rest) = after_scan.strip_prefix('(') {
            if let Some(close_idx) = paren_rest.find(')') {
                let params: Vec<(String, Option<String>)> = paren_rest[..close_idx]
                    .split(',')
                    .map(|p| p.trim())
                    .filter(|p| !p.is_empty())
                    .map(|p| {
                        if let Some((pname, dval)) = p.split_once('=') {
                            (pname.trim().to_string(), Some(dval.trim().to_string()))
                        } else {
                            (p.to_string(), None)
                        }
                    })
                    .collect();
                let body = paren_rest[close_idx + 1..].trim().to_string();
                macros.insert(
                    name.to_string(),
                    MacroDef {
                        params: Some(params),
                        body,
                    },
                );
            }
        } else {
            macros.insert(
                name.to_string(),
                MacroDef {
                    params: None,
                    body: after.trim().to_string(),
                },
            );
        }
    }
}

fn is_ignored_compiler_directive(trimmed: &str) -> bool {
    const IGNORED: &[&str] = &[
        "`timescale",
        "`default_nettype",
        "`celldefine",
        "`endcelldefine",
        "`resetall",
        "`pragma",
        "`begin_keywords",
        "`end_keywords",
        "`unconnected_drive",
        "`nounconnected_drive",
        "`protect",
        "`endprotect",
    ];
    IGNORED.iter().any(|p| {
        trimmed == *p
            || trimmed
                .strip_prefix(p)
                .map(|r| r.starts_with(char::is_whitespace) || r.is_empty())
                .unwrap_or(false)
    })
}

fn expand_macros_in_line(
    line: &str,
    macros: &HashMap<String, MacroDef>,
    depth: usize,
    line_no: usize,
    file_name: &str,
) -> String {
    if depth >= 16 || !line.contains('`') {
        return line.to_string();
    }
    let bytes = line.as_bytes();
    let mut out = String::with_capacity(line.len());
    let mut i = 0usize;
    let mut in_str = false;
    while i < bytes.len() {
        let b = bytes[i];
        if in_str {
            out.push(b as char);
            if b == b'\\' && i + 1 < bytes.len() {
                out.push(bytes[i + 1] as char);
                i += 2;
                continue;
            }
            if b == b'"' {
                in_str = false;
            }
            i += 1;
            continue;
        }
        if b == b'"' {
            in_str = true;
            out.push('"');
            i += 1;
            continue;
        }
        if b == b'`' && i + 1 < bytes.len() {
            // Escaped macro identifiers start with a backslash (`\name`) and
            // run until whitespace; ordinary identifiers are alphanumeric.
            let escaped = bytes[i + 1] == b'\\';
            if escaped || bytes[i + 1].is_ascii_alphabetic() || bytes[i + 1] == b'_' {
                let start = i + 1;
                let mut end = start + 1;
                if escaped {
                    while end < bytes.len() && !bytes[end].is_ascii_whitespace() {
                        end += 1;
                    }
                } else {
                    while end < bytes.len()
                        && (bytes[end].is_ascii_alphanumeric() || bytes[end] == b'_')
                    {
                        end += 1;
                    }
                }
                let name = &line[start..end];
                // Predefined compilation-unit macros.
                if name == "__LINE__" {
                    out.push_str(&line_no.to_string());
                    i = end;
                    continue;
                }
                if name == "__FILE__" {
                    out.push('"');
                    for ch in file_name.chars() {
                        match ch {
                            '\\' => out.push_str("\\\\"),
                            '"' => out.push_str("\\\""),
                            _ => out.push(ch),
                        }
                    }
                    out.push('"');
                    i = end;
                    continue;
                }
                if let Some(mdef) = macros.get(name) {
                    if let Some(ref params) = mdef.params {
                        let mut scan = end;
                        while scan < bytes.len() && bytes[scan].is_ascii_whitespace() {
                            scan += 1;
                        }
                        if scan < bytes.len() && bytes[scan] == b'(' {
                            if let Some((args, after_paren)) = parse_macro_call_args(line, scan) {
                                let substituted = subst_macro_params(&mdef.body, params, &args);
                                let nested =
                                    expand_macros_in_line(&substituted, macros, depth + 1, line_no, file_name);
                                out.push_str(&nested);
                                i = after_paren;
                                continue;
                            }
                        }
                    } else {
                        let clean_body = mdef.body.replace("``", "");
                        let nested =
                            expand_macros_in_line(&clean_body, macros, depth + 1, line_no, file_name);
                        out.push_str(&nested);
                        i = end;
                        continue;
                    }
                }
            }
        }
        out.push(b as char);
        i += 1;
    }
    out
}

fn parse_macro_call_args(line: &str, open_paren_idx: usize) -> Option<(Vec<String>, usize)> {
    let bytes = line.as_bytes();
    let mut depth = 0usize;
    let mut args = Vec::new();
    let mut cur = String::new();
    let mut i = open_paren_idx;
    let mut in_str = false;
    while i < bytes.len() {
        let b = bytes[i];
        if in_str {
            cur.push(b as char);
            if b == b'\\' && i + 1 < bytes.len() {
                cur.push(bytes[i + 1] as char);
                i += 2;
                continue;
            }
            if b == b'"' {
                in_str = false;
            }
            i += 1;
            continue;
        }
        match b {
            b'"' => {
                in_str = true;
                cur.push('"');
            }
            b'(' => {
                if depth > 0 {
                    cur.push('(');
                }
                depth += 1;
            }
            b'[' | b'{' => {
                depth += 1;
                cur.push(b as char);
            }
            b']' | b'}' => {
                depth = depth.saturating_sub(1);
                cur.push(b as char);
            }
            b')' => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    args.push(cur.trim().to_string());
                    return Some((args, i + 1));
                }
                cur.push(')');
            }
            b',' if depth == 1 => {
                args.push(cur.trim().to_string());
                cur.clear();
            }
            _ => cur.push(b as char),
        }
        i += 1;
    }
    None
}

fn subst_macro_params(
    body: &str,
    params: &[(String, Option<String>)],
    args: &[String],
) -> String {
    let mut resolved_args: Vec<String> = Vec::with_capacity(params.len());
    for (idx, (_, def)) in params.iter().enumerate() {
        let provided = args.get(idx).map(|s| s.as_str()).unwrap_or("");
        if provided.is_empty() {
            resolved_args.push(def.clone().unwrap_or_default());
        } else {
            resolved_args.push(provided.to_string());
        }
    }
    let bytes = body.as_bytes();
    let mut out = String::with_capacity(body.len());
    let mut i = 0usize;
    let mut in_str = false;
    let mut in_macro_str = false;
    while i < bytes.len() {
        let b = bytes[i];
        if !in_str && b == b'`' && i + 1 < bytes.len() {
            if in_macro_str
                && i + 3 < bytes.len()
                && bytes[i + 1] == b'\\'
                && bytes[i + 2] == b'`'
                && bytes[i + 3] == b'"'
            {
                out.push_str("\\\"");
                i += 4;
                continue;
            }
            if in_macro_str && bytes[i + 1] == b'\\' && i + 2 < bytes.len() && bytes[i + 2] == b'"' {
                out.push_str("\\\"");
                i += 3;
                continue;
            }
            if bytes[i + 1] == b'"' {
                in_macro_str = !in_macro_str;
                out.push('"');
                i += 2;
                continue;
            }
        }
        if in_str {
            out.push(b as char);
            if b == b'\\' && i + 1 < bytes.len() {
                out.push(bytes[i + 1] as char);
                i += 2;
                continue;
            }
            if b == b'"' {
                in_str = false;
            }
            i += 1;
            continue;
        }
        if !in_macro_str && b == b'"' {
            in_str = true;
            out.push('"');
            i += 1;
            continue;
        }
        if b.is_ascii_alphabetic() || b == b'_' {
            let start = i;
            i += 1;
            while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                i += 1;
            }
            let ident = &body[start..i];
            if let Some(pidx) = params.iter().position(|(p, _)| p == ident) {
                if let Some(arg) = resolved_args.get(pidx) {
                    out.push_str(arg);
                    continue;
                }
            }
            out.push_str(ident);
            continue;
        }
        out.push(b as char);
        i += 1;
    }
    out.replace("``", "")
}

fn parse_timescale_ps(source: &str) -> (u64, u64) {
    for line in source.lines() {
        let t = line.trim();
        if let Some(rest) = t.strip_prefix("`timescale") {
            let parts: Vec<&str> = rest.split('/').collect();
            let unit = parts.first().map(|s| unit_str_to_ps(s.trim())).unwrap_or(1000);
            let prec = parts.get(1).map(|s| unit_str_to_ps(s.trim())).unwrap_or(1);
            return (unit, prec.min(unit).max(1));
        }
    }
    (1000, 1000)
}

fn unit_str_to_ps(s: &str) -> u64 {
    let digits_end = s.find(|c: char| !c.is_ascii_digit()).unwrap_or(s.len());
    let num: u64 = s[..digits_end].parse().unwrap_or(1);
    let unit = s[digits_end..].trim();
    let mult = match unit {
        "s" => 1_000_000_000_000,
        "ms" => 1_000_000_000,
        "us" => 1_000_000,
        "ns" => 1000,
        "ps" | "fs" => 1,
        _ => 1000,
    };
    num * mult
}

fn tokenize(source: &str) -> Vec<Tok> {
    let bytes = source.as_bytes();
    let mut toks = Vec::new();
    let mut i = 0;
    let mut line = 1usize;

    while i < bytes.len() {
        let b = bytes[i];
        if b == b'\n' {
            line += 1;
            i += 1;
            continue;
        }
        if b.is_ascii_whitespace() {
            i += 1;
            continue;
        }
        if b == b'/' && i + 1 < bytes.len() && bytes[i + 1] == b'/' {
            while i < bytes.len() && bytes[i] != b'\n' {
                i += 1;
            }
            continue;
        }
        if b == b'/' && i + 1 < bytes.len() && bytes[i + 1] == b'*' {
            i += 2;
            while i + 1 < bytes.len() && !(bytes[i] == b'*' && bytes[i + 1] == b'/') {
                if bytes[i] == b'\n' {
                    line += 1;
                }
                i += 1;
            }
            i = (i + 2).min(bytes.len());
            continue;
        }
        if b == b'('
            && i + 1 < bytes.len()
            && bytes[i + 1] == b'*'
            && !matches!(toks.last().map(|t: &Tok| &t.kind), Some(TokKind::Sym(s)) if s == "@")
        {
            i += 2;
            while i + 1 < bytes.len() && !(bytes[i] == b'*' && bytes[i + 1] == b')') {
                if bytes[i] == b'\n' {
                    line += 1;
                }
                i += 1;
            }
            i = (i + 2).min(bytes.len());
            continue;
        }
        if b == b'`' {
            i += 1;
            while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                i += 1;
            }
            continue;
        }
        if b == b'"' {
            i += 1;
            let mut out: Vec<u8> = Vec::new();
            while i < bytes.len() && bytes[i] != b'"' {
                if bytes[i] == b'\\' && i + 1 < bytes.len() {
                    let esc = bytes[i + 1];
                    match esc {
                        b'n' => out.push(b'\n'),
                        b't' => out.push(b'\t'),
                        b'r' => out.push(b'\r'),
                        b'0' => out.push(0),
                        b'\\' => out.push(b'\\'),
                        b'"' => out.push(b'"'),
                        other => {
                            // Unknown escapes (notably Windows paths) keep
                            // their backslash.
                            out.push(b'\\');
                            out.push(other);
                        }
                    }
                    i += 2;
                    continue;
                }
                if bytes[i] == b'\n' {
                    line += 1;
                }
                out.push(bytes[i]);
                i += 1;
            }
            let s = String::from_utf8_lossy(&out).into_owned();
            if i < bytes.len() {
                i += 1;
            }
            toks.push(Tok {
                kind: TokKind::Str(s),
                line,
            });
            continue;
        }
        if b == b'$' {
            let start = i;
            i += 1;
            while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                i += 1;
            }
            toks.push(Tok {
                kind: TokKind::SysIdent(String::from_utf8_lossy(&bytes[start..i]).into_owned()),
                line,
            });
            continue;
        }
        if b.is_ascii_digit()
            || (b == b'\''
                && i + 1 < bytes.len()
                && matches!(
                    bytes[i + 1],
                    b'0' | b'1'
                        | b'x'
                        | b'X'
                        | b'z'
                        | b'Z'
                        | b'h'
                        | b'd'
                        | b'b'
                        | b'o'
                        | b's'
                        | b'H'
                        | b'D'
                        | b'B'
                        | b'O'
                        | b'S'
                ))
        {
            let start = i;
            if b.is_ascii_digit() {
                while i < bytes.len() && (bytes[i].is_ascii_digit() || bytes[i] == b'_') {
                    i += 1;
                }
                let mut sp = i;
                while sp < bytes.len() && matches!(bytes[sp], b' ' | b'\t') {
                    sp += 1;
                }
                if sp < bytes.len()
                    && bytes[sp] == b'\''
                    && sp + 1 < bytes.len()
                    && (matches!(
                        bytes[sp + 1],
                        b'0' | b'1'
                            | b'x'
                            | b'X'
                            | b'z'
                            | b'Z'
                            | b'?'
                            | b'h'
                            | b'd'
                            | b'b'
                            | b'o'
                            | b'H'
                            | b'D'
                            | b'B'
                            | b'O'
                    ) || (matches!(bytes[sp + 1], b's' | b'S')
                        && sp + 2 < bytes.len()
                        && matches!(
                            bytes[sp + 2],
                            b'b' | b'd' | b'h' | b'o' | b'B' | b'D' | b'H' | b'O'
                        )))
                {
                    i = sp;
                } else if i + 1 < bytes.len() && bytes[i] == b'.' && bytes[i + 1].is_ascii_digit() {
                    i += 1;
                    while i < bytes.len() && (bytes[i].is_ascii_digit() || bytes[i] == b'_') {
                        i += 1;
                    }
                }
            }
            if !bytes[start..i].contains(&b'\'')
                && i < bytes.len()
                && matches!(bytes[i], b'e' | b'E')
            {
                let exp_pos = i + 1;
                let exp_digit = if exp_pos < bytes.len() && matches!(bytes[exp_pos], b'+' | b'-') {
                    exp_pos + 1 < bytes.len() && bytes[exp_pos + 1].is_ascii_digit()
                } else {
                    exp_pos < bytes.len() && bytes[exp_pos].is_ascii_digit()
                };
                if exp_digit {
                    i = exp_pos;
                    if i < bytes.len() && matches!(bytes[i], b'+' | b'-') {
                        i += 1;
                    }
                    while i < bytes.len() && (bytes[i].is_ascii_digit() || bytes[i] == b'_') {
                        i += 1;
                    }
                }
            }
            if i < bytes.len()
                && bytes[i] == b'\''
                && i + 1 < bytes.len()
                && matches!(
                    bytes[i + 1],
                    b'0' | b'1'
                        | b'x'
                        | b'X'
                        | b'z'
                        | b'Z'
                        | b'?'
                        | b'h'
                        | b'd'
                        | b'b'
                        | b'o'
                        | b's'
                        | b'H'
                        | b'D'
                        | b'B'
                        | b'O'
                        | b'S'
                )
            {
                i += 1;
                if i < bytes.len() && matches!(bytes[i], b's' | b'S') {
                    i += 1;
                }
                if i < bytes.len() && matches!(bytes[i], b'b' | b'B' | b'd' | b'D' | b'h' | b'H' | b'o' | b'O') {
                    i += 1;
                    let mut scan = i;
                    while scan < bytes.len() && matches!(bytes[scan], b' ' | b'\t') {
                        scan += 1;
                    }
                    if scan < bytes.len()
                        && (bytes[scan].is_ascii_hexdigit()
                            || matches!(bytes[scan], b'x' | b'X' | b'z' | b'Z' | b'?'))
                    {
                        i = scan;
                    }
                } else if i < bytes.len() {
                    i += 1;
                }
                while i < bytes.len()
                    && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_' || bytes[i] == b'?')
                {
                    i += 1;
                }
            }
            toks.push(Tok {
                kind: TokKind::Number(String::from_utf8_lossy(&bytes[start..i]).into_owned()),
                line,
            });
            continue;
        }
        if b.is_ascii_alphabetic() || b == b'_' {
            let start = i;
            i += 1;
            while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                i += 1;
            }
            toks.push(Tok {
                kind: TokKind::Ident(String::from_utf8_lossy(&bytes[start..i]).into_owned()),
                line,
            });
            continue;
        }

        if let Some(sym4) = bytes.get(i..i + 4).and_then(|s| std::str::from_utf8(s).ok()) {
            if matches!(sym4, "<<<=" | ">>>=") {
                toks.push(Tok {
                    kind: TokKind::Sym(sym4.to_string()),
                    line,
                });
                i += 4;
                continue;
            }
        }
        if let Some(sym3) = bytes.get(i..i + 3).and_then(|s| std::str::from_utf8(s).ok()) {
            if matches!(
                sym3,
                "==="
                    | "!=="
                    | "<<<"
                    | ">>>"
                    | "<<="
                    | ">>="
                    | "==?"
                    | "!=?"
                    | "->>"
                    | "|=>"
                    | "|->"
                    | "<->"
            ) {
                toks.push(Tok {
                    kind: TokKind::Sym(sym3.to_string()),
                    line,
                });
                i += 3;
                continue;
            }
        }
        if let Some(sym2) = bytes.get(i..i + 2).and_then(|s| std::str::from_utf8(s).ok()) {
            if matches!(
                sym2,
                "<=" | ">="
                    | "=="
                    | "!="
                    | "&&"
                    | "||"
                    | "<<"
                    | ">>"
                    | "++"
                    | "--"
                    | "+="
                    | "-="
                    | "*="
                    | "/="
                    | "%="
                    | "&="
                    | "|="
                    | "^="
                    | "**"
                    | "+:"
                    | "-:"
                    | "->"
                    | "~&"
                    | "~|"
                    | "~^"
                    | "^~"
            ) {
                toks.push(Tok {
                    kind: TokKind::Sym(sym2.to_string()),
                    line,
                });
                i += 2;
                continue;
            }
        }
        toks.push(Tok {
            kind: TokKind::Sym((b as char).to_string()),
            line,
        });
        i += 1;
    }

    toks
}

/// Parses decimal or SystemVerilog literals (`'0`, `'1`, `16'h4865`, `32'b10xZ`, `8'sb1010`).
pub fn parse_sv_4state_literal(raw: &str) -> (Logic4Val, u32, bool) {
    let (v, w, fill, _) = parse_sv_4state_literal_signed(raw);
    (v, w, fill)
}

fn parse_sv_4state_literal_signed(raw: &str) -> (Logic4Val, u32, bool, bool) {
    let cleaned = raw.trim().replace(['_', ' ', '\t'], "");
    if cleaned == "'0" {
        return (Logic4Val::ZERO, 64, true, false);
    }
    if cleaned == "'1" {
        return (Logic4Val::ONE, 64, true, false);
    }
    if cleaned.eq_ignore_ascii_case("'x") {
        return (Logic4Val::X, 64, true, false);
    }
    if cleaned.eq_ignore_ascii_case("'z") || cleaned == "'?" {
        return (Logic4Val::Z, 64, true, false);
    }
    if let Some(tick) = cleaned.find('\'') {
        let width_part = &cleaned[..tick];
        let width: u32 = width_part.parse::<u32>().unwrap_or(32).min(64).max(1);
        let after = &cleaned[tick + 1..];
        let mut chars = after.chars();
        let mut base_ch = chars.next().unwrap_or('d').to_ascii_lowercase();
        let mut is_signed = false;
        if base_ch == 's' {
            is_signed = true;
            base_ch = chars.next().unwrap_or('d').to_ascii_lowercase();
        }
        let digits = chars.as_str();
        let (v, w, fill) = match base_ch {
            'd' => {
                if digits.eq_ignore_ascii_case("x") || digits.eq_ignore_ascii_case("?") {
                    (Logic4Val::X, width, false)
                } else if digits.eq_ignore_ascii_case("z") {
                    (Logic4Val::Z, width, false)
                } else {
                    let val = digits.parse::<u64>().unwrap_or(0);
                    let masked = if width < 64 {
                        val & ((1u64 << width) - 1)
                    } else {
                        val
                    };
                    (Logic4Val::from_u64(masked), width, false)
                }
            }
            'h' => parse_radix_bits(digits, 4, width),
            'o' => parse_radix_bits(digits, 3, width),
            'b' => parse_radix_bits(digits, 1, width),
            _ => (Logic4Val::ZERO, width, false),
        };
        return (v, w, fill, is_signed);
    }
    if cleaned.contains('.') {
        let f = cleaned.parse::<f64>().unwrap_or(0.0);
        return (Logic4Val::from_u64((f.round() as i64) as u64), 32, false, true);
    }
    let v = cleaned.parse::<u64>().unwrap_or(0);
    (Logic4Val::from_u64(v), 32, false, true)
}

fn parse_radix_bits_wide(digits: &str, bits_per_digit: u32, width: u32) -> Vec<(u64, u64)> {
    let nwords = ((width.max(1) as usize) + 63) / 64;
    let mut aval = vec![0u64; nwords];
    let mut bval = vec![0u64; nwords];
    let mask_digit = (1u64 << bits_per_digit) - 1;
    let mut bit_pos = 0usize;
    for ch in digits.chars().rev() {
        if bit_pos >= width as usize {
            break;
        }
        let (da, db) = match ch.to_ascii_lowercase() {
            'x' => (mask_digit, mask_digit),
            'z' | '?' => (0, mask_digit),
            c => (c.to_digit(1 << bits_per_digit).unwrap_or(0) as u64 & mask_digit, 0),
        };
        for b in 0..(bits_per_digit as usize) {
            let bp = bit_pos + b;
            if bp >= width as usize {
                break;
            }
            let wi = bp / 64;
            let bi = bp % 64;
            if (da >> b) & 1 != 0 {
                aval[wi] |= 1u64 << bi;
            }
            if (db >> b) & 1 != 0 {
                bval[wi] |= 1u64 << bi;
            }
        }
        bit_pos += bits_per_digit as usize;
    }
    let parsed_bits = (digits.len() as u32).saturating_mul(bits_per_digit);
    if parsed_bits > 0 && parsed_bits < width {
        let fill = digits.chars().next().unwrap_or('0').to_ascii_lowercase();
        let (fa, fb) = match fill {
            'x' => (1u64, 1u64),
            'z' | '?' => (0u64, 1u64),
            _ => (0u64, 0u64),
        };
        if fa != 0 || fb != 0 {
            for bp in (parsed_bits as usize)..(width as usize) {
                let wi = bp / 64;
                let bi = bp % 64;
                if fa != 0 {
                    aval[wi] |= 1u64 << bi;
                }
                if fb != 0 {
                    bval[wi] |= 1u64 << bi;
                }
            }
        }
    }
    aval.into_iter().zip(bval).collect()
}

fn parse_sv_4state_literal_wide_expr(raw: &str) -> ProcExpr {
    let cleaned = raw.trim().replace(['_', ' ', '\t'], "");
    if let Some(tick) = cleaned.find('\'') {
        let width_part = &cleaned[..tick];
        if let Ok(width) = width_part.parse::<u32>() {
            if width > 64 {
                let after = &cleaned[tick + 1..];
                let mut chars = after.chars();
                let mut base_ch = chars.next().unwrap_or('d').to_ascii_lowercase();
                let mut is_signed = false;
                if base_ch == 's' {
                    is_signed = true;
                    base_ch = chars.next().unwrap_or('d').to_ascii_lowercase();
                }
                let digits = chars.as_str();
                let words = match base_ch {
                    'h' => parse_radix_bits_wide(digits, 4, width),
                    'o' => parse_radix_bits_wide(digits, 3, width),
                    'b' => parse_radix_bits_wide(digits, 1, width),
                    'd' => {
                        if digits.eq_ignore_ascii_case("x") || digits.eq_ignore_ascii_case("?") {
                            let nwords = ((width as usize) + 63) / 64;
                            vec![(!0u64, !0u64); nwords]
                        } else if digits.eq_ignore_ascii_case("z") {
                            let nwords = ((width as usize) + 63) / 64;
                            vec![(0u64, !0u64); nwords]
                        } else {
                            let nwords = ((width as usize) + 63) / 64;
                            let mut w = vec![(0u64, 0u64); nwords];
                            if let Ok(v) = digits.parse::<u64>() {
                                w[0].0 = v;
                            }
                            w
                        }
                    }
                    _ => vec![(0u64, 0u64); ((width as usize) + 63) / 64],
                };
                return ProcExpr::WideLiteral {
                    words,
                    width,
                    is_signed,
                };
            }
        }
    }
    let (v, w, fill, is_signed) = parse_sv_4state_literal_signed(raw);
    ProcExpr::Literal {
        aval: v.aval,
        bval: v.bval,
        width: w,
        is_unsized_fill: fill,
        is_signed,
    }
}

fn parse_radix_bits(digits: &str, bits_per_digit: u32, width: u32) -> (Logic4Val, u32, bool) {
    let mut aval = 0u64;
    let mut bval = 0u64;
    let mask_digit = (1u64 << bits_per_digit) - 1;
    for ch in digits.chars() {
        aval = aval.wrapping_shl(bits_per_digit);
        bval = bval.wrapping_shl(bits_per_digit);
        match ch.to_ascii_lowercase() {
            'x' => {
                aval |= mask_digit;
                bval |= mask_digit;
            }
            'z' | '?' => {
                bval |= mask_digit;
            }
            c => {
                if let Some(d) = c.to_digit(1 << bits_per_digit) {
                    aval |= (d as u64) & mask_digit;
                }
            }
        }
    }
    let parsed_bits = (digits.len() as u32).saturating_mul(bits_per_digit);
    if parsed_bits > 0 && parsed_bits < width {
        let top_mask = width_mask_64(width) & !width_mask_64(parsed_bits);
        match digits.chars().next().unwrap_or('0').to_ascii_lowercase() {
            'x' => {
                aval |= top_mask;
                bval |= top_mask;
            }
            'z' | '?' => {
                bval |= top_mask;
            }
            _ => {}
        }
    }
    if width < 64 {
        let wmask = (1u64 << width) - 1;
        aval &= wmask;
        bval &= wmask;
    }
    (Logic4Val::new(aval, bval), width, false)
}

#[allow(dead_code)]
fn integral_type_properties(type_name: &str) -> (u32, bool) {
    match type_name {
        "byte" => (8, true),
        "shortint" => (16, true),
        "int" | "integer" => (32, true),
        "longint" | "real" | "realtime" | "shortreal" => (64, true),
        "time" => (64, false),
        _ => (0, false),
    }
}

fn parse_file_modules(file_name: &str, source: &str) -> Result<Vec<CompiledModule>, String> {
    let (unit_ps, prec_ps) = parse_timescale_ps(source);
    let mut pkgs = BTreeMap::new();
    Ok(
        parse_file_modules_with_slices(file_name, source, unit_ps, prec_ps, None, &mut pkgs)?
            .into_iter()
            .map(|(m, _)| m)
            .collect(),
    )
}

fn parse_file_modules_with_slices(
    file_name: &str,
    source: &str,
    unit_ps: u64,
    prec_ps: u64,
    param_overrides: Option<BTreeMap<String, i64>>,
    shared_packages: &mut BTreeMap<String, (BTreeMap<String, i64>, BTreeMap<String, EnumTypeDef>, BTreeMap<String, i64>)>,
) -> Result<Vec<(CompiledModule, Vec<Tok>)>, String> {
    Ok(parse_file_modules_with_context(
        file_name,
        source,
        unit_ps,
        prec_ps,
        param_overrides,
        shared_packages,
    )?
    .into_iter()
    .map(|(m, toks, _, _, _)| (m, toks))
    .collect())
}

fn parse_file_modules_with_context(
    file_name: &str,
    source: &str,
    unit_ps: u64,
    prec_ps: u64,
    param_overrides: Option<BTreeMap<String, i64>>,
    shared_packages: &mut BTreeMap<String, (BTreeMap<String, i64>, BTreeMap<String, EnumTypeDef>, BTreeMap<String, i64>)>,
) -> Result<Vec<(CompiledModule, Vec<Tok>, u64, u64, ModuleUnitContext)>, String> {
    let toks = tokenize(source);
    let mut p = ModuleParser::new(toks, source, file_name, unit_ps, prec_ps);
    p.packages = shared_packages.clone();
    if let Some(ov) = param_overrides {
        p.param_overrides = ov;
    }
    let res = p.parse_all_modules_with_context()?;
    *shared_packages = p.packages;
    Ok(res)
}

struct ModuleBodyCtx {
    parameters: BTreeMap<String, i64>,
    parameters_4state: BTreeMap<String, (u64, u64, u32, bool)>,
    param_order: Vec<String>,
    signals: Vec<SignalDecl>,
    wire_signals: HashSet<String>,
    arrays: Vec<ArrayDecl>,
    callables: BTreeMap<String, CallableDecl>,
    classes: BTreeMap<String, ClassDef>,
    class_vars: BTreeMap<String, String>,
    instances: Vec<ModuleInstantiation>,
    processes: Vec<ProcProcess>,
    sva_assertions: Vec<SvaDirectiveInfo>,
}

struct ModuleParser<'a> {
    toks: Vec<Tok>,
    pos: usize,
    raw_lines: Vec<&'a str>,
    file_name: String,
    unit_ps: u64,
    prec_ps: u64,
    has_timescale: bool,
    unit_end_keyword: String,
    next_branch_id: u32,
    constants: BTreeMap<String, i64>,
    constants_4state: BTreeMap<String, (Logic4Val, u32, bool)>,
    constants_real: BTreeMap<String, f64>,
    local_real_vars: HashSet<String>,
    func_meta: BTreeMap<String, (u32, bool, bool, bool)>,
    pending_param_inits: Vec<(SignalDecl, ProcExpr, usize)>,
    param_overrides: BTreeMap<String, i64>,
    param_real_overrides: BTreeMap<String, f64>,
    packages: BTreeMap<String, (BTreeMap<String, i64>, BTreeMap<String, EnumTypeDef>, BTreeMap<String, i64>)>,
    enums: BTreeMap<String, EnumTypeDef>,
    enum_constants: BTreeMap<String, i64>,
    known_modules: HashSet<String>,
    instance_arrays: HashSet<String>,
    known_signals: HashSet<String>,
    known_arrays: HashSet<String>,
    known_events: HashSet<String>,
    genvars: HashSet<String>,
    gen_uid: usize,
    /// Tasks/functions declared inside packages, keyed by name.
    pkg_callables: BTreeMap<String, CallableDecl>,
    /// Tasks/functions declared inside packages, keyed by pkg_name -> fn_name.
    pkg_callables_by_pkg: BTreeMap<String, BTreeMap<String, CallableDecl>>,
    /// Packed struct/union types declared inside packages: pkg_name -> (type_name -> StructTypeDef).
    pkg_structs: BTreeMap<String, BTreeMap<String, StructTypeDef>>,
    /// Variables/events declared inside packages: pkg_name -> Vec<(SignalDecl, struct_type, init_expr, is_event)>.
    pkg_vars: BTreeMap<String, Vec<(SignalDecl, Option<String>, Option<ProcExpr>, bool)>>,
    /// Classes declared inside packages: pkg_name -> (class_name -> ClassDef).
    pkg_classes: BTreeMap<String, BTreeMap<String, ClassDef>>,
    /// Top-level `$root` tasks/functions declared outside modules/packages.
    root_callables: BTreeMap<String, CallableDecl>,
    /// Classes declared at file scope (`$unit`), visible to all modules.
    unit_classes: BTreeMap<String, ClassDef>,
    /// Classes visible in the current module/scope.
    classes: BTreeMap<String, ClassDef>,
    /// Variables/arrays declared with a class type: var_name -> class_name.
    class_vars: BTreeMap<String, String>,
    /// Classes imported via `import pkg::*;` or `import pkg::cls;`, consumed by next module.
    pending_import_classes: BTreeMap<String, ClassDef>,
    /// Packed struct/union type definitions, keyed by type name.
    structs: BTreeMap<String, StructTypeDef>,
    /// Variables declared with a struct type, keyed by variable name.
    struct_vars: BTreeMap<String, String>,
    /// Signals declared with two or more packed dimensions
    /// (`logic [1:0][7:0] arr`): element width, total width, lower index.
    packed_array_sigs: BTreeMap<String, (u32, u32, i64)>,
    /// Full packed dimension chain for multi-dim packed arrays:
    /// `vec![(left, right, elem_width)]` ordered outermost-to-innermost.
    packed_dims_sigs: BTreeMap<String, Vec<(i64, i64, u32)>>,
    /// Bounds of unpacked arrays: (lo1, depth1, lo2, depth2, is_dynamic).
    array_dims: BTreeMap<String, (i64, usize, i64, usize, bool)>,
    /// Unpacked/dynamic/queue typedefs: typedef_name -> (elem_width, is_signed, is_two_state, is_real, is_string, lo_idx, depth, left_idx, right_idx, is_dynamic, is_queue, max_len).
    array_typedefs: BTreeMap<String, (u32, bool, bool, bool, bool, i64, usize, i64, i64, bool, bool, Option<usize>)>,
    /// Packed element range of unpacked arrays: (packed_lo, elem_width).
    array_packed_dims: BTreeMap<String, (i64, u32)>,
    /// Non-zero LSB of packed vector signals (`reg [4:1] x` -> `1`).
    signal_lsb: BTreeMap<String, i64>,
    /// Packed vector (left, right) bounds (`bit [2:8] p` -> `(2, 8)`).
    signal_ranges: BTreeMap<String, (i64, i64)>,
    /// Variables that are an array of structs: name -> (element type,
    /// element width, lowest index).
    struct_array_vars: BTreeMap<String, (String, u32, i64, usize)>,
    /// 2D packed struct arrays: name -> (lo1, d1, lo2, d2, elem_w).
    struct_array_2d_dims: BTreeMap<String, (i64, usize, i64, usize, u32)>,
    /// Counter used to name anonymous inline struct types.
    next_struct_id: usize,
    /// Typedefs declared at file scope; visible to every module in the unit and
    /// re-applied after the per-module scope reset.
    unit_enums: BTreeMap<String, EnumTypeDef>,
    unit_enum_constants: BTreeMap<String, i64>,
    enum_variant_width: BTreeMap<String, u32>,
    unit_enum_variant_width: BTreeMap<String, u32>,
    enum_var_names: HashSet<String>,
    pending_error: Option<String>,
    /// Names of `string` variables declared inside procedural code. They are
    /// surfaced as module-level string signals so the executor stores text.
    local_strings: Vec<String>,
    block_scope_stack: Vec<String>,
    block_static_aliases: Vec<HashMap<String, String>>,
    pending_static_vars: Vec<(SignalDecl, Option<ProcExpr>, usize)>,
    pending_local_arrays: Vec<ArrayDecl>,
    pending_local_signals: Vec<SignalDecl>,
    /// Callable names brought in by `import` statements, consumed by the next
    /// module body.
    pending_imports: Vec<String>,
    pending_import_callables: BTreeMap<String, CallableDecl>,
    pending_import_vars: Vec<(SignalDecl, Option<String>, Option<ProcExpr>, bool)>,
    executable_lines: BTreeMap<u32, String>,
    branch_decls: Vec<CoverageBranchDecl>,
    pending_compile_error: Option<String>,
}

#[inline]
fn width_mask_64(w: u32) -> u64 {
    if w == 0 {
        0
    } else if w >= 64 {
        u64::MAX
    } else {
        (1u64 << w) - 1
    }
}

impl<'a> ModuleParser<'a> {
    fn new(
        toks: Vec<Tok>,
        source: &'a str,
        file_name: &str,
        unit_ps: u64,
        prec_ps: u64,
    ) -> Self {
        Self {
            toks,
            pos: 0,
            raw_lines: source.lines().collect(),
            file_name: file_name.to_string(),
            unit_ps,
            prec_ps,
            has_timescale: false,
            unit_end_keyword: "endmodule".to_string(),
            next_branch_id: 1,
            constants: BTreeMap::new(),
            constants_4state: BTreeMap::new(),
            constants_real: BTreeMap::new(),
            local_real_vars: HashSet::new(),
            func_meta: BTreeMap::new(),
            pending_param_inits: Vec::new(),
            param_overrides: BTreeMap::new(),
            param_real_overrides: BTreeMap::new(),
            packages: BTreeMap::new(),
            enums: BTreeMap::new(),
            enum_constants: BTreeMap::new(),
            known_modules: HashSet::new(),
            instance_arrays: HashSet::new(),
            known_signals: HashSet::new(),
            known_arrays: HashSet::new(),
            known_events: HashSet::new(),
            genvars: HashSet::new(),
            gen_uid: 0,
            pkg_callables: BTreeMap::new(),
            pkg_callables_by_pkg: BTreeMap::new(),
            pkg_structs: BTreeMap::new(),
            pkg_vars: BTreeMap::new(),
            pkg_classes: BTreeMap::new(),
            root_callables: BTreeMap::new(),
            unit_classes: BTreeMap::new(),
            classes: BTreeMap::new(),
            class_vars: BTreeMap::new(),
            pending_import_classes: BTreeMap::new(),
            structs: BTreeMap::new(),
            struct_vars: BTreeMap::new(),
            packed_array_sigs: BTreeMap::new(),
            packed_dims_sigs: BTreeMap::new(),
            array_dims: BTreeMap::new(),
            array_typedefs: BTreeMap::new(),
            array_packed_dims: BTreeMap::new(),
            signal_lsb: BTreeMap::new(),
            signal_ranges: BTreeMap::new(),
            struct_array_vars: BTreeMap::new(),
            struct_array_2d_dims: BTreeMap::new(),
            next_struct_id: 0,
            unit_enums: BTreeMap::new(),
            unit_enum_constants: BTreeMap::new(),
            enum_variant_width: BTreeMap::new(),
            unit_enum_variant_width: BTreeMap::new(),
            enum_var_names: HashSet::new(),
            pending_error: None,
            local_strings: Vec::new(),
            block_scope_stack: Vec::new(),
            block_static_aliases: Vec::new(),
            pending_static_vars: Vec::new(),
            pending_local_arrays: Vec::new(),
            pending_local_signals: Vec::new(),
            pending_imports: Vec::new(),
            pending_import_callables: BTreeMap::new(),
            pending_import_vars: Vec::new(),
            executable_lines: BTreeMap::new(),
            branch_decls: Vec::new(),
            pending_compile_error: None,
        }
    }

    fn peek(&self) -> Option<&Tok> {
        self.toks.get(self.pos)
    }

    fn peek_n(&self, offset: usize) -> Option<&Tok> {
        self.toks.get(self.pos + offset)
    }

    fn cur_line(&self) -> usize {
        self.peek().map(|t| t.line).unwrap_or(1)
    }

    fn next(&mut self) -> Option<Tok> {
        if self.pos < self.toks.len() {
            let t = self.toks[self.pos].clone();
            self.pos += 1;
            Some(t)
        } else {
            None
        }
    }

    fn is_kw(&self, kw: &str) -> bool {
        matches!(self.peek().map(|t| &t.kind), Some(TokKind::Ident(s)) if s == kw)
    }

    fn is_sym(&self, sym: &str) -> bool {
        matches!(self.peek().map(|t| &t.kind), Some(TokKind::Sym(s)) if s == sym)
    }

    fn eat_kw(&mut self, kw: &str) -> bool {
        if self.is_kw(kw) {
            self.pos += 1;
            true
        } else {
            false
        }
    }

    fn eat_sym(&mut self, sym: &str) -> bool {
        if self.is_sym(sym) {
            self.pos += 1;
            true
        } else {
            false
        }
    }

    fn expect_ident(&mut self) -> Result<String, String> {
        match self.next() {
            Some(Tok {
                kind: TokKind::Ident(s),
                ..
            }) => Ok(s),
            other => Err(format!(
                "Expected identifier at line {}, found {:?}",
                self.cur_line(),
                other.map(|t| t.kind)
            )),
        }
    }

    fn record_line(&mut self, line: usize) {
        if line == 0 {
            return;
        }
        let text = self
            .raw_lines
            .get(line - 1)
            .map(|s| s.trim().to_string())
            .unwrap_or_default();
        self.executable_lines.insert(line as u32, text);
    }

    fn parse_time_unit_ps(&mut self) -> Option<u64> {
        let num_tok = match self.peek().map(|t| t.kind.clone()) {
            Some(TokKind::Number(n)) => {
                self.pos += 1;
                n
            }
            _ => return None,
        };
        let val: f64 = num_tok.replace('_', "").parse().unwrap_or(1.0);
        let mult: f64 = match self.peek().map(|t| &t.kind) {
            Some(TokKind::Ident(u)) if matches!(u.as_str(), "s" | "ms" | "us" | "ns" | "ps" | "fs") => {
                let m = match u.as_str() {
                    "s" => 1e12,
                    "ms" => 1e9,
                    "us" => 1e6,
                    "ns" => 1e3,
                    "ps" => 1.0,
                    "fs" => 1e-3,
                    _ => 1e3,
                };
                self.pos += 1;
                m
            }
            _ => self.unit_ps as f64,
        };
        Some((val * mult).round().max(1.0) as u64)
    }

    fn parse_timeunit_stmt(&mut self, allow_override: bool) {
        if self.eat_kw("timeunit") {
            let u = self.parse_time_unit_ps();
            let p = if self.eat_sym("/") {
                self.parse_time_unit_ps()
            } else {
                None
            };
            let _ = self.eat_sym(";");
            if allow_override {
                if let Some(ups) = u {
                    self.unit_ps = ups;
                }
                if let Some(pps) = p {
                    self.prec_ps = pps.min(self.unit_ps).max(1);
                }
            }
        } else if self.eat_kw("timeprecision") {
            let p = self.parse_time_unit_ps();
            let _ = self.eat_sym(";");
            if allow_override {
                if let Some(pps) = p {
                    self.prec_ps = pps.min(self.unit_ps).max(1);
                }
            }
        }
    }

    fn snapshot_unit_context(&self) -> ModuleUnitContext {
        ModuleUnitContext {
            unit_end_keyword: self.unit_end_keyword.clone(),
            known_modules: self.known_modules.clone(),
            unit_classes: self.unit_classes.clone(),
            unit_enums: self.unit_enums.clone(),
            unit_enum_constants: self.unit_enum_constants.clone(),
            unit_enum_variant_width: self.unit_enum_variant_width.clone(),
            pkg_callables: self.pkg_callables.clone(),
            pkg_callables_by_pkg: self.pkg_callables_by_pkg.clone(),
            pkg_structs: self.pkg_structs.clone(),
            pkg_vars: self.pkg_vars.clone(),
            pkg_classes: self.pkg_classes.clone(),
            root_callables: self.root_callables.clone(),
            pending_imports: self.pending_imports.clone(),
            pending_import_callables: self.pending_import_callables.clone(),
            pending_import_classes: self.pending_import_classes.clone(),
            pending_import_vars: self.pending_import_vars.clone(),
        }
    }

    fn parse_all_modules_with_context(
        &mut self,
    ) -> Result<Vec<(CompiledModule, Vec<Tok>, u64, u64, ModuleUnitContext)>, String> {
        // Pre-scan module/program names so portless instantiations (e.g. `dut inst[4];`)
        // can be distinguished from variable/type declarations regardless of declaration order.
        let mut idx = 0usize;
        while idx + 1 < self.toks.len() {
            if let TokKind::Ident(kw) = &self.toks[idx].kind {
                if kw == "module" || kw == "program" || kw == "macromodule" {
                    if let TokKind::Ident(mname) = &self.toks[idx + 1].kind {
                        self.known_modules.insert(mname.clone());
                    }
                }
            }
            idx += 1;
        }
        let mut out = Vec::new();
        while self.pos < self.toks.len() {
            if self.eat_kw("__sv_timescale") {
                if let (Some(TokKind::Number(u)), Some(TokKind::Number(p))) = (
                    self.peek().map(|t| t.kind.clone()),
                    self.peek_n(1).map(|t| t.kind.clone()),
                ) {
                    self.pos += 2;
                    self.unit_ps = u.parse().unwrap_or(1000).max(1);
                    self.prec_ps = p.parse().unwrap_or(1).min(self.unit_ps).max(1);
                    self.has_timescale = true;
                }
            } else if self.is_kw("timeunit") || self.is_kw("timeprecision") {
                let allow = !self.has_timescale;
                self.parse_timeunit_stmt(allow);
            } else if self.eat_kw("package") {
                self.parse_package_decl();
            } else if self.eat_kw("primitive") {
                while let Some(t) = self.next() {
                    if matches!(&t.kind, TokKind::Ident(s) if s == "endprimitive") {
                        break;
                    }
                }
            } else if self.eat_kw("import") {
                self.parse_import_stmt(None);
            } else if self.is_kw("class")
                || (self.is_kw("virtual")
                    && matches!(self.peek_n(1).map(|t| &t.kind), Some(TokKind::Ident(s)) if s == "class"))
            {
                if let Some(cd) = self.parse_class_decl() {
                    self.unit_classes.insert(cd.name.clone(), cd.clone());
                    self.classes.insert(cd.name.clone(), cd);
                }
            } else if self.is_kw("function") || self.is_kw("task") {
                let is_fn = self.is_kw("function");
                if let Ok(Some(cd)) = self.parse_callable_decl(is_fn) {
                    self.root_callables.insert(cd.name.clone(), cd);
                }
            } else if self.is_kw("typedef") {
                // File-scope typedefs are visible to every module in the unit.
                self.parse_typedef_enum();
                self.unit_enums = self.enums.clone();
                self.unit_enum_constants = self.enum_constants.clone();
                self.unit_enum_variant_width = self.enum_variant_width.clone();
            } else if self.eat_kw("module") {
                self.unit_end_keyword = "endmodule".to_string();
                let (su, sp) = (self.unit_ps, self.prec_ps);
                let unit_ctx = self.snapshot_unit_context();
                let start = self.pos;
                let m = self.parse_single_module()?;
                let end = self.pos.min(self.toks.len());
                (self.unit_ps, self.prec_ps) = (su, sp);
                out.push((m, self.toks[start..end].to_vec(), su, sp, unit_ctx));
            } else if self.eat_kw("program") {
                self.unit_end_keyword = "endprogram".to_string();
                let (su, sp) = (self.unit_ps, self.prec_ps);
                let unit_ctx = self.snapshot_unit_context();
                let start = self.pos;
                let m = self.parse_single_module()?;
                let end = self.pos.min(self.toks.len());
                (self.unit_ps, self.prec_ps) = (su, sp);
                out.push((m, self.toks[start..end].to_vec(), su, sp, unit_ctx));
            } else {
                self.pos += 1;
            }
        }
        Ok(out)
    }

    fn parse_package_decl(&mut self) {
        let Ok(pkg_name) = self.expect_ident() else {
            while let Some(t) = self.next() {
                if matches!(&t.kind, TokKind::Ident(s) if s == "endpackage") {
                    break;
                }
            }
            return;
        };
        let _ = self.eat_sym(";");
        let saved_consts = std::mem::take(&mut self.constants);
        let saved_consts_4s = std::mem::take(&mut self.constants_4state);
        let saved_enums = std::mem::take(&mut self.enums);
        let saved_econsts = std::mem::take(&mut self.enum_constants);
        let saved_structs = std::mem::take(&mut self.structs);
        let saved_struct_vars = std::mem::take(&mut self.struct_vars);
        let saved_signals = std::mem::take(&mut self.known_signals);
        let saved_events = std::mem::take(&mut self.known_events);
        let mut pkg_params = BTreeMap::new();
        let mut pkg_order = Vec::new();
        let mut this_pkg_classes: BTreeMap<String, ClassDef> = BTreeMap::new();
        let mut this_pkg_callables: BTreeMap<String, CallableDecl> = BTreeMap::new();
        let mut this_pkg_vars: Vec<(SignalDecl, Option<String>, Option<ProcExpr>, bool)> = Vec::new();
        while let Some(_) = self.peek() {
            if self.eat_kw("endpackage") {
                if self.eat_sym(":") {
                    let _ = self.next();
                }
                break;
            }
            if self.is_kw("parameter") || self.is_kw("localparam") {
                self.parse_param_decl(&mut pkg_params, Some(&mut pkg_order));
            } else if self.is_kw("typedef") {
                self.parse_typedef_enum();
            } else if self.is_kw("class")
                || (self.is_kw("virtual")
                    && matches!(self.peek_n(1).map(|t| &t.kind), Some(TokKind::Ident(s)) if s == "class"))
            {
                if let Some(cd) = self.parse_class_decl() {
                    self.classes.insert(cd.name.clone(), cd.clone());
                    this_pkg_classes.insert(cd.name.clone(), cd);
                }
            } else if self.is_kw("function") || self.is_kw("task") {
                let is_fn = self.is_kw("function");
                if let Ok(Some(cd)) = self.parse_callable_decl(is_fn) {
                    self.pkg_callables.insert(cd.name.clone(), cd.clone());
                    this_pkg_callables.insert(cd.name.clone(), cd);
                }
            } else if self.eat_kw("import") {
                self.parse_import_stmt(Some(&mut pkg_params));
            } else if self.eat_kw("event") {
                loop {
                    if let Ok(ev) = self.expect_ident() {
                        self.known_events.insert(ev.clone());
                        self.known_signals.insert(ev.clone());
                        this_pkg_vars.push((
                            SignalDecl {
                                name: ev,
                                width: 1,
                                is_input: false,
                                is_output: false,
                                type_name: "event".to_string(),
                                is_signed: false,
                                is_two_state: false,
                                default_expr: None,
                            },
                            None,
                            None,
                            true,
                        ));
                    }
                    if !self.eat_sym(",") {
                        break;
                    }
                }
                let _ = self.eat_sym(";");
            } else if let Some(Tok {
                kind: TokKind::Ident(ty),
                ..
            }) = self.peek().cloned()
            {
                if self.structs.contains_key(&ty)
                    || self.enums.contains_key(&ty)
                    || integral_type_properties(&ty).0 != 0
                {
                    self.pos += 1;
                    let (mut w, mut is_signed) = integral_type_properties(&ty);
                    let mut is_two_state =
                        matches!(ty.as_str(), "bit" | "byte" | "shortint" | "int" | "longint");
                    let mut st_opt = None;
                    if let Some(sd) = self.structs.get(&ty) {
                        w = sd.width;
                        is_signed = false;
                        is_two_state = false;
                        st_opt = Some(ty.clone());
                    } else if let Some(ed) = self.enums.get(&ty) {
                        w = ed.width;
                        is_signed = ed.is_signed;
                        is_two_state = ed.is_two_state;
                    }
                    while self.is_kw("signed") || self.is_kw("unsigned") {
                        is_signed = self.is_kw("signed");
                        self.pos += 1;
                    }
                    if self.is_sym("[") {
                        w = self.parse_range_width();
                    }
                    loop {
                        if let Ok(vname) = self.expect_ident() {
                            self.known_signals.insert(vname.clone());
                            if let Some(ref stn) = st_opt {
                                self.struct_vars.insert(vname.clone(), stn.clone());
                            }
                            let init_expr = if self.eat_sym("=") {
                                self.parse_expr().ok()
                            } else {
                                None
                            };
                            this_pkg_vars.push((
                                SignalDecl {
                                    name: vname,
                                    width: w,
                                    is_input: false,
                                    is_output: false,
                                    type_name: ty.clone(),
                                    is_signed,
                                    is_two_state,
                                    default_expr: None,
                                },
                                st_opt.clone(),
                                init_expr,
                                false,
                            ));
                        }
                        if !self.eat_sym(",") {
                            break;
                        }
                    }
                    let _ = self.eat_sym(";");
                } else {
                    self.pos += 1;
                }
            } else {
                self.pos += 1;
            }
        }
        let p_consts = std::mem::replace(&mut self.constants, saved_consts);
        let _p_consts_4s = std::mem::replace(&mut self.constants_4state, saved_consts_4s);
        let p_enums = std::mem::replace(&mut self.enums, saved_enums);
        let p_econsts = std::mem::replace(&mut self.enum_constants, saved_econsts);
        let p_structs = std::mem::replace(&mut self.structs, saved_structs);
        let _p_struct_vars = std::mem::replace(&mut self.struct_vars, saved_struct_vars);
        self.known_signals = saved_signals;
        self.known_events = saved_events;
        let mut merged_consts = pkg_params;
        merged_consts.extend(p_consts);
        merged_consts.extend(p_econsts.clone());
        for cd in this_pkg_callables.values_mut() {
            inline_consts_in_stmts(&mut cd.body, &merged_consts);
        }
        if !this_pkg_classes.is_empty() {
            self.pkg_classes.insert(pkg_name.clone(), this_pkg_classes);
        }
        if !this_pkg_callables.is_empty() {
            self.pkg_callables_by_pkg
                .insert(pkg_name.clone(), this_pkg_callables);
        }
        if !p_structs.is_empty() {
            self.pkg_structs.insert(pkg_name.clone(), p_structs);
        }
        if !this_pkg_vars.is_empty() {
            self.pkg_vars.insert(pkg_name.clone(), this_pkg_vars);
        }
        self.packages.insert(pkg_name, (merged_consts, p_enums, p_econsts));
    }

    fn parse_import_stmt(&mut self, mut params_out: Option<&mut BTreeMap<String, i64>>) {
        while let Some(_) = self.peek() {
            if self.eat_sym(";") {
                break;
            }
            if let Ok(pkg) = self.expect_ident() {
                let mut import_all = false;
                let mut single_sym: Option<String> = None;
                if self.eat_sym(":") && self.eat_sym(":") {
                    if self.eat_sym("*") {
                        import_all = true;
                    } else if !self.is_sym(";") {
                        if let Ok(sym) = self.expect_ident() {
                            single_sym = Some(sym);
                        }
                    }
                }
                if import_all {
                    if let Some(pcalls) = self.pkg_callables_by_pkg.get(&pkg).cloned() {
                        for (fname, cd) in pcalls {
                            self.func_meta.insert(
                                fname.clone(),
                                (
                                    cd.return_width,
                                    cd.return_is_signed,
                                    cd.return_is_two_state,
                                    cd.return_is_real,
                                ),
                            );
                            self.pending_imports.push(fname.clone());
                            self.pending_import_callables.insert(fname, cd);
                        }
                    }
                    if let Some(pclasses) = self.pkg_classes.get(&pkg).cloned() {
                        for (cname, cdef) in pclasses {
                            self.classes.insert(cname.clone(), cdef.clone());
                            self.pending_import_classes.insert(cname, cdef);
                        }
                    }
                    if let Some(pstructs) = self.pkg_structs.get(&pkg).cloned() {
                        for (sname, sdef) in pstructs {
                            self.structs.insert(sname, sdef);
                        }
                    }
                    if let Some(pvars) = self.pkg_vars.get(&pkg).cloned() {
                        for item in pvars {
                            self.known_signals.insert(item.0.name.clone());
                            if let Some(ref stn) = item.1 {
                                self.struct_vars.insert(item.0.name.clone(), stn.clone());
                            }
                            if item.3 {
                                self.known_events.insert(item.0.name.clone());
                            }
                            self.pending_import_vars.push(item);
                        }
                    }
                    if let Some((consts, enums, econsts)) = self.packages.get(&pkg).cloned() {
                        for (k, v) in consts {
                            self.constants.insert(k.clone(), v);
                            if let Some(ref mut p) = params_out {
                                p.insert(k, v);
                            }
                        }
                        for (k, v) in enums {
                            self.enums.insert(k, v);
                        }
                        for (k, v) in econsts {
                            self.enum_constants.insert(k, v);
                        }
                    }
                } else if let Some(sym) = single_sym {
                    if let Some(cd) = self
                        .pkg_callables_by_pkg
                        .get(&pkg)
                        .and_then(|m| m.get(&sym))
                        .cloned()
                    {
                        self.func_meta.insert(
                            sym.clone(),
                            (
                                cd.return_width,
                                cd.return_is_signed,
                                cd.return_is_two_state,
                                cd.return_is_real,
                            ),
                        );
                        self.pending_imports.push(sym.clone());
                        self.pending_import_callables.insert(sym.clone(), cd);
                    }
                    if let Some(cdef) =
                        self.pkg_classes.get(&pkg).and_then(|m| m.get(&sym)).cloned()
                    {
                        self.classes.insert(sym.clone(), cdef.clone());
                        self.pending_import_classes.insert(sym.clone(), cdef);
                    }
                    if let Some(sdef) =
                        self.pkg_structs.get(&pkg).and_then(|m| m.get(&sym)).cloned()
                    {
                        self.structs.insert(sym.clone(), sdef);
                    }
                    if let Some(pvars) = self.pkg_vars.get(&pkg) {
                        for item in pvars {
                            if item.0.name == sym {
                                self.known_signals.insert(item.0.name.clone());
                                if let Some(ref stn) = item.1 {
                                    self.struct_vars.insert(item.0.name.clone(), stn.clone());
                                }
                                if item.3 {
                                    self.known_events.insert(item.0.name.clone());
                                }
                                self.pending_import_vars.push(item.clone());
                            }
                        }
                    }
                    if let Some((consts, enums, econsts)) = self.packages.get(&pkg) {
                        if let Some(&v) = consts.get(&sym) {
                            self.constants.insert(sym.clone(), v);
                            if let Some(ref mut p) = params_out {
                                p.insert(sym.clone(), v);
                            }
                        }
                        if let Some(ed) = enums.get(&sym) {
                            self.enums.insert(sym.clone(), ed.clone());
                        }
                        if let Some(&v) = econsts.get(&sym) {
                            self.enum_constants.insert(sym.clone(), v);
                        }
                    }
                }
            } else {
                self.pos += 1;
            }
            let _ = self.eat_sym(",");
        }
    }

    fn parse_single_module(&mut self) -> Result<CompiledModule, String> {
        self.next_branch_id = 1;
        self.constants.clear();
        self.constants_4state.clear();
        self.constants_real.clear();
        self.local_real_vars.clear();
        self.func_meta.clear();
        self.pending_param_inits.clear();
        self.enums.clear();
        self.enum_constants.clear();
        self.enum_variant_width.clear();
        self.enum_var_names.clear();
        self.pending_error = None;
        self.classes = self.unit_classes.clone();
        for (k, v) in std::mem::take(&mut self.pending_import_classes) {
            self.classes.insert(k, v);
        }
        self.class_vars.clear();
        // File-scope typedefs are part of the compilation unit and stay visible.
        for (k, v) in self.unit_enums.clone() {
            self.enums.entry(k).or_insert(v);
        }
        for (k, v) in self.unit_enum_constants.clone() {
            self.enum_constants.entry(k).or_insert(v);
        }
        for (k, v) in self.unit_enum_variant_width.clone() {
            self.enum_variant_width.entry(k).or_insert(v);
        }
        self.known_signals.clear();
        self.instance_arrays.clear();
        self.known_arrays.clear();
        self.known_events.clear();
        self.genvars.clear();
        self.gen_uid = 0;
        self.local_strings.clear();
        self.block_scope_stack.clear();
        self.block_static_aliases.clear();
        self.pending_static_vars.clear();
        self.packed_array_sigs.clear();
        self.packed_dims_sigs.clear();
        self.array_dims.clear();
        self.array_packed_dims.clear();
        self.signal_lsb.clear();
        self.struct_array_2d_dims.clear();
        self.executable_lines.clear();
        self.branch_decls.clear();

        let mod_name = self.expect_ident()?;
        let mut ctx = ModuleBodyCtx {
            parameters: BTreeMap::new(),
            parameters_4state: BTreeMap::new(),
            param_order: Vec::new(),
            signals: Vec::new(),
            wire_signals: HashSet::new(),
            arrays: Vec::new(),
            callables: BTreeMap::new(),
            classes: self.classes.clone(),
            class_vars: BTreeMap::new(),
            instances: Vec::new(),
            processes: Vec::new(),
            sva_assertions: Vec::new(),
        };

        while self.eat_kw("import") {
            self.parse_import_stmt(Some(&mut ctx.parameters));
        }
        // Optional #( parameter ... )
        if self.is_sym("#") {
            self.pos += 1;
            if self.eat_sym("(") {
                self.parse_param_header(&mut ctx.parameters, &mut ctx.param_order);
            }
        }

        // Optional port list ( ... )
        if self.eat_sym("(") {
            self.parse_port_header(&mut ctx.signals, &mut ctx.arrays);
            for sig in &ctx.signals {
                if !sig.is_input {
                    if let Some(ref expr) = sig.default_expr {
                        ctx.processes.push(ProcProcess::VarInit {
                            body: vec![ProcStmt::BlockingAssign {
                                target: AssignTarget::Signal(sig.name.clone()),
                                expr: expr.clone(),
                                line: 1,
                            }],
                            line: 1,
                        });
                    }
                }
            }
        }
        while self.eat_kw("import") {
            self.parse_import_stmt(Some(&mut ctx.parameters));
        }
        let port_count = ctx.signals.len();
        let _ = self.eat_sym(";");

        // Seed overrides immediately in case port/localparams reference overridden parameters
        for (k, &v) in &self.param_overrides {
            self.constants.insert(k.clone(), v);
            ctx.parameters.insert(k.clone(), v);
        }
        for (k, &rv) in &self.param_real_overrides {
            self.constants_real.insert(k.clone(), rv);
        }

        self.parse_module_body(&mut ctx, true)?;

        // Procedural `string` locals become module-level string signals so the
        // executor allocates text storage for them.
        for name in std::mem::take(&mut self.local_strings) {
            Self::upsert_signal(
                &mut ctx.signals,
                &mut self.known_signals,
                SignalDecl {
                    name: name.clone(),
                    width: 8,
                    is_input: false,
                    is_output: false,
                    type_name: "string".to_string(),
                    is_signed: false,
                    is_two_state: false,
                    default_expr: None,
                },
                false,
            );
        }

        let static_inits = std::mem::take(&mut self.pending_static_vars);
        for (sig, init_opt, s_line) in &static_inits {
            let sname = sig.name.clone();
            Self::upsert_signal(&mut ctx.signals, &mut self.known_signals, sig.clone(), true);
            if let Some(expr) = init_opt {
                ctx.processes.push(ProcProcess::VarInit {
                    body: vec![ProcStmt::BlockingAssign {
                        target: AssignTarget::Signal(sname),
                        expr: expr.clone(),
                        line: *s_line,
                    }],
                    line: *s_line,
                });
            }
        }

        // Make $root and imported/qualified package tasks/functions/classes/vars available.
        for (name, cd) in &self.root_callables {
            ctx.callables.entry(name.clone()).or_insert_with(|| cd.clone());
        }
        for (name, cd) in std::mem::take(&mut self.pending_import_callables) {
            ctx.callables.entry(name).or_insert(cd);
        }
        for name in std::mem::take(&mut self.pending_imports) {
            if let Some(cd) = self.pkg_callables.get(&name) {
                ctx.callables.entry(name).or_insert_with(|| cd.clone());
            }
        }
        for (pkg, pcalls) in &self.pkg_callables_by_pkg {
            for (fname, cd) in pcalls {
                ctx.callables
                    .entry(format!("{pkg}::{fname}"))
                    .or_insert_with(|| cd.clone());
            }
        }
        for (pkg, pvars) in &self.pkg_vars {
            for (sig, st_opt, init_opt, is_ev) in pvars {
                let qname = format!("{pkg}::{}", sig.name);
                let mut qsig = sig.clone();
                qsig.name = qname.clone();
                Self::upsert_signal(&mut ctx.signals, &mut self.known_signals, qsig, true);
                if let Some(stn) = st_opt {
                    self.struct_vars.insert(qname.clone(), stn.clone());
                }
                if *is_ev {
                    self.known_events.insert(qname.clone());
                }
                if let Some(expr) = init_opt {
                    ctx.processes.push(ProcProcess::VarInit {
                        body: vec![ProcStmt::BlockingAssign {
                            target: AssignTarget::Signal(qname),
                            expr: expr.clone(),
                            line: 1,
                        }],
                        line: 1,
                    });
                }
            }
        }
        for (sig, st_opt, init_opt, is_ev) in std::mem::take(&mut self.pending_import_vars) {
            let sname = sig.name.clone();
            Self::upsert_signal(&mut ctx.signals, &mut self.known_signals, sig, true);
            if let Some(stn) = st_opt {
                self.struct_vars.insert(sname.clone(), stn);
            }
            if is_ev {
                self.known_events.insert(sname.clone());
            }
            if let Some(expr) = init_opt {
                ctx.processes.push(ProcProcess::VarInit {
                    body: vec![ProcStmt::BlockingAssign {
                        target: AssignTarget::Signal(sname),
                        expr,
                        line: 1,
                    }],
                    line: 1,
                });
            }
        }
        for (k, v) in std::mem::take(&mut self.pending_import_classes) {
            ctx.classes.entry(k).or_insert(v);
        }
        for arr in std::mem::take(&mut self.pending_local_arrays) {
            if !ctx.arrays.iter().any(|a| a.name == arr.name) {
                ctx.arrays.push(arr);
            }
        }
        for sig in std::mem::take(&mut self.pending_local_signals) {
            Self::upsert_signal(&mut ctx.signals, &mut self.known_signals, sig, true);
        }
        let param_inits = std::mem::take(&mut self.pending_param_inits);
        let has_param_inits = !param_inits.is_empty();
        for (sig, expr, pline) in param_inits {
            let sname = sig.name.clone();
            Self::upsert_signal(&mut ctx.signals, &mut self.known_signals, sig, true);
            ctx.processes.push(ProcProcess::VarInit {
                body: vec![ProcStmt::BlockingAssign {
                    target: AssignTarget::Signal(sname),
                    expr,
                    line: pline,
                }],
                line: pline,
            });
            // Constant function calls in parameter/localparam initializers must not
            // leave mutated static function variables for subsequent constant calls
            // or runtime simulation.
            for (ssig, init_opt, s_line) in &static_inits {
                if let Some(s_expr) = init_opt {
                    ctx.processes.push(ProcProcess::VarInit {
                        body: vec![ProcStmt::BlockingAssign {
                            target: AssignTarget::Signal(ssig.name.clone()),
                            expr: s_expr.clone(),
                            line: *s_line,
                        }],
                        line: *s_line,
                    });
                }
            }
        }
        let _ = has_param_inits;

        for (k, v) in self.class_vars.clone() {
            ctx.class_vars.entry(k).or_insert(v);
        }

        let parameters_4state = self
            .constants_4state
            .iter()
            .map(|(k, &(v, w, s))| (k.clone(), (v.aval, v.bval, w, s)))
            .collect();

        if let Some(err) = self.pending_compile_error.take() {
            return Err(err);
        }
        Ok(CompiledModule {
            name: mod_name,
            file_name: self.file_name.clone(),
            timescale_unit_ps: self.unit_ps,
            timescale_prec_ps: self.prec_ps,
            parameters: ctx.parameters,
            parameters_4state,
            real_parameters: self.constants_real.clone(),
            signal_ranges: self.signal_ranges.clone(),
            param_order: ctx.param_order,
            port_count,
            enums: self.enums.clone(),
            enum_constants: self.enum_constants.clone(),
            signals: ctx.signals,
            wire_signals: ctx.wire_signals,
            arrays: ctx.arrays,
            callables: ctx.callables,
            classes: ctx.classes,
            class_vars: ctx.class_vars,
            instances: ctx.instances,
            processes: ctx.processes,
            sva_assertions: ctx.sva_assertions,
            executable_lines: self.executable_lines.clone(),
            branch_decls: self.branch_decls.clone(),
        })
    }

    fn parse_module_body(
        &mut self,
        ctx: &mut ModuleBodyCtx,
        stop_at_endmodule: bool,
    ) -> Result<(), String> {
        while let Some(tok) = self.peek().cloned() {
            let end_keyword = self.unit_end_keyword.clone();
            if stop_at_endmodule && self.eat_kw(&end_keyword) {
                if self.eat_sym(":") {
                    let _ = self.next();
                }
                break;
            }
            match &tok.kind {
                TokKind::Ident(kw) if kw == "__sv_timescale" => {
                    self.pos += 1;
                    if let (Some(TokKind::Number(u)), Some(TokKind::Number(p))) = (
                        self.peek().map(|t| t.kind.clone()),
                        self.peek_n(1).map(|t| t.kind.clone()),
                    ) {
                        self.pos += 2;
                        self.unit_ps = u.parse().unwrap_or(1000).max(1);
                        self.prec_ps = p.parse().unwrap_or(1).min(self.unit_ps).max(1);
                        self.has_timescale = true;
                    }
                }
                TokKind::Ident(kw) if kw == "timeunit" || kw == "timeprecision" => {
                    self.parse_timeunit_stmt(true);
                }
                TokKind::Ident(kw) if kw == "generate" || kw == "endgenerate" => {
                    self.pos += 1;
                }
                TokKind::Ident(kw) if kw == "genvar" => {
                    self.pos += 1;
                    loop {
                        if let Ok(gv) = self.expect_ident() {
                            self.genvars.insert(gv);
                        }
                        if !self.eat_sym(",") {
                            break;
                        }
                    }
                    let _ = self.eat_sym(";");
                }
                TokKind::Ident(kw) if kw == "for" => {
                    self.unroll_generate_for(ctx)?;
                }
                TokKind::Ident(kw) if kw == "if" => {
                    self.unroll_generate_if(ctx)?;
                }
                TokKind::Ident(kw) if kw == "case" => {
                    self.unroll_generate_case(ctx)?;
                }
                TokKind::Ident(kw) if kw == "parameter" => {
                    self.parse_param_decl(&mut ctx.parameters, Some(&mut ctx.param_order));
                }
                TokKind::Ident(kw) if kw == "localparam" => {
                    self.parse_param_decl(&mut ctx.parameters, None);
                }
                TokKind::Ident(kw) if kw == "typedef" => {
                    self.parse_typedef_enum();
                }
                TokKind::Ident(kw) if kw == "import" => {
                    self.pos += 1;
                    self.parse_import_stmt(Some(&mut ctx.parameters));
                }
                TokKind::Ident(kw) if kw == "input" || kw == "output" || kw == "inout" => {
                    self.parse_body_port_decl(ctx);
                }
                TokKind::Ident(kw) if kw == "event" => {
                    self.pos += 1;
                    loop {
                        if let Ok(ev) = self.expect_ident() {
                            self.known_events.insert(ev.clone());
                            Self::upsert_signal(
                                &mut ctx.signals,
                                &mut self.known_signals,
                                SignalDecl {
                                    name: ev,
                                    width: 1,
                                    is_input: false,
                                    is_output: false,
                                    type_name: "event".to_string(),
                                    is_signed: false,
                                    is_two_state: false,
                                    default_expr: None,
                                },
                                false,
                            );
                        }
                        if !self.eat_sym(",") {
                            break;
                        }
                    }
                    let _ = self.eat_sym(";");
                }
                TokKind::Ident(kw) if kw == "enum" => {
                    self.parse_inline_enum_decl(ctx, tok.line);
                }
                TokKind::Ident(kw) if kw == "struct" || kw == "union" => {
                    self.parse_struct_decl(ctx);
                }
                TokKind::Ident(kw)
                    if matches!(kw.as_str(), "wire" | "reg" | "logic" | "var")
                        && matches!(
                            self.peek_n(1).map(|t| &t.kind),
                            Some(TokKind::Ident(s)) if s == "struct" || s == "union"
                        ) =>
                {
                    let is_wire = kw == "wire";
                    let before = ctx.signals.len();
                    self.pos += 1;
                    self.parse_struct_decl(ctx);
                    if is_wire {
                        for s in &ctx.signals[before..] {
                            ctx.wire_signals.insert(s.name.clone());
                        }
                    }
                }
                TokKind::Ident(kw)
                    if matches!(kw.as_str(), "wire" | "reg" | "logic" | "var")
                        && matches!(
                            self.peek_n(1).map(|t| &t.kind),
                            Some(TokKind::Ident(tn)) if self.enums.contains_key(tn)
                        ) =>
                {
                    let is_wire = kw == "wire";
                    let before = ctx.signals.len();
                    self.pos += 1;
                    let alias = match self.peek().map(|t| t.kind.clone()) {
                        Some(TokKind::Ident(tn)) => tn,
                        _ => return Ok(()),
                    };
                    self.parse_alias_decl(ctx, alias);
                    if is_wire {
                        for s in &ctx.signals[before..] {
                            ctx.wire_signals.insert(s.name.clone());
                        }
                    }
                }
                TokKind::Ident(kw)
                    if matches!(
                        kw.as_str(),
                        "logic"
                            | "reg"
                            | "wire"
                            | "int"
                            | "integer"
                            | "byte"
                            | "shortint"
                            | "longint"
                            | "bit"
                            | "time"
                            | "real"
                            | "realtime"
                            | "shortreal"
                            | "wand"
                            | "wor"
                            | "tri"
                            | "tri0"
                            | "tri1"
                            | "supply0"
                            | "supply1"
                            | "string"
                    ) =>
                {
                    self.parse_signal_decl(
                        &mut ctx.signals,
                        &mut ctx.arrays,
                        Some(&mut ctx.processes),
                        false,
                        false,
                        None,
                    );
                }
                TokKind::Ident(kw)
                    if kw == "class"
                        || (kw == "virtual"
                            && matches!(
                                self.peek_n(1).map(|t| &t.kind),
                                Some(TokKind::Ident(s)) if s == "class"
                            )) =>
                {
                    if let Some(cd) = self.parse_class_decl() {
                        self.classes.insert(cd.name.clone(), cd.clone());
                        ctx.classes.insert(cd.name.clone(), cd);
                    }
                }
                TokKind::Ident(cname) if self.classes.contains_key(cname) => {
                    let cname = cname.clone();
                    let decl_line = tok.line;
                    self.pos += 1;
                    loop {
                        let Ok(vname) = self.expect_ident() else {
                            break;
                        };
                        if self.is_sym("[") {
                            let is_dynamic = matches!(
                                self.peek_n(1).map(|t| &t.kind),
                                Some(TokKind::Sym(s)) if s == "]"
                            ) || matches!(
                                self.peek_n(1).map(|t| &t.kind),
                                Some(TokKind::SysIdent(s)) if s == "$"
                            );
                            let (lo_idx, depth) = self.parse_array_dim();
                            let (dim2_lo, dim2_depth) = if self.is_sym("[") {
                                self.parse_array_dim()
                            } else {
                                (0, 0)
                            };
                            while self.is_sym("[") {
                                self.skip_brackets();
                            }
                            if self.eat_sym("=") {
                                let _ = self.parse_expr();
                            }
                            self.known_arrays.insert(vname.clone());
                            self.array_dims.insert(
                                vname.clone(),
                                (lo_idx, depth, dim2_lo, dim2_depth, is_dynamic),
                            );
                            self.class_vars.insert(vname.clone(), cname.clone());
                            ctx.class_vars.insert(vname.clone(), cname.clone());
                            ctx.arrays.push(ArrayDecl {
                                name: vname,
                                elem_width: 64,
                                depth,
                                is_dynamic,
                                lo_idx,
                                dim2_lo,
                                dim2_depth,
                                is_signed: false,
                                is_real: false,
                                is_queue: false,
                                max_len: None,
                                is_string: false,
                                left_idx: lo_idx,
                                right_idx: if is_dynamic { -1 } else { lo_idx + (depth as i64) - 1 },
                                is_two_state: false,
                            });
                        } else {
                            self.class_vars.insert(vname.clone(), cname.clone());
                            ctx.class_vars.insert(vname.clone(), cname.clone());
                            Self::upsert_signal(
                                &mut ctx.signals,
                                &mut self.known_signals,
                                SignalDecl {
                                    name: vname.clone(),
                                    width: 64,
                                    is_input: false,
                                    is_output: false,
                                    type_name: cname.clone(),
                                    is_signed: false,
                                    is_two_state: true,
                                    default_expr: None,
                                },
                                true,
                            );
                            if self.eat_sym("=") {
                                if let Ok(expr) = self.parse_expr() {
                                    ctx.processes.push(ProcProcess::VarInit {
                                        body: vec![ProcStmt::BlockingAssign {
                                            target: AssignTarget::Signal(vname),
                                            expr,
                                            line: decl_line,
                                        }],
                                        line: decl_line,
                                    });
                                }
                            }
                        }
                        if !self.eat_sym(",") {
                            break;
                        }
                    }
                    let _ = self.eat_sym(";");
                }
                TokKind::Ident(pkg)
                    if (self.packages.contains_key(pkg) || self.pkg_structs.contains_key(pkg))
                        && matches!(self.peek_n(1).map(|t| &t.kind), Some(TokKind::Sym(s)) if s == ":")
                        && matches!(self.peek_n(2).map(|t| &t.kind), Some(TokKind::Sym(s)) if s == ":") =>
                {
                    let pkg_name = pkg.clone();
                    self.pos += 3;
                    if let Some(Tok {
                        kind: TokKind::Ident(tn),
                        ..
                    }) = self.peek().cloned()
                    {
                        if let Some(ed) = self
                            .packages
                            .get(&pkg_name)
                            .and_then(|(_, enums, _)| enums.get(&tn))
                            .cloned()
                        {
                            let qtn = format!("{pkg_name}::{tn}");
                            self.enums.insert(qtn.clone(), ed);
                            if let Some(sd) = self
                                .pkg_structs
                                .get(&pkg_name)
                                .and_then(|m| m.get(&tn))
                                .cloned()
                            {
                                self.structs.insert(qtn.clone(), sd);
                            }
                            self.parse_alias_decl(ctx, qtn);
                        } else if let Some(sd) = self
                            .pkg_structs
                            .get(&pkg_name)
                            .and_then(|m| m.get(&tn))
                            .cloned()
                        {
                            let qtn = format!("{pkg_name}::{tn}");
                            let w = sd.width;
                            self.structs.insert(qtn.clone(), sd);
                            self.enums.entry(qtn.clone()).or_insert(EnumTypeDef {
                                type_name: qtn.clone(),
                                width: w,
                                is_signed: false,
                                is_two_state: false,
                                variants: BTreeMap::new(),
                                ordered_values: Vec::new(),
                            });
                            self.parse_alias_decl(ctx, qtn);
                        }
                    }
                }
                TokKind::Ident(tn) if self.array_typedefs.contains_key(tn) => {
                    let td = self.array_typedefs[tn];
                    let decl_line = tok.line;
                    self.pos += 1;
                    loop {
                        let Ok(vname) = self.expect_ident() else {
                            break;
                        };
                        let (lo_idx, depth, left_idx, right_idx, is_dynamic, is_queue, max_len) =
                            if self.is_sym("[") {
                                let (l, d, lf, rg, iq, ml) = self.parse_array_dim_full();
                                while self.is_sym("[") {
                                    self.skip_brackets();
                                }
                                (l, d, lf, rg, d == 0 || iq, iq, ml)
                            } else {
                                (td.5, td.6, td.7, td.8, td.9, td.10, td.11)
                            };
                        let init_expr = if self.eat_sym("=") {
                            self.parse_expr().ok()
                        } else {
                            None
                        };
                        self.known_arrays.insert(vname.clone());
                        self.array_dims.insert(
                            vname.clone(),
                            (lo_idx, depth, 0, 0, is_dynamic),
                        );
                        ctx.arrays.push(ArrayDecl {
                            name: vname.clone(),
                            elem_width: td.0,
                            depth,
                            is_dynamic,
                            lo_idx,
                            dim2_lo: 0,
                            dim2_depth: 0,
                            is_signed: td.1,
                            is_real: td.3,
                            is_queue,
                            max_len,
                            is_string: td.4,
                            left_idx,
                            right_idx,
                            is_two_state: td.2,
                        });
                        if let Some(expr) = init_expr {
                            ctx.processes.push(ProcProcess::VarInit {
                                body: vec![ProcStmt::BlockingAssign {
                                    target: AssignTarget::Signal(vname),
                                    expr,
                                    line: decl_line,
                                }],
                                line: decl_line,
                            });
                        }
                        if !self.eat_sym(",") {
                            break;
                        }
                    }
                    let _ = self.eat_sym(";");
                }
                TokKind::Ident(tn) if self.enums.contains_key(tn) => {
                    // Enum-typed and `typedef`'d integral declarations share the
                    // same declarator grammar, so reuse `parse_signal_decl` with
                    // the alias width forced (this also handles array dims and
                    // initializers, which a bare enum declaration does not).
                    let alias = tn.clone();
                    self.parse_alias_decl(ctx, alias);
                }
                TokKind::Ident(kw) if kw == "function" || kw == "task" => {
                    let is_fn = kw == "function";
                    if let Some(cdecl) = self.parse_callable_decl(is_fn)? {
                        ctx.callables.insert(cdecl.name.clone(), cdecl);
                    }
                }
                TokKind::Ident(kw) if kw == "assign" => {
                    self.pos += 1;
                    let line = self.cur_line();
                    // Optional drive strength `(pull1, strong0)`.
                    if self.is_sym("(") {
                        let mut depth = 0usize;
                        while let Some(t) = self.peek() {
                            let is_open = matches!(&t.kind, TokKind::Sym(s) if s == "(");
                            let is_close = matches!(&t.kind, TokKind::Sym(s) if s == ")");
                            self.pos += 1;
                            if is_open {
                                depth += 1;
                            } else if is_close {
                                depth -= 1;
                                if depth == 0 {
                                    break;
                                }
                            }
                        }
                    }
                    // Optional continuous-assignment delay `#5`.
                    if self.eat_sym("#") {
                        let _ = self.parse_delay_ticks();
                    }
                    let target = self.parse_assign_target()?;
                    let _ = self.eat_sym("=");
                    let expr = self.parse_expr()?;
                    let _ = self.eat_sym(";");
                    self.record_line(line);
                    ctx.processes
                        .push(ProcProcess::ContinuousAssign { target, expr, line });
                }
                TokKind::Ident(kw) if kw == "always_comb" => {
                    let line = tok.line;
                    self.pos += 1;
                    let body = self.parse_stmt_or_block()?;
                    if stmt_list_has_timing(&body) {
                        return Err(format!(
                            "Line {line}: timing/fork statements are not allowed inside always_comb"
                        ));
                    }
                    ctx.processes.push(ProcProcess::AlwaysComb {
                        body,
                        line,
                        run_at_t0: true,
                    });
                }
                TokKind::Ident(kw) if kw == "always_latch" => {
                    let line = tok.line;
                    self.pos += 1;
                    let body = self.parse_stmt_or_block()?;
                    if stmt_list_has_timing(&body) {
                        return Err(format!(
                            "Line {line}: timing/fork statements are not allowed inside always_latch"
                        ));
                    }
                    ctx.processes.push(ProcProcess::AlwaysComb {
                        body,
                        line,
                        run_at_t0: true,
                    });
                }
                TokKind::Ident(kw) if kw == "always_ff" || kw == "always" => {
                    let is_ff = kw == "always_ff";
                    let line = tok.line;
                    self.pos += 1;
                    if self.is_sym("#") {
                        if is_ff {
                            return Err(format!(
                                "Line {line}: delay control is not allowed on always_ff"
                            ));
                        }
                        self.pos += 1;
                        let (ticks, is_ps) = self.parse_delay_ticks()?;
                        let delay_ticks = if is_ps {
                            (ticks / self.unit_ps.max(1)).max(1)
                        } else {
                            ticks.max(1)
                        };
                        let body = self.parse_stmt_or_block()?;
                        ctx.processes.push(ProcProcess::AlwaysPeriodic {
                            delay_ticks,
                            body,
                            line,
                        });
                    } else if self.is_sym("@") {
                        let sens = self.parse_sensitivity_list()?;
                        let body = self.parse_stmt_or_block()?;
                        if is_ff && stmt_list_has_timing(&body) {
                            return Err(format!(
                                "Line {line}: timing/fork statements are not allowed inside always_ff"
                            ));
                        }
                        let has_event_sig =
                            sens.iter().any(|(s, _)| self.known_events.contains(s));
                        let comb_sens = !has_event_sig
                            && (sens.is_empty() || sens.iter().all(|(_, e)| *e == EdgeKind::Any));
                        if has_event_sig && !is_ff {
                            ctx.processes.push(ProcProcess::Initial {
                                body: vec![ProcStmt::WhileWait {
                                    cond: ProcExpr::Literal {
                                        aval: 1,
                                        bval: 0,
                                        width: 32,
                                        is_unsized_fill: false,
                                        is_signed: false,
                                    },
                                    body: {
                                        let mut b = vec![ProcStmt::WaitEvent { sens, line }];
                                        b.extend(body);
                                        b
                                    },
                                    line,
                                }],
                                line,
                            });
                        } else if comb_sens && !is_ff {
                            if sens.is_empty() && !stmt_list_has_timing(&body) {
                                // `always @*` / `always @(*)` evaluates at t=0 (`run_at_t0: true`).
                                ctx.processes.push(ProcProcess::AlwaysComb {
                                    body,
                                    line,
                                    run_at_t0: true,
                                });
                            } else {
                                // An explicit sensitivity list: the block
                                // waits for an input change, so it must not
                                // run unconditionally at time zero.
                                let wait_body = if sens.is_empty() {
                                    body
                                } else {
                                    let mut b = vec![ProcStmt::WaitEvent { sens, line }];
                                    b.extend(body);
                                    b
                                };
                                ctx.processes.push(ProcProcess::Initial {
                                    body: vec![ProcStmt::WhileWait {
                                        cond: ProcExpr::Literal {
                                            aval: 1,
                                            bval: 0,
                                            width: 32,
                                            is_unsized_fill: false,
                                            is_signed: false,
                                        },
                                        body: wait_body,
                                        line,
                                    }],
                                    line,
                                });
                            }
                        } else if !is_ff && !sens.is_empty() && stmt_list_has_timing(&body) {
                            let mut wait_body = vec![ProcStmt::WaitEvent { sens, line }];
                            wait_body.extend(body);
                            ctx.processes.push(ProcProcess::Initial {
                                body: vec![ProcStmt::WhileWait {
                                    cond: ProcExpr::Literal {
                                        aval: 1,
                                        bval: 0,
                                        width: 32,
                                        is_unsized_fill: false,
                                        is_signed: false,
                                    },
                                    body: wait_body,
                                    line,
                                }],
                                line,
                            });
                        } else {
                            ctx.processes.push(ProcProcess::AlwaysFf {
                                sensitivity: sens,
                                body,
                                line,
                            });
                        }
                    } else {
                        let body = self.parse_stmt_or_block()?;
                        if is_ff {
                            return Err(format!(
                                "Line {line}: always_ff requires an event sensitivity list"
                            ));
                        }
                        if stmt_list_has_timing(&body) {
                            ctx.processes.push(ProcProcess::Initial {
                                body: vec![ProcStmt::WhileWait {
                                    cond: ProcExpr::Literal {
                                        aval: 1,
                                        bval: 0,
                                        width: 32,
                                        is_unsized_fill: false,
                                        is_signed: false,
                                    },
                                    body,
                                    line,
                                }],
                                line,
                            });
                        } else {
                            ctx.processes.push(ProcProcess::AlwaysComb {
                                body,
                                line,
                                run_at_t0: true,
                            });
                        }
                    }
                }
                TokKind::Ident(kw) if kw == "initial" => {
                    let line = tok.line;
                    self.pos += 1;
                    let body = self.parse_stmt_or_block()?;
                    ctx.processes.push(ProcProcess::Initial { body, line });
                }
                TokKind::Ident(kw) if kw == "final" => {
                    let line = tok.line;
                    self.pos += 1;
                    let body = self.parse_stmt_or_block()?;
                    if stmt_list_has_nba(&body) {
                        return Err(format!(
                            "Line {line}: non-blocking assignments are not allowed inside final blocks"
                        ));
                    }
                    ctx.processes.push(ProcProcess::Final { body, line });
                }
                TokKind::Ident(kw) if kw == "property" => {
                    while let Some(t) = self.next() {
                        if matches!(t.kind, TokKind::Ident(s) if s == "endproperty") {
                            break;
                        }
                    }
                }
                TokKind::Ident(kw) if matches!(kw.as_str(), "specify" | "table" | "covergroup" | "clocking") => {
                    let end_kw = match kw.as_str() {
                        "specify" => "endspecify",
                        "table" => "endtable",
                        "covergroup" => "endgroup",
                        _ => "endclocking",
                    };
                    self.pos += 1;
                    while let Some(t) = self.next() {
                        if matches!(t.kind, TokKind::Ident(s) if s == end_kw) {
                            break;
                        }
                    }
                }
                TokKind::Ident(lbl)
                    if matches!(self.peek_n(1).map(|t| &t.kind), Some(TokKind::Sym(s)) if s == ":")
                        && matches!(self.peek_n(2).map(|t| &t.kind), Some(TokKind::Ident(k)) if k == "assert" || k == "cover") =>
                {
                    let label = lbl.clone();
                    let line = tok.line;
                    self.pos += 2; // label :
                    let mut expr_parts = Vec::new();
                    while let Some(t) = self.next() {
                        if matches!(&t.kind, TokKind::Sym(s) if s == ";") {
                            break;
                        }
                        expr_parts.push(match t.kind {
                            TokKind::Ident(s) | TokKind::Number(s) | TokKind::Sym(s) => s,
                            TokKind::SysIdent(s) | TokKind::Str(s) => s,
                        });
                    }
                    ctx.sva_assertions.push(SvaDirectiveInfo {
                        label,
                        expression: expr_parts.join(" "),
                        line,
                    });
                }
                TokKind::Ident(mod_ty)
                    if !matches!(
                        mod_ty.as_str(),
                        "begin"
                            | "end"
                            | "case"
                            | "casez"
                            | "casex"
                            | "endcase"
                            | "if"
                            | "else"
                            | "for"
                            | "while"
                            | "repeat"
                            | "function"
                            | "endfunction"
                            | "task"
                            | "endtask"
                            | "module"
                            | "endmodule"
                            | "specify"
                            | "endspecify"
                    ) =>
                {
                    let insts = self.try_parse_instantiations();
                    if !insts.is_empty() {
                        ctx.instances.extend(insts);
                    } else {
                        self.pos += 1;
                    }
                }
                _ => {
                    self.pos += 1;
                }
            }
        }
        if let Some(err) = self.pending_error.take() {
            return Err(err);
        }
        let str_sigs: HashSet<&str> = ctx
            .signals
            .iter()
            .filter(|s| s.type_name == "string")
            .map(|s| s.name.as_str())
            .collect();
        let int_sigs: HashSet<&str> = ctx
            .signals
            .iter()
            .filter(|s| s.type_name != "string")
            .map(|s| s.name.as_str())
            .collect();
        if !str_sigs.is_empty() {
            for proc_item in &ctx.processes {
                match proc_item {
                    ProcProcess::ContinuousAssign { target, expr, .. } => {
                        check_assign_legality(target, expr, &str_sigs, &int_sigs)?;
                    }
                    ProcProcess::Initial { body, .. }
                    | ProcProcess::AlwaysComb { body, .. }
                    | ProcProcess::AlwaysFf { body, .. }
                    | ProcProcess::AlwaysPeriodic { body, .. }
                    | ProcProcess::Final { body, .. }
                    | ProcProcess::VarInit { body, .. } => {
                        check_stmts_legality(body, &str_sigs, &int_sigs)?;
                    }
                }
            }
        }
        Ok(())
    }

    fn parse_body_port_decl(&mut self, ctx: &mut ModuleBodyCtx) {
        let mut is_in = false;
        let mut is_out = false;
        if self.eat_kw("input") {
            is_in = true;
        } else if self.eat_kw("output") {
            is_out = true;
        } else if self.eat_kw("inout") {
            is_in = true;
            is_out = true;
        }
        let mut is_signed = false;
        let mut is_two_state = false;
        let mut type_kw = "logic".to_string();
        let mut has_range = false;
        let mut width = 1u32;
        while let Some(t) = self.peek().cloned() {
            match &t.kind {
                TokKind::Ident(s) if matches!(s.as_str(), "wire" | "reg" | "logic" | "var" | "bit") => {
                    if s == "bit" {
                        is_two_state = true;
                        type_kw = s.clone();
                    } else if s != "wire" && s != "var" {
                        is_two_state = false;
                        type_kw = s.clone();
                    }
                    self.pos += 1;
                }
                TokKind::Ident(s) if matches!(s.as_str(), "real" | "realtime" | "shortreal") => {
                    type_kw = s.clone();
                    width = 64;
                    is_signed = true;
                    is_two_state = true;
                    has_range = true;
                    self.pos += 1;
                }
                TokKind::Ident(s) if integral_type_properties(s).0 != 0 => {
                    type_kw = s.clone();
                    (width, is_signed) = integral_type_properties(s);
                    is_two_state = matches!(s.as_str(), "byte" | "shortint" | "int" | "longint");
                    has_range = true;
                    self.pos += 1;
                }
                TokKind::Ident(s) if self.enums.contains_key(s) => {
                    if let Some(en) = self.enums.get(s).cloned() {
                        type_kw = s.clone();
                        width = en.width;
                        is_signed = en.is_signed;
                        is_two_state = en.is_two_state;
                        has_range = true;
                    }
                    self.pos += 1;
                }
                TokKind::Ident(s) if s == "signed" => {
                    is_signed = true;
                    self.pos += 1;
                }
                TokKind::Ident(s) if s == "unsigned" => {
                    is_signed = false;
                    self.pos += 1;
                }
                _ => break,
            }
        }
        if self.is_sym("[") {
            width = self.parse_range_width();
            has_range = true;
        }
        loop {
            if let Ok(name) = self.expect_ident() {
                if self.is_sym("[") {
                    self.skip_brackets();
                }
                Self::upsert_signal(
                    &mut ctx.signals,
                    &mut self.known_signals,
                    SignalDecl {
                        name: name.clone(),
                        width,
                        is_input: is_in,
                        is_output: is_out,
                        type_name: if width > 1 {
                            format!("{type_kw} [{}:0]", width - 1)
                        } else {
                            type_kw.clone()
                        },
                        is_signed,
                        is_two_state,
                        default_expr: None,
                    },
                    has_range,
                );
                if self.eat_sym("=") {
                    if let Ok(expr) = self.parse_expr() {
                        let decl_line = self.cur_line();
                        if !is_in && is_out {
                            ctx.processes.push(ProcProcess::VarInit {
                                body: vec![ProcStmt::BlockingAssign {
                                    target: AssignTarget::Signal(name),
                                    expr,
                                    line: decl_line,
                                }],
                                line: decl_line,
                            });
                        }
                    }
                }
            } else {
                break;
            }
            if !self.eat_sym(",") {
                break;
            }
        }
        let _ = self.eat_sym(";");
    }

    fn upsert_signal(
        signals: &mut Vec<SignalDecl>,
        known_signals: &mut HashSet<String>,
        sig: SignalDecl,
        explicit_range: bool,
    ) {
        known_signals.insert(sig.name.clone());
        if let Some(existing) = signals.iter_mut().find(|s| s.name == sig.name) {
            existing.is_input |= sig.is_input;
            existing.is_output |= sig.is_output;
            existing.is_signed |= sig.is_signed;
            if explicit_range || (existing.width == 1 && sig.width > 1) {
                existing.width = sig.width;
                existing.type_name = sig.type_name;
            }
        } else {
            signals.push(sig);
        }
    }

    fn capture_gen_item_tokens(&mut self) -> (Option<String>, Vec<Tok>) {
        if self.eat_kw("begin") {
            let lbl = if self.eat_sym(":") {
                self.expect_ident().ok()
            } else {
                None
            };
            let mut toks = Vec::new();
            let mut depth = 1usize;
            while let Some(t) = self.next() {
                match &t.kind {
                    TokKind::Ident(s) if s == "begin" => {
                        depth += 1;
                        toks.push(t);
                    }
                    TokKind::Ident(s) if s == "end" => {
                        depth -= 1;
                        if depth == 0 {
                            break;
                        }
                        toks.push(t);
                    }
                    _ => toks.push(t),
                }
            }
            return (lbl, toks);
        }
        let mut toks = Vec::new();
        let mut paren_depth = 0usize;
        let mut brace_depth = 0usize;
        while let Some(t) = self.next() {
            match &t.kind {
                TokKind::Sym(s) if s == "(" || s == "[" => paren_depth += 1,
                TokKind::Sym(s) if s == ")" || s == "]" => {
                    paren_depth = paren_depth.saturating_sub(1);
                }
                TokKind::Ident(s) if s == "begin" => brace_depth += 1,
                TokKind::Ident(s) if s == "end" => {
                    toks.push(t);
                    if brace_depth > 0 {
                        brace_depth -= 1;
                        if brace_depth == 0 {
                            break;
                        }
                    } else {
                        break;
                    }
                    continue;
                }
                TokKind::Sym(s) if s == ";" && paren_depth == 0 && brace_depth == 0 => {
                    toks.push(t);
                    break;
                }
                _ => {}
            }
            toks.push(t);
        }
        (None, toks)
    }

    fn parse_token_slice_in_body(&mut self, sub_toks: Vec<Tok>, ctx: &mut ModuleBodyCtx) -> Result<(), String> {
        let saved_toks = std::mem::replace(&mut self.toks, sub_toks);
        let saved_pos = self.pos;
        self.pos = 0;
        let res = self.parse_module_body(ctx, false);
        self.toks = saved_toks;
        self.pos = saved_pos;
        res
    }

    fn unroll_generate_for(&mut self, ctx: &mut ModuleBodyCtx) -> Result<(), String> {
        self.pos += 1; // for
        let _ = self.eat_sym("(");
        let _ = self.eat_kw("genvar");
        let _ = self.eat_kw("int");
        let _ = self.eat_kw("integer");
        let var_name = self.expect_ident()?;
        let _ = self.eat_sym("=");
        let start_e = self.parse_expr()?;
        let start_val = self.eval_const_expr(&start_e).unwrap_or(0);
        let _ = self.eat_sym(";");
        let cond_start = self.pos;
        while let Some(t) = self.peek() {
            if matches!(&t.kind, TokKind::Sym(s) if s == ";") {
                break;
            }
            self.pos += 1;
        }
        let cond_toks = self.toks[cond_start..self.pos].to_vec();
        let _ = self.eat_sym(";");
        let step_start = self.pos;
        let mut pdepth = 0usize;
        while let Some(t) = self.peek() {
            match &t.kind {
                TokKind::Sym(s) if s == "(" => pdepth += 1,
                TokKind::Sym(s) if s == ")" => {
                    if pdepth == 0 {
                        break;
                    }
                    pdepth -= 1;
                }
                _ => {}
            }
            self.pos += 1;
        }
        let step_toks = self.toks[step_start..self.pos].to_vec();
        let _ = self.eat_sym(")");
        let (lbl, body_toks) = self.capture_gen_item_tokens();

        let local_names = collect_local_gen_names(&body_toks);
        let uid_base = self.gen_uid;
        self.gen_uid += 1;
        let prefix_tag = lbl.unwrap_or_else(|| format!("gen{uid_base}"));

        let saved_const = self.constants.get(&var_name).copied();
        let mut cur = start_val;
        for iter in 0..4096usize {
            self.constants.insert(var_name.clone(), cur);
            if !self.eval_tok_cond(&cond_toks) {
                break;
            }
            let iter_prefix = format!("{prefix_tag}_{iter}__");
            let mut inst_toks = Vec::with_capacity(body_toks.len());
            for (ti, t) in body_toks.iter().enumerate() {
                let prev_is_dot = ti > 0
                    && matches!(&body_toks[ti - 1].kind, TokKind::Sym(s) if s == ".");
                match &t.kind {
                    TokKind::Ident(s) if s == &var_name && !prev_is_dot => {
                        inst_toks.push(Tok {
                            kind: TokKind::Number(cur.to_string()),
                            line: t.line,
                        });
                    }
                    TokKind::Ident(s) if !prev_is_dot && local_names.contains(s) => {
                        inst_toks.push(Tok {
                            kind: TokKind::Ident(format!("{iter_prefix}{s}")),
                            line: t.line,
                        });
                    }
                    _ => inst_toks.push(t.clone()),
                }
            }
            self.parse_token_slice_in_body(inst_toks, ctx)?;
            cur = self.eval_tok_step(&step_toks, &var_name, cur);
        }
        if let Some(old) = saved_const {
            self.constants.insert(var_name, old);
        } else {
            self.constants.remove(&var_name);
        }
        if let Some(err) = self.pending_error.take() {
            return Err(err);
        }
        let str_sigs: HashSet<&str> = ctx
            .signals
            .iter()
            .filter(|s| s.type_name == "string")
            .map(|s| s.name.as_str())
            .collect();
        let int_sigs: HashSet<&str> = ctx
            .signals
            .iter()
            .filter(|s| s.type_name != "string")
            .map(|s| s.name.as_str())
            .collect();
        if !str_sigs.is_empty() {
            for proc_item in &ctx.processes {
                match proc_item {
                    ProcProcess::ContinuousAssign { target, expr, .. } => {
                        check_assign_legality(target, expr, &str_sigs, &int_sigs)?;
                    }
                    ProcProcess::Initial { body, .. }
                    | ProcProcess::AlwaysComb { body, .. }
                    | ProcProcess::AlwaysFf { body, .. }
                    | ProcProcess::AlwaysPeriodic { body, .. }
                    | ProcProcess::Final { body, .. }
                    | ProcProcess::VarInit { body, .. } => {
                        check_stmts_legality(body, &str_sigs, &int_sigs)?;
                    }
                }
            }
        }
        Ok(())
    }

    fn unroll_generate_if(&mut self, ctx: &mut ModuleBodyCtx) -> Result<(), String> {
        self.pos += 1; // if
        let _ = self.eat_sym("(");
        let cond_expr = self.parse_expr()?;
        let _ = self.eat_sym(")");
        let cond_true = self.eval_const_expr(&cond_expr).unwrap_or(0) != 0;
        let (_then_lbl, then_toks) = self.capture_gen_item_tokens();
        let else_toks = if self.eat_kw("else") {
            let (_else_lbl, et) = self.capture_gen_item_tokens();
            Some(et)
        } else {
            None
        };
        if cond_true {
            self.parse_token_slice_in_body(then_toks, ctx)?;
        } else if let Some(et) = else_toks {
            self.parse_token_slice_in_body(et, ctx)?;
        }
        if let Some(err) = self.pending_error.take() {
            return Err(err);
        }
        let str_sigs: HashSet<&str> = ctx
            .signals
            .iter()
            .filter(|s| s.type_name == "string")
            .map(|s| s.name.as_str())
            .collect();
        let int_sigs: HashSet<&str> = ctx
            .signals
            .iter()
            .filter(|s| s.type_name != "string")
            .map(|s| s.name.as_str())
            .collect();
        if !str_sigs.is_empty() {
            for proc_item in &ctx.processes {
                match proc_item {
                    ProcProcess::ContinuousAssign { target, expr, .. } => {
                        check_assign_legality(target, expr, &str_sigs, &int_sigs)?;
                    }
                    ProcProcess::Initial { body, .. }
                    | ProcProcess::AlwaysComb { body, .. }
                    | ProcProcess::AlwaysFf { body, .. }
                    | ProcProcess::AlwaysPeriodic { body, .. }
                    | ProcProcess::Final { body, .. }
                    | ProcProcess::VarInit { body, .. } => {
                        check_stmts_legality(body, &str_sigs, &int_sigs)?;
                    }
                }
            }
        }
        Ok(())
    }

    fn unroll_generate_case(&mut self, ctx: &mut ModuleBodyCtx) -> Result<(), String> {
        self.pos += 1; // case
        let _ = self.eat_sym("(");
        let sel_expr = self.parse_expr()?;
        let _ = self.eat_sym(")");
        let sel_val = self.eval_const_expr(&sel_expr);
        let mut matched_toks: Option<Vec<Tok>> = None;
        let mut default_toks: Option<Vec<Tok>> = None;
        while let Some(_) = self.peek() {
            if self.eat_kw("endcase") {
                break;
            }
            if self.eat_kw("default") {
                let _ = self.eat_sym(":");
                let (_l, btoks) = self.capture_gen_item_tokens();
                default_toks = Some(btoks);
            } else {
                let mut item_vals = Vec::new();
                loop {
                    if let Ok(ie) = self.parse_expr() {
                        item_vals.push(self.eval_const_expr(&ie));
                    }
                    if !self.eat_sym(",") {
                        break;
                    }
                }
                let _ = self.eat_sym(":");
                let (_l, btoks) = self.capture_gen_item_tokens();
                if matched_toks.is_none()
                    && sel_val.is_some()
                    && item_vals.iter().any(|v| *v == sel_val)
                {
                    matched_toks = Some(btoks);
                }
            }
        }
        if let Some(chosen) = matched_toks.or(default_toks) {
            self.parse_token_slice_in_body(chosen, ctx)?;
        }
        if let Some(err) = self.pending_error.take() {
            return Err(err);
        }
        let str_sigs: HashSet<&str> = ctx
            .signals
            .iter()
            .filter(|s| s.type_name == "string")
            .map(|s| s.name.as_str())
            .collect();
        let int_sigs: HashSet<&str> = ctx
            .signals
            .iter()
            .filter(|s| s.type_name != "string")
            .map(|s| s.name.as_str())
            .collect();
        if !str_sigs.is_empty() {
            for proc_item in &ctx.processes {
                match proc_item {
                    ProcProcess::ContinuousAssign { target, expr, .. } => {
                        check_assign_legality(target, expr, &str_sigs, &int_sigs)?;
                    }
                    ProcProcess::Initial { body, .. }
                    | ProcProcess::AlwaysComb { body, .. }
                    | ProcProcess::AlwaysFf { body, .. }
                    | ProcProcess::AlwaysPeriodic { body, .. }
                    | ProcProcess::Final { body, .. }
                    | ProcProcess::VarInit { body, .. } => {
                        check_stmts_legality(body, &str_sigs, &int_sigs)?;
                    }
                }
            }
        }
        Ok(())
    }

    fn eval_tok_cond(&mut self, cond_toks: &[Tok]) -> bool {
        if cond_toks.is_empty() {
            return false;
        }
        let saved_toks = std::mem::replace(&mut self.toks, cond_toks.to_vec());
        let saved_pos = self.pos;
        self.pos = 0;
        let res = self
            .parse_expr()
            .ok()
            .and_then(|e| self.eval_const_expr(&e))
            .map(|v| v != 0)
            .unwrap_or(false);
        self.toks = saved_toks;
        self.pos = saved_pos;
        res
    }

    fn eval_tok_step(&mut self, step_toks: &[Tok], var_name: &str, cur: i64) -> i64 {
        let saved_toks = std::mem::replace(&mut self.toks, step_toks.to_vec());
        let saved_pos = self.pos;
        self.pos = 0;
        let next_val = (|| -> Option<i64> {
            if self.eat_sym("++") {
                let ident = self.expect_ident().ok()?;
                return (ident == var_name).then_some(cur + 1);
            }
            if self.eat_sym("--") {
                let ident = self.expect_ident().ok()?;
                return (ident == var_name).then_some(cur - 1);
            }
            let ident = self.expect_ident().ok()?;
            if ident != var_name {
                return None;
            }
            if self.eat_sym("++") {
                return Some(cur + 1);
            }
            if self.eat_sym("--") {
                return Some(cur - 1);
            }
            if self.eat_sym("+=") {
                let e = self.parse_expr().ok()?;
                return Some(cur + self.eval_const_expr(&e)?);
            }
            if self.eat_sym("-=") {
                let e = self.parse_expr().ok()?;
                return Some(cur - self.eval_const_expr(&e)?);
            }
            if self.eat_sym("=") {
                let e = self.parse_expr().ok()?;
                return self.eval_const_expr(&e);
            }
            None
        })();
        self.toks = saved_toks;
        self.pos = saved_pos;
        next_val.unwrap_or(cur + 1)
    }

    fn parse_class_decl(&mut self) -> Option<ClassDef> {
        let _ = self.eat_kw("virtual");
        if !self.eat_kw("class") {
            return None;
        }
        let Ok(name) = self.expect_ident() else {
            while let Some(t) = self.next() {
                if matches!(&t.kind, TokKind::Ident(s) if s == "endclass") {
                    break;
                }
            }
            return None;
        };
        let mut base_class = None;
        let mut base_new_args = Vec::new();
        if self.eat_kw("extends") {
            if let Ok(bname) = self.expect_ident() {
                base_class = Some(bname);
                if self.eat_sym("(") {
                    while let Some(_) = self.peek() {
                        if self.eat_sym(")") {
                            break;
                        }
                        if let Ok(e) = self.parse_expr() {
                            base_new_args.push(e);
                        } else {
                            self.pos += 1;
                        }
                        let _ = self.eat_sym(",");
                    }
                }
            }
        }
        let _ = self.eat_sym(";");

        let saved_signals = self.known_signals.clone();
        let saved_arrays = self.known_arrays.clone();
        let saved_array_dims = self.array_dims.clone();
        let saved_class_vars = self.class_vars.clone();
        let saved_local_strings = std::mem::take(&mut self.local_strings);

        // Seed inherited fields into parser scope so derived methods resolve them.
        let mut chain = Vec::new();
        let mut cur_base = base_class.clone();
        while let Some(bn) = cur_base {
            if let Some(bd) = self.classes.get(&bn).cloned() {
                chain.push(bd.clone());
                cur_base = bd.base_class;
            } else {
                break;
            }
        }
        for bd in chain.iter().rev() {
            for f in &bd.fields {
                self.known_signals.insert(f.name.clone());
                if let Some(ref ct) = f.class_type {
                    self.class_vars.insert(f.name.clone(), ct.clone());
                }
                if let Some((lo1, d1, lo2, d2)) = f.array_dims {
                    self.known_arrays.insert(f.name.clone());
                    self.array_dims.insert(f.name.clone(), (lo1, d1, lo2, d2, false));
                }
            }
        }

        let mut fields = Vec::new();
        let mut methods = BTreeMap::new();
        while let Some(_) = self.peek() {
            if self.eat_kw("endclass") {
                if self.eat_sym(":") {
                    let _ = self.next();
                }
                break;
            }
            let mut is_static = false;
            while self.is_kw("local")
                || self.is_kw("protected")
                || self.is_kw("public")
                || self.is_kw("virtual")
                || self.is_kw("extern")
                || self.is_kw("rand")
                || self.is_kw("randc")
                || self.is_kw("const")
                || self.is_kw("static")
            {
                if self.is_kw("static") {
                    is_static = true;
                }
                self.pos += 1;
            }
            if self.is_kw("function") || self.is_kw("task") {
                let is_fn = self.is_kw("function");
                if let Ok(Some(cd)) = self.parse_callable_decl(is_fn) {
                    methods.insert(cd.name.clone(), cd);
                }
                continue;
            }
            if self.is_kw("parameter") || self.is_kw("localparam") {
                let mut dummy = BTreeMap::new();
                self.parse_param_decl(&mut dummy, None);
                continue;
            }
            if self.is_kw("typedef") {
                self.parse_typedef_enum();
                continue;
            }
            let Some(Tok {
                kind: TokKind::Ident(ty),
                ..
            }) = self.peek().cloned()
            else {
                self.pos += 1;
                continue;
            };
            let is_builtin = matches!(
                ty.as_str(),
                "logic" | "reg" | "wire" | "bit" | "int" | "integer" | "byte" | "shortint"
                    | "longint" | "time" | "real" | "realtime" | "string"
            );
            let is_enum = self.enums.contains_key(&ty);
            let is_cls = ty == name || self.classes.contains_key(&ty);
            if !(is_builtin || is_enum || is_cls) {
                self.pos += 1;
                continue;
            }
            self.pos += 1;
            let (def_w, def_s) = integral_type_properties(&ty);
            let mut is_signed = def_s;
            let mut is_two_state = is_cls
                || matches!(ty.as_str(), "bit" | "byte" | "shortint" | "int" | "longint")
                || self.enums.get(&ty).map(|e| e.is_two_state).unwrap_or(false);
            let is_string = ty == "string";
            let class_type = if is_cls { Some(ty.clone()) } else { None };
            while self.is_kw("signed") || self.is_kw("unsigned") {
                is_signed = self.is_kw("signed");
                self.pos += 1;
            }
            let width = if is_cls {
                64
            } else if is_string {
                8
            } else if let Some(ed) = self.enums.get(&ty) {
                is_signed = ed.is_signed;
                ed.width
            } else if def_w != 0 {
                while self.is_sym("[") {
                    self.parse_range_width();
                }
                def_w
            } else if self.is_sym("[") {
                self.parse_range_width()
            } else {
                1
            };
            if ty == "real" || ty == "realtime" {
                is_two_state = true;
            }
            loop {
                let Ok(fname) = self.expect_ident() else {
                    break;
                };
                let array_dims = if self.is_sym("[") {
                    let (lo1, d1) = self.parse_array_dim();
                    let (lo2, d2) = if self.is_sym("[") {
                        self.parse_array_dim()
                    } else {
                        (0, 0)
                    };
                    while self.is_sym("[") {
                        self.skip_brackets();
                    }
                    self.known_arrays.insert(fname.clone());
                    self.array_dims
                        .insert(fname.clone(), (lo1, d1, lo2, d2, d1 == 0));
                    Some((lo1, d1, lo2, d2))
                } else {
                    None
                };
                let init_expr = if self.eat_sym("=") {
                    self.parse_expr().ok()
                } else {
                    None
                };
                self.known_signals.insert(fname.clone());
                if let Some(ref ct) = class_type {
                    self.class_vars.insert(fname.clone(), ct.clone());
                }
                fields.push(ClassFieldDecl {
                    name: fname,
                    width,
                    is_signed,
                    is_two_state,
                    is_string,
                    is_real: ty == "real" || ty == "realtime",
                    is_static,
                    class_type: class_type.clone(),
                    init_expr,
                    array_dims,
                });
                if !self.eat_sym(",") {
                    break;
                }
            }
            let _ = self.eat_sym(";");
        }

        self.known_signals = saved_signals;
        self.known_arrays = saved_arrays;
        self.array_dims = saved_array_dims;
        self.class_vars = saved_class_vars;
        self.local_strings = saved_local_strings;

        Some(ClassDef {
            name,
            base_class,
            base_new_args,
            fields,
            methods,
        })
    }

    fn parse_callable_decl(&mut self, is_function: bool) -> Result<Option<CallableDecl>, String> {
        let end_kw = if is_function { "endfunction" } else { "endtask" };
        self.pos += 1; // function / task
        let _ = self.eat_kw("automatic");
        let _ = self.eat_kw("static");

        let mut return_width = 32u32;
        let mut return_is_real = false;
        let mut return_is_signed = false;
        let mut return_is_two_state = false;
        let mut return_is_darray = false;
        let mut return_is_void = false;
        if is_function {
            if self.is_kw("new") {
                return_width = 64;
                return_is_two_state = true;
            } else if self.eat_kw("void") {
                return_width = 1;
                return_is_void = true;
            } else {
                while self.is_kw("logic")
                    || self.is_kw("reg")
                    || self.is_kw("bit")
                    || self.is_kw("int")
                    || self.is_kw("integer")
                    || self.is_kw("byte")
                    || self.is_kw("shortint")
                    || self.is_kw("longint")
                    || self.is_kw("real")
                    || self.is_kw("realtime")
                    || self.is_kw("shortreal")
                    || self.is_kw("time")
                    || self.is_kw("string")
                    || self.is_kw("signed")
                    || self.is_kw("unsigned")
                {
                    if self.is_kw("logic") || self.is_kw("reg") {
                        return_width = 1;
                        return_is_two_state = false;
                    } else if self.is_kw("bit") {
                        return_width = 1;
                        return_is_two_state = true;
                    } else if self.is_kw("byte") {
                        return_width = 8;
                        return_is_signed = true;
                        return_is_two_state = true;
                    } else if self.is_kw("shortint") {
                        return_width = 16;
                        return_is_signed = true;
                        return_is_two_state = true;
                    } else if self.is_kw("int") {
                        return_width = 32;
                        return_is_signed = true;
                        return_is_two_state = true;
                    } else if self.is_kw("integer") {
                        return_width = 32;
                        return_is_signed = true;
                        return_is_two_state = false;
                    } else if self.is_kw("longint") {
                        return_width = 64;
                        return_is_signed = true;
                        return_is_two_state = true;
                    } else if self.is_kw("real") || self.is_kw("realtime") || self.is_kw("shortreal") {
                        return_width = 64;
                        return_is_real = true;
                        return_is_signed = true;
                        return_is_two_state = true;
                    } else if self.is_kw("string") {
                        return_width = 8;
                    } else if self.is_kw("signed") {
                        return_is_signed = true;
                    } else if self.is_kw("unsigned") {
                        return_is_signed = false;
                    }
                    self.pos += 1;
                }
                if self.is_sym("[") {
                    return_width = self.parse_range_width();
                }
                // `function my_enum_t f(...)` or `function class_t f(...)` — a typedef/class return type.
                if let Some(Tok {
                    kind: TokKind::Ident(tn),
                    ..
                }) = self.peek().cloned()
                {
                    if let Some(&td) = self.array_typedefs.get(&tn) {
                        return_width = td.0;
                        return_is_signed = td.1;
                        return_is_two_state = td.2;
                        return_is_real = td.3;
                        return_is_darray = true;
                        self.pos += 1;
                    } else if let Some(ed) = self.enums.get(&tn) {
                        return_width = ed.width;
                        return_is_signed = ed.is_signed;
                        return_is_two_state = ed.is_two_state;
                        self.pos += 1;
                        if self.is_sym("[") {
                            return_width = self.parse_range_width();
                        }
                    } else if self.classes.contains_key(&tn)
                        && matches!(self.peek_n(1).map(|t| &t.kind), Some(TokKind::Ident(_)))
                    {
                        return_width = 64;
                        return_is_two_state = true;
                        self.pos += 1;
                    }
                }
            }
        }
        let Ok(name) = self.expect_ident() else {
            while let Some(t) = self.next() {
                if matches!(&t.kind, TokKind::Ident(s) if s == end_kw) {
                    break;
                }
            }
            return Ok(None);
        };

        let mut args = Vec::new();
        if self.eat_sym("(") {
            let mut cur_out = false;
            let mut cur_width = 1u32;
            let mut cur_is_string = false;
            let mut cur_is_real = false;
            let mut cur_is_signed = false;
            let mut cur_is_two_state = false;
            let mut cur_class_type: Option<String> = None;
            let mut cur_is_darray = false;
            while let Some(_) = self.peek() {
                if self.eat_sym(")") {
                    break;
                }
                if self.eat_kw("input") {
                    cur_out = false;
                    cur_width = 1;
                    cur_is_string = false;
                    cur_is_real = false;
                    cur_is_signed = false;
                    cur_is_two_state = false;
                    cur_class_type = None;
                    cur_is_darray = false;
                } else if self.eat_kw("output") {
                    cur_out = true;
                    cur_width = 1;
                    cur_is_string = false;
                    cur_is_real = false;
                    cur_is_signed = false;
                    cur_is_two_state = false;
                    cur_class_type = None;
                    cur_is_darray = false;
                } else if self.eat_kw("inout") || self.eat_kw("ref") {
                    cur_out = true;
                    cur_width = 1;
                    cur_is_string = false;
                    cur_is_real = false;
                    cur_is_signed = false;
                    cur_is_two_state = false;
                    cur_class_type = None;
                    cur_is_darray = false;
                }
                while self.is_kw("logic")
                    || self.is_kw("reg")
                    || self.is_kw("wire")
                    || self.is_kw("bit")
                    || self.is_kw("int")
                    || self.is_kw("integer")
                    || self.is_kw("byte")
                    || self.is_kw("shortint")
                    || self.is_kw("longint")
                    || self.is_kw("real")
                    || self.is_kw("realtime")
                    || self.is_kw("shortreal")
                    || self.is_kw("time")
                    || self.is_kw("string")
                    || self.is_kw("signed")
                    || self.is_kw("unsigned")
                {
                    if self.is_kw("logic") || self.is_kw("reg") || self.is_kw("wire") {
                        cur_width = 1;
                        cur_is_string = false;
                        cur_is_real = false;
                        cur_is_two_state = false;
                        cur_class_type = None;
                        cur_is_darray = false;
                    } else if self.is_kw("bit") {
                        cur_width = 1;
                        cur_is_string = false;
                        cur_is_real = false;
                        cur_is_two_state = true;
                        cur_class_type = None;
                        cur_is_darray = false;
                    } else if self.is_kw("byte") {
                        cur_width = 8;
                        cur_is_string = false;
                        cur_is_real = false;
                        cur_is_signed = true;
                        cur_is_two_state = true;
                        cur_class_type = None;
                        cur_is_darray = false;
                    } else if self.is_kw("shortint") {
                        cur_width = 16;
                        cur_is_string = false;
                        cur_is_real = false;
                        cur_is_signed = true;
                        cur_is_two_state = true;
                        cur_class_type = None;
                        cur_is_darray = false;
                    } else if self.is_kw("int") {
                        cur_width = 32;
                        cur_is_string = false;
                        cur_is_real = false;
                        cur_is_signed = true;
                        cur_is_two_state = true;
                        cur_class_type = None;
                        cur_is_darray = false;
                    } else if self.is_kw("integer") {
                        cur_width = 32;
                        cur_is_string = false;
                        cur_is_real = false;
                        cur_is_signed = true;
                        cur_is_two_state = false;
                        cur_class_type = None;
                        cur_is_darray = false;
                    } else if self.is_kw("longint") {
                        cur_width = 64;
                        cur_is_string = false;
                        cur_is_real = false;
                        cur_is_signed = true;
                        cur_is_two_state = true;
                        cur_class_type = None;
                        cur_is_darray = false;
                    } else if self.is_kw("real") || self.is_kw("realtime") || self.is_kw("shortreal") {
                        cur_width = 64;
                        cur_is_string = false;
                        cur_is_real = true;
                        cur_is_signed = true;
                        cur_is_two_state = true;
                        cur_class_type = None;
                        cur_is_darray = false;
                    } else if self.is_kw("time") {
                        cur_width = 64;
                        cur_is_string = false;
                        cur_is_real = false;
                        cur_is_signed = false;
                        cur_is_two_state = false;
                        cur_class_type = None;
                        cur_is_darray = false;
                    } else if self.is_kw("string") {
                        cur_width = 8;
                        cur_is_string = true;
                        cur_is_real = false;
                        cur_is_signed = false;
                        cur_is_two_state = false;
                        cur_class_type = None;
                        cur_is_darray = false;
                    } else if self.is_kw("signed") {
                        cur_is_signed = true;
                    } else if self.is_kw("unsigned") {
                        cur_is_signed = false;
                    }
                    self.pos += 1;
                }
                // A typedef'd or class argument type (`input my_enum_t e`, `foo_t obj`).
                if let Some(Tok {
                    kind: TokKind::Ident(tn),
                    ..
                }) = self.peek().cloned()
                {
                    if let Some(&td) = self.array_typedefs.get(&tn) {
                        cur_width = td.0;
                        cur_is_string = td.4;
                        cur_is_real = td.3;
                        cur_is_signed = td.1;
                        cur_is_two_state = td.2;
                        cur_class_type = None;
                        cur_is_darray = true;
                        self.pos += 1;
                    } else if let Some(ed) = self.enums.get(&tn) {
                        cur_width = ed.width;
                        cur_is_string = false;
                        cur_is_real = false;
                        cur_is_signed = ed.is_signed;
                        cur_is_two_state = ed.is_two_state;
                        cur_class_type = None;
                        cur_is_darray = false;
                        self.pos += 1;
                    } else if self.classes.contains_key(&tn) {
                        cur_width = 64;
                        cur_is_string = false;
                        cur_is_real = false;
                        cur_is_signed = false;
                        cur_is_two_state = true;
                        cur_class_type = Some(tn);
                        cur_is_darray = false;
                        self.pos += 1;
                    }
                }
                if self.is_sym("[") {
                    cur_width = self.parse_range_width();
                }
                if let Ok(aname) = self.expect_ident() {
                    let mut is_array = cur_is_darray;
                    let mut is_darray = cur_is_darray;
                    if self.is_sym("[") {
                        is_array = true;
                        let (_, depth, _, _, is_q, _) = self.parse_array_dim_full();
                        if depth == 0 || is_q {
                            is_darray = true;
                        }
                        while self.is_sym("[") {
                            self.skip_brackets();
                        }
                    }
                    let default_expr = if self.eat_sym("=") {
                        self.parse_expr().ok()
                    } else {
                        None
                    };
                    args.push(CallableArg {
                        name: aname,
                        width: cur_width,
                        is_output: cur_out,
                        default_expr,
                        is_string: cur_is_string,
                        is_real: cur_is_real,
                        is_signed: cur_is_signed,
                        is_two_state: cur_is_two_state,
                        class_type: cur_class_type.clone(),
                        is_array,
                        is_darray,
                    });
                } else {
                    self.pos += 1;
                }
                let _ = self.eat_sym(",");
            }
        }
        let _ = self.eat_sym(";");

        let saved_signals = self.known_signals.clone();
        let saved_arrays = self.known_arrays.clone();
        let saved_consts = self.constants.clone();
        let saved_class_vars = self.class_vars.clone();
        self.known_signals.insert(name.clone());
        for a in &args {
            self.known_signals.insert(a.name.clone());
            if a.is_array {
                self.known_arrays.insert(a.name.clone());
            }
            if let Some(ref ct) = a.class_type {
                self.class_vars.insert(a.name.clone(), ct.clone());
            }
        }

        let mut local_vars = Vec::new();
        let mut local_class_vars = BTreeMap::new();
        let mut local_real_vars = HashSet::new();
        let mut local_signed_vars = HashSet::new();
        let mut local_darrays = Vec::new();
        if is_function {
            self.func_meta.insert(
                name.clone(),
                (return_width, return_is_signed, return_is_two_state, return_is_real),
            );
            if return_is_real {
                local_real_vars.insert(name.clone());
            }
            if return_is_signed {
                local_signed_vars.insert(name.clone());
            }
        }
        self.block_scope_stack.push(name.clone());
        self.block_static_aliases.push(HashMap::new());
        let mut body = Vec::new();
        while let Some(tok) = self.peek().cloned() {
            if self.eat_kw(end_kw) {
                if self.eat_sym(":") {
                    let _ = self.next();
                }
                break;
            }
            if self.is_kw("input") || self.is_kw("output") || self.is_kw("inout") {
                let is_out = self.is_kw("output") || self.is_kw("inout");
                self.pos += 1;
                let mut w = 1u32;
                let mut arg_is_real = false;
                let mut arg_is_string = false;
                let mut arg_is_signed = false;
                let mut arg_is_two_state = false;
                while self.is_kw("logic")
                    || self.is_kw("reg")
                    || self.is_kw("wire")
                    || self.is_kw("bit")
                    || self.is_kw("int")
                    || self.is_kw("integer")
                    || self.is_kw("byte")
                    || self.is_kw("shortint")
                    || self.is_kw("longint")
                    || self.is_kw("real")
                    || self.is_kw("realtime")
                    || self.is_kw("time")
                    || self.is_kw("string")
                    || self.is_kw("signed")
                    || self.is_kw("unsigned")
                {
                    if self.is_kw("bit") {
                        arg_is_two_state = true;
                    } else if self.is_kw("byte") {
                        w = 8;
                        arg_is_signed = true;
                        arg_is_two_state = true;
                    } else if self.is_kw("shortint") {
                        w = 16;
                        arg_is_signed = true;
                        arg_is_two_state = true;
                    } else if self.is_kw("int") {
                        w = 32;
                        arg_is_signed = true;
                        arg_is_two_state = true;
                    } else if self.is_kw("integer") {
                        w = 32;
                        arg_is_signed = true;
                    } else if self.is_kw("longint") {
                        w = 64;
                        arg_is_signed = true;
                        arg_is_two_state = true;
                    } else if self.is_kw("real") || self.is_kw("realtime") || self.is_kw("shortreal") {
                        w = 64;
                        arg_is_real = true;
                        arg_is_signed = true;
                        arg_is_two_state = true;
                    } else if self.is_kw("time") {
                        w = 64;
                        arg_is_signed = false;
                    } else if self.is_kw("string") {
                        w = 8;
                        arg_is_string = true;
                    } else if self.is_kw("signed") {
                        arg_is_signed = true;
                    } else if self.is_kw("unsigned") {
                        arg_is_signed = false;
                    }
                    self.pos += 1;
                }
                // A typedef'd port type.
                if let Some(Tok {
                    kind: TokKind::Ident(tn),
                    ..
                }) = self.peek()
                {
                    if let Some(ed) = self.enums.get(tn) {
                        w = ed.width;
                        arg_is_signed = ed.is_signed;
                        arg_is_two_state = ed.is_two_state;
                        self.pos += 1;
                    }
                }
                if self.is_sym("[") {
                    w = self.parse_range_width();
                }
                loop {
                    if let Ok(aname) = self.expect_ident() {
                        let mut is_array = false;
                        if self.is_sym("[") {
                            is_array = true;
                            while self.is_sym("[") {
                                self.skip_brackets();
                            }
                            self.known_arrays.insert(aname.clone());
                        }
                        let default_expr = if self.eat_sym("=") {
                            self.parse_expr().ok()
                        } else {
                            None
                        };
                        self.known_signals.insert(aname.clone());
                        args.push(CallableArg {
                            name: aname,
                            width: w,
                            is_output: is_out,
                            default_expr,
                            is_string: arg_is_string,
                            is_real: arg_is_real,
                            is_signed: arg_is_signed,
                            is_two_state: arg_is_two_state,
                            class_type: None,
                            is_array,
                            is_darray: is_array,
                        });
                    }
                    if !self.eat_sym(",") {
                        break;
                    }
                }
                let _ = self.eat_sym(";");
                continue;
            }
            if self.is_kw("localparam") || self.is_kw("parameter") {
                let mut dummy = BTreeMap::new();
                self.parse_param_decl(&mut dummy, None);
                continue;
            }
            if self.is_kw("static")
                || self.is_kw("automatic")
                || self.is_kw("logic")
                || self.is_kw("reg")
                || self.is_kw("wire")
                || self.is_kw("int")
                || self.is_kw("integer")
                || self.is_kw("byte")
                || self.is_kw("shortint")
                || self.is_kw("longint")
                || self.is_kw("bit")
                || self.is_kw("string")
                || self.is_kw("real")
                || self.is_kw("realtime")
                || self.is_kw("shortreal")
                || self.is_kw("time")
                || matches!(self.peek().map(|t| &t.kind), Some(TokKind::Ident(tn)) if self.classes.contains_key(tn) || self.array_typedefs.contains_key(tn) || self.enums.contains_key(tn))
            {
                let line = tok.line;
                let mut is_static_var = false;
                while self.is_kw("static") || self.is_kw("automatic") {
                    if self.eat_kw("static") {
                        is_static_var = true;
                    } else {
                        let _ = self.eat_kw("automatic");
                        is_static_var = false;
                    }
                }
                let ty_tok = match self.next().map(|t| t.kind) {
                    Some(TokKind::Ident(s)) => s,
                    _ => "logic".to_string(),
                };
                let mut w = match ty_tok.as_str() {
                    "byte" => 8,
                    "shortint" => 16,
                    "int" | "integer" => 32,
                    "longint" | "real" | "realtime" | "time" => 64,
                    "string" => 8,
                    _ if self.classes.contains_key(&ty_tok) => 64,
                    _ => 1,
                };
                let is_cls_var = self.classes.contains_key(&ty_tok);
                let arr_td = self.array_typedefs.get(&ty_tok).copied();
                let enum_td = self.enums.get(&ty_tok).cloned();
                let is_two_state_var = matches!(
                    ty_tok.as_str(),
                    "bit" | "byte" | "shortint" | "int" | "longint"
                ) || arr_td.map(|t| t.2).unwrap_or(false)
                    || enum_td.as_ref().map(|e| e.is_two_state).unwrap_or(false);
                let mut var_is_signed = matches!(
                    ty_tok.as_str(),
                    "byte" | "shortint" | "int" | "integer" | "longint" | "real" | "realtime" | "shortreal"
                ) || arr_td.map(|t| t.1).unwrap_or(false)
                    || enum_td.as_ref().map(|e| e.is_signed).unwrap_or(false);
                if let Some(td) = arr_td {
                    w = td.0;
                } else if let Some(ref ed) = enum_td {
                    w = ed.width;
                }
                while self.is_kw("signed") || self.is_kw("unsigned") {
                    var_is_signed = self.is_kw("signed");
                    self.pos += 1;
                }
                if self.is_sym("[") {
                    w = self.parse_range_width();
                }
                loop {
                    if let Ok(vname) = self.expect_ident() {
                        if is_static_var {
                            let scoped_name =
                                format!("{}.{}", self.block_scope_stack.join("."), vname);
                            self.known_signals.insert(scoped_name.clone());
                            if let Some(aliases) = self.block_static_aliases.last_mut() {
                                aliases.insert(vname.clone(), scoped_name.clone());
                            }
                            if self.is_sym("[") {
                                self.skip_brackets();
                            }
                            let init_expr = if self.eat_sym("=") {
                                self.parse_expr().ok()
                            } else {
                                None
                            };
                            self.pending_static_vars.push((
                                SignalDecl {
                                    name: scoped_name,
                                    width: w,
                                    is_input: false,
                                    is_output: false,
                                    type_name: ty_tok.clone(),
                                    is_signed: var_is_signed,
                                    is_two_state: is_two_state_var,
                                    default_expr: None,
                                },
                                init_expr,
                                line,
                            ));
                        } else {
                            self.known_signals.insert(vname.clone());
                            if is_cls_var {
                                self.class_vars.insert(vname.clone(), ty_tok.clone());
                                local_class_vars.insert(vname.clone(), ty_tok.clone());
                            }
                            if matches!(ty_tok.as_str(), "real" | "realtime" | "shortreal")
                                || arr_td.map(|t| t.3).unwrap_or(false)
                            {
                                local_real_vars.insert(vname.clone());
                            }
                            if var_is_signed {
                                local_signed_vars.insert(vname.clone());
                            }
                            if let Some(td) = arr_td {
                                self.known_arrays.insert(vname.clone());
                                local_darrays.push(ArrayDecl {
                                    name: vname.clone(),
                                    elem_width: td.0,
                                    depth: td.6,
                                    is_dynamic: td.9,
                                    lo_idx: td.5,
                                    dim2_lo: 0,
                                    dim2_depth: 0,
                                    is_signed: td.1,
                                    is_real: td.3,
                                    is_queue: td.10,
                                    max_len: td.11,
                                    is_string: td.4,
                                    left_idx: td.7,
                                    right_idx: td.8,
                                    is_two_state: td.2,
                                });
                            } else if self.is_sym("[") {
                                let (lo_idx, depth, left_idx, right_idx, is_queue, max_len) =
                                    self.parse_array_dim_full();
                                while self.is_sym("[") {
                                    self.skip_brackets();
                                }
                                self.known_arrays.insert(vname.clone());
                                local_darrays.push(ArrayDecl {
                                    name: vname.clone(),
                                    elem_width: w,
                                    depth,
                                    is_dynamic: depth == 0 || is_queue,
                                    lo_idx,
                                    dim2_lo: 0,
                                    dim2_depth: 0,
                                    is_signed: var_is_signed,
                                    is_real: matches!(ty_tok.as_str(), "real" | "realtime" | "shortreal"),
                                    is_queue,
                                    max_len,
                                    is_string: ty_tok == "string",
                                    left_idx,
                                    right_idx,
                                    is_two_state: matches!(
                                        ty_tok.as_str(),
                                        "bit" | "byte" | "shortint" | "int" | "longint"
                                    ),
                                });
                            }
                            local_vars.push((vname.clone(), w));
                            if self.eat_sym("=") {
                                if let Ok(e) = self.parse_expr() {
                                    body.push(ProcStmt::BlockingAssign {
                                        target: AssignTarget::Signal(vname),
                                        expr: e,
                                        line,
                                    });
                                }
                            }
                        }
                    }
                    if !self.eat_sym(",") {
                        break;
                    }
                }
                let _ = self.eat_sym(";");
                continue;
            }
            if self.is_kw("begin") {
                body.extend(self.parse_stmt_or_block()?);
                continue;
            }
            if let Ok(Some(stmt)) = self.parse_stmt() {
                body.push(stmt);
            } else if self.peek().is_some() {
                self.pos += 1;
            }
        }

        self.block_scope_stack.pop();
        if let Some(aliases) = self.block_static_aliases.pop() {
            for (local_n, scoped_n) in aliases {
                rename_stmts(&mut body, &local_n, &scoped_n);
            }
        }
        self.known_signals = saved_signals;
        self.known_arrays = saved_arrays;
        self.constants = saved_consts;
        self.class_vars = saved_class_vars;
        if return_is_void && stmts_have_value_return(&body) {
            return Err(format!("void function '{name}' cannot return a value"));
        }
        if name == "new" {
            for (idx, s) in body.iter().enumerate() {
                if idx > 0 && matches!(s, ProcStmt::CallTask { name: cn, .. } if cn == "super.new") {
                    return Err(format!(
                        "super.new must be the first statement in constructor 'new'"
                    ));
                }
            }
        }
        Ok(Some(CallableDecl {
            name,
            is_function,
            return_width,
            return_is_real,
            return_is_signed,
            return_is_two_state,
            return_is_darray,
            args,
            local_vars,
            local_class_vars,
            local_real_vars,
            local_signed_vars,
            local_darrays,
            body,
        }))
    }

    fn parse_param_header(
        &mut self,
        parameters: &mut BTreeMap<String, i64>,
        param_order: &mut Vec<String>,
    ) {
        let mut is_local = false;
        while let Some(_) = self.peek() {
            if self.eat_sym(")") {
                break;
            }
            if self.eat_kw("parameter") {
                is_local = false;
            } else if self.eat_kw("localparam") {
                is_local = true;
            }
            let order_ref = if is_local {
                None
            } else {
                Some(&mut *param_order)
            };
            self.consume_single_param(parameters, order_ref);
            let _ = self.eat_sym(",");
        }
    }

    fn parse_param_decl(
        &mut self,
        parameters: &mut BTreeMap<String, i64>,
        mut param_order: Option<&mut Vec<String>>,
    ) {
        self.pos += 1; // parameter / localparam
        self.consume_single_param(parameters, param_order.as_deref_mut());
        while self.eat_sym(",") {
            self.consume_single_param(parameters, param_order.as_deref_mut());
        }
        let _ = self.eat_sym(";");
    }

    fn consume_single_param(
        &mut self,
        parameters: &mut BTreeMap<String, i64>,
        param_order: Option<&mut Vec<String>>,
    ) {
        let decl_line = self.cur_line();
        let mut decl_width: Option<u32> = None;
        let mut decl_signed: Option<bool> = None;
        let mut decl_is_real = false;
        let mut decl_is_two_state = false;
        while let Some(t) = self.peek() {
            match &t.kind {
                TokKind::Ident(s)
                    if matches!(
                        s.as_str(),
                        "int" | "integer" | "byte" | "shortint" | "longint" | "logic" | "bit" | "reg" | "time" | "real" | "realtime" | "signed" | "unsigned"
                    ) =>
                {
                    match s.as_str() {
                        "signed" => decl_signed = Some(true),
                        "unsigned" => decl_signed = Some(false),
                        "bit" => { decl_width.get_or_insert(1); decl_is_two_state = true; }
                        "logic" | "reg" => { decl_width.get_or_insert(1); decl_is_two_state = false; }
                        "byte" => { decl_width = Some(8); decl_signed.get_or_insert(true); decl_is_two_state = true; }
                        "shortint" => { decl_width = Some(16); decl_signed.get_or_insert(true); decl_is_two_state = true; }
                        "int" => { decl_width = Some(32); decl_signed.get_or_insert(true); decl_is_two_state = true; }
                        "integer" => { decl_width = Some(32); decl_signed.get_or_insert(true); }
                        "longint" => { decl_width = Some(64); decl_signed.get_or_insert(true); decl_is_two_state = true; }
                        "time" => { decl_width = Some(64); decl_signed.get_or_insert(false); }
                        "real" | "realtime" => {
                            decl_width = Some(64);
                            decl_signed.get_or_insert(true);
                            decl_is_real = true;
                            decl_is_two_state = true;
                        }
                        _ => {}
                    }
                    self.pos += 1;
                }
                TokKind::Sym(s) if s == "[" => {
                    let w = self.parse_range_width();
                    decl_width = Some(w);
                }
                _ => break,
            }
        }
        if let Ok(name) = self.expect_ident() {
            if let Some(order) = param_order {
                if !order.contains(&name) {
                    order.push(name.clone());
                }
            }
            if self.eat_sym("=") {
                if let Ok(expr) = self.parse_expr() {
                    let untyped = decl_width.is_none() && decl_signed.is_none() && !decl_is_two_state;
                    if let Some(rf) = (decl_is_real || (untyped && self.is_const_real_expr(&expr)))
                        .then(|| self.eval_const_real(&expr))
                        .flatten()
                    {
                        let rf = if let Some(&ov_rf) = self.param_real_overrides.get(&name) {
                            ov_rf
                        } else if let Some(&ov_iv) = self.param_overrides.get(&name) {
                            ov_iv as f64
                        } else {
                            rf
                        };
                        self.constants_real.insert(name.clone(), rf);
                        if !decl_is_real && rf.fract() == 0.0 {
                            let iv = rf as i64;
                            self.constants.insert(name.clone(), iv);
                            parameters.insert(name.clone(), iv);
                            self.constants_4state
                                .insert(name, (Logic4Val::from_u64(iv as u64), 32, true));
                        } else {
                            self.constants_4state
                                .insert(name, (Logic4Val::from_u64(rf.to_bits()), 64, true));
                        }
                    } else if let Some(rf) = (!decl_is_real && !untyped && self.is_const_real_expr(&expr))
                        .then(|| self.eval_const_real(&expr))
                        .flatten()
                    {
                        let final_w = decl_width.unwrap_or(32).clamp(1, 64);
                        let final_s = decl_signed.unwrap_or(true);
                        let mask = width_mask_64(final_w);
                        let rounded = rf.round() as i64 as u64;
                        let mut val = Logic4Val::from_u64(rounded & mask);
                        let mut iv = if final_s && final_w < 64 {
                            let shift = 64 - final_w;
                            ((val.aval << shift) as i64) >> shift
                        } else {
                            val.aval as i64
                        };
                        if let Some(&ov) = self.param_overrides.get(&name) {
                            val = Logic4Val::from_u64((ov as u64) & mask);
                            iv = ov;
                        }
                        self.constants.insert(name.clone(), iv);
                        parameters.insert(name.clone(), iv);
                        self.constants_4state.insert(name, (val, final_w, final_s));
                    } else if untyped && self.param_real_overrides.contains_key(&name) {
                        let rf = self.param_real_overrides[&name];
                        self.constants_real.insert(name.clone(), rf);
                        if rf.fract() == 0.0 {
                            let iv = rf as i64;
                            self.constants.insert(name.clone(), iv);
                            parameters.insert(name.clone(), iv);
                            self.constants_4state
                                .insert(name, (Logic4Val::from_u64(iv as u64), 32, true));
                        } else {
                            self.constants_4state
                                .insert(name, (Logic4Val::from_u64(rf.to_bits()), 64, true));
                        }
                    } else if let Some((mut val, expr_w, expr_s)) = self.eval_const_4state(&expr) {
                        let final_s = decl_signed.unwrap_or(expr_s);
                        let final_w = decl_width.unwrap_or(expr_w).clamp(1, 64);
                        if final_w > expr_w && expr_s && expr_w > 0 {
                            let sbit = 1u64 << (expr_w - 1);
                            let ext = !width_mask_64(expr_w);
                            if (val.bval & sbit) != 0 {
                                val.bval |= ext;
                                if (val.aval & sbit) != 0 {
                                    val.aval |= ext;
                                } else {
                                    val.aval &= !ext;
                                }
                            } else if (val.aval & sbit) != 0 {
                                val.aval |= ext;
                            }
                        }
                        let mask = width_mask_64(final_w);
                        val = Logic4Val::new(val.aval & mask, val.bval & mask);
                        if decl_is_two_state {
                            val = Logic4Val::new(val.aval & !val.bval, 0);
                        }
                        if let Some(&ov) = self.param_overrides.get(&name) {
                            let ov_u = (ov as u64) & mask;
                            val = Logic4Val::from_u64(ov_u);
                            self.constants.insert(name.clone(), ov);
                            parameters.insert(name.clone(), ov);
                        } else if val.bval == 0 {
                            let iv = if final_s && final_w < 64 {
                                let shift = 64 - final_w;
                                ((val.aval << shift) as i64) >> shift
                            } else {
                                val.aval as i64
                            };
                            self.constants.insert(name.clone(), iv);
                            parameters.insert(name.clone(), iv);
                        }
                        self.constants_4state.insert(name, (val, final_w, final_s));
                    } else if let Some(&ov) = self.param_overrides.get(&name) {
                        self.constants.insert(name.clone(), ov);
                        self.constants_4state.insert(
                            name.clone(),
                            (Logic4Val::from_u64(ov as u64), decl_width.unwrap_or(32), decl_signed.unwrap_or(true)),
                        );
                        parameters.insert(name, ov);
                    } else {
                        let fn_info = if let ProcExpr::Call { name: fn_n, .. } = &expr {
                            self.func_meta.get(fn_n).copied()
                        } else {
                            None
                        };
                        let (fw, fs, f2s, freal) = fn_info.unwrap_or((32, true, false, false));
                        let is_real_param = decl_is_real || (untyped && (freal || self.is_const_real_expr(&expr)));
                        let sig_w = if is_real_param { 64 } else { decl_width.unwrap_or(fw) };
                        let sig_s = decl_signed.unwrap_or(fs);
                        let sig_2s = is_real_param || decl_is_two_state || (untyped && f2s);
                        self.pending_param_inits.push((
                            SignalDecl {
                                name,
                                width: sig_w,
                                is_input: false,
                                is_output: false,
                                type_name: if is_real_param {
                                    "real".to_string()
                                } else {
                                    "integer".to_string()
                                },
                                is_signed: sig_s,
                                is_two_state: sig_2s,
                                default_expr: None,
                            },
                            expr,
                            decl_line,
                        ));
                    }
                }
            } else if decl_is_real && self.param_real_overrides.contains_key(&name) {
                let rf = self.param_real_overrides[&name];
                self.constants_real.insert(name.clone(), rf);
                self.constants_4state
                    .insert(name, (Logic4Val::from_u64(rf.to_bits()), 64, true));
            } else if let Some(&ov) = self.param_overrides.get(&name) {
                if decl_is_real {
                    let rf = ov as f64;
                    self.constants_real.insert(name.clone(), rf);
                    self.constants_4state
                        .insert(name, (Logic4Val::from_u64(rf.to_bits()), 64, true));
                } else {
                    self.constants.insert(name.clone(), ov);
                    self.constants_4state.insert(
                        name.clone(),
                        (Logic4Val::from_u64(ov as u64), decl_width.unwrap_or(32), decl_signed.unwrap_or(true)),
                    );
                    parameters.insert(name, ov);
                }
            }
        }
    }

    fn parse_port_header(&mut self, signals: &mut Vec<SignalDecl>, arrays: &mut Vec<ArrayDecl>) {
        let mut cur_in = false;
        let mut cur_out = false;
        let mut cur_signed = false;
        let mut cur_two_state = false;
        let mut cur_width = 1u32;
        let mut cur_type = "logic".to_string();
        while let Some(_) = self.peek() {
            if self.eat_sym(")") {
                break;
            }
            if self.eat_kw("input") {
                cur_in = true;
                cur_out = false;
                cur_signed = false;
                cur_two_state = false;
                cur_width = 1;
                cur_type = "logic".to_string();
            } else if self.eat_kw("output") {
                cur_in = false;
                cur_out = true;
                cur_signed = false;
                cur_two_state = false;
                cur_width = 1;
                cur_type = "logic".to_string();
            } else if self.eat_kw("inout") || self.eat_kw("ref") {
                cur_in = true;
                cur_out = true;
                cur_signed = false;
                cur_two_state = false;
                cur_width = 1;
                cur_type = "logic".to_string();
            }
            while self.is_kw("logic")
                || self.is_kw("reg")
                || self.is_kw("wire")
                || self.is_kw("uwire")
                || self.is_kw("var")
                || self.is_kw("bit")
                || self.is_kw("int")
                || self.is_kw("integer")
                || self.is_kw("byte")
                || self.is_kw("shortint")
                || self.is_kw("longint")
                || self.is_kw("real")
                || self.is_kw("realtime")
                || self.is_kw("shortreal")
                || self.is_kw("time")
                || self.is_kw("signed")
                || self.is_kw("unsigned")
            {
                if let Some(Tok { kind: TokKind::Ident(s), .. }) = self.peek() {
                    let (width, signed) = integral_type_properties(s);
                    if width != 0 {
                        cur_width = width;
                        cur_signed = signed;
                        cur_two_state = matches!(
                            s.as_str(),
                            "byte" | "shortint" | "int" | "longint" | "real" | "realtime" | "shortreal"
                        );
                        cur_type = s.clone();
                    } else if s == "bit" {
                        cur_two_state = true;
                        cur_type = s.clone();
                    } else if s == "signed" {
                        cur_signed = true;
                    } else if s == "unsigned" {
                        cur_signed = false;
                    } else if s != "wire" && s != "var" {
                        cur_two_state = false;
                        cur_type = s.clone();
                    }
                } else if self.is_kw("signed") {
                    cur_signed = true;
                }
                self.pos += 1;
            }
            if let Some(Tok {
                kind: TokKind::Ident(tn),
                ..
            }) = self.peek().cloned()
            {
                if matches!(self.peek_n(1).map(|t| &t.kind), Some(TokKind::Sym(s)) if s == "::") {
                    if let Some(Tok {
                        kind: TokKind::Ident(sym),
                        ..
                    }) = self.peek_n(2).cloned()
                    {
                        if let Some(en) = self
                            .packages
                            .get(&tn)
                            .and_then(|(_, enums, _)| enums.get(&sym))
                            .cloned()
                        {
                            cur_width = en.width;
                            cur_signed = en.is_signed;
                            cur_two_state = en.is_two_state;
                            cur_type = sym;
                            self.pos += 3;
                        } else if let Some(st) = self
                            .pkg_structs
                            .get(&tn)
                            .and_then(|m| m.get(&sym))
                            .cloned()
                        {
                            cur_width = st.width;
                            cur_signed = false;
                            cur_two_state = false;
                            cur_type = sym;
                            self.pos += 3;
                        }
                    }
                } else if let Some(en) = self.enums.get(&tn).cloned() {
                    cur_width = en.width;
                    cur_signed = en.is_signed;
                    cur_two_state = en.is_two_state;
                    cur_type = tn;
                    self.pos += 1;
                }
            }
            if self.is_sym("[") {
                cur_width = self.parse_range_width();
            }
            if let Some(Tok {
                kind: TokKind::Ident(name),
                ..
            }) = self.peek().cloned()
            {
                if !matches!(name.as_str(), "input" | "output" | "inout" | "ref") {
                    self.pos += 1;
                    if self.structs.contains_key(&cur_type) {
                        self.struct_vars.insert(name.clone(), cur_type.clone());
                    }
                    if self.is_sym("[") {
                        let (lo_idx, depth) = self.parse_array_dim();
                        let (dim2_lo, dim2_depth) = if self.is_sym("[") {
                            self.parse_array_dim()
                        } else {
                            (0, 0)
                        };
                        while self.is_sym("[") {
                            self.skip_brackets();
                        }
                        let is_dynamic = depth == 0;
                        self.known_arrays.insert(name.clone());
                        self.array_dims.insert(
                            name.clone(),
                            (lo_idx, depth, dim2_lo, dim2_depth, is_dynamic),
                        );
                        arrays.push(ArrayDecl {
                            name: name.clone(),
                            elem_width: cur_width,
                            depth,
                            is_dynamic,
                            lo_idx,
                            dim2_lo,
                            dim2_depth,
                            is_signed: cur_signed,
                            is_real: matches!(cur_type.as_str(), "real" | "realtime" | "shortreal"),
                            is_queue: false,
                            max_len: None,
                            is_string: cur_type == "string",
                            left_idx: lo_idx,
                            right_idx: if is_dynamic { -1 } else { lo_idx + (depth as i64) - 1 },
                            is_two_state: cur_two_state,
                        });
                    }
                    let default_expr = if self.eat_sym("=") {
                        self.parse_expr().ok()
                    } else {
                        None
                    };
                    self.known_signals.insert(name.clone());
                    signals.push(SignalDecl {
                        name,
                        width: cur_width,
                        is_input: cur_in,
                        is_output: cur_out,
                        type_name: if cur_width > 1 {
                            format!("{cur_type} [{}:0]", cur_width - 1)
                        } else {
                            cur_type.clone()
                        },
                        is_signed: cur_signed,
                        is_two_state: cur_two_state,
                        default_expr,
                    });
                } else {
                    continue;
                }
            } else {
                self.pos += 1;
            }
            let _ = self.eat_sym(",");
        }
    }

    /// Parse one enum item (`NAME`, `NAME[N]`, `NAME[a:b]`, each with an
    /// optional `= value`) and register every expanded name. Returns the next
    /// automatic value.
    fn parse_enum_variant(
        &mut self,
        variants: &mut BTreeMap<String, i64>,
        ordered_values: &mut Vec<i64>,
        width: u32,
        auto_idx: i64,
    ) -> i64 {
        let name = match self.expect_ident() {
            Ok(n) => n,
            Err(_) => return auto_idx,
        };
        // The range (if any) comes before the initialiser.
        let mut range: Option<(i64, i64)> = None;
        if self.eat_sym("[") {
            let first = self
                .parse_expr()
                .ok()
                .and_then(|e| self.eval_const_expr(&e))
                .unwrap_or(0);
            range = Some(if self.eat_sym(":") {
                let second = self
                    .parse_expr()
                    .ok()
                    .and_then(|e| self.eval_const_expr(&e))
                    .unwrap_or(first);
                let _ = self.eat_sym("]");
                (first, second)
            } else {
                let _ = self.eat_sym("]");
                (0, (first - 1).max(0))
            });
        }
        let mut val_4state: Option<Logic4Val> = None;
        let base = if self.eat_sym("=") {
            if let Ok(e) = self.parse_expr() {
                if let Some((v4, _, _)) = self.eval_const_4state(&e) {
                    if v4.bval != 0 {
                        let m = width_mask_64(width.clamp(1, 64));
                        let filled = if matches!(e, ProcExpr::Literal { is_unsized_fill: true, .. }) {
                            Logic4Val::new(
                                if (v4.aval & 1) != 0 { m } else { 0 },
                                if (v4.bval & 1) != 0 { m } else { 0 },
                            )
                        } else {
                            Logic4Val::new(v4.aval & m, v4.bval & m)
                        };
                        val_4state = Some(filled);
                    }
                    v4.aval as i64
                } else {
                    self.eval_const_expr(&e).unwrap_or(auto_idx)
                }
            } else {
                auto_idx
            }
        } else {
            auto_idx
        };
        match range {
            Some((first, second)) => {
                let step: i64 = if first <= second { 1 } else { -1 };
                let mut idx = first;
                let mut v = base;
                loop {
                    let vname = format!("{name}{idx}");
                    self.constants.insert(vname.clone(), v);
                    self.enum_constants.insert(vname.clone(), v);
                    self.enum_variant_width.insert(vname.clone(), width);
                    if let Some(v4) = val_4state {
                        self.constants_4state.insert(vname.clone(), (v4, width, false));
                    }
                    variants.insert(vname, v);
                    ordered_values.push(v);
                    v += 1;
                    if idx == second {
                        break;
                    }
                    idx += step;
                }
                v
            }
            None => {
                self.constants.insert(name.clone(), base);
                self.enum_constants.insert(name.clone(), base);
                self.enum_variant_width.insert(name.clone(), width);
                if let Some(v4) = val_4state {
                    self.constants_4state.insert(name.clone(), (v4, width, false));
                }
                variants.insert(name, base);
                ordered_values.push(base);
                base + 1
            }
        }
    }

    /// `enum [base] [range] { A, B = 2, ... } x, y;` — an anonymous enum used
    /// directly as an object type. Each declared name is registered as its own
    /// enum type so `.first`/`.last`/`.next`/`.num` work at run time.
    fn parse_inline_enum_decl(&mut self, ctx: &mut ModuleBodyCtx, line: usize) {
        let _ = self.eat_kw("enum");
        let mut width = 32u32;
        let mut is_two_state = true;
        let mut is_signed = true;
        while self.is_kw("signed") || self.is_kw("unsigned") {
            is_signed = self.is_kw("signed");
            self.pos += 1;
        }
        if let Some(Tok {
            kind: TokKind::Ident(base),
            ..
        }) = self.peek().cloned()
        {
            let (bw, bs) = integral_type_properties(&base);
            if bw != 0 || matches!(base.as_str(), "logic" | "reg" | "bit") {
                self.pos += 1;
                if bw != 0 {
                    width = bw;
                    is_signed = bs;
                    is_two_state = base != "integer";
                } else {
                    width = 1;
                    is_signed = false;
                    is_two_state = base == "bit";
                }
                while self.is_kw("signed") || self.is_kw("unsigned") {
                    is_signed = self.is_kw("signed");
                    self.pos += 1;
                }
            }
        }
        if self.is_sym("[") {
            width = self.parse_range_width();
            if self.is_sym("[") && self.pending_compile_error.is_none() {
                self.pending_compile_error = Some(format!(
                    "Line {}: enum base type cannot have multiple packed dimensions",
                    self.cur_line()
                ));
            }
        }
        let mut variants = BTreeMap::new();
        let mut ordered_values = Vec::new();
        let mut auto_idx = 0i64;
        if self.eat_sym("{") {
            while let Some(_) = self.peek() {
                if self.eat_sym("}") {
                    break;
                }
                auto_idx = self.parse_enum_variant(&mut variants, &mut ordered_values, width, auto_idx);
                let _ = self.eat_sym(",");
            }
        }
        loop {
            let Ok(vname) = self.expect_ident() else {
                break;
            };
            let mut is_array = false;
            if self.is_sym("[") {
                let (lo, depth) = self.parse_array_dim();
                let (dim2_lo, dim2_depth) = if self.is_sym("[") {
                    self.parse_array_dim()
                } else {
                    (0, 0)
                };
                while self.is_sym("[") {
                    self.skip_brackets();
                }
                self.known_arrays.insert(vname.clone());
                self.array_dims
                    .insert(vname.clone(), (lo, depth, dim2_lo, dim2_depth, false));
                ctx.arrays.push(ArrayDecl {
                    name: vname.clone(),
                    elem_width: width,
                    depth,
                    is_dynamic: false,
                    lo_idx: lo,
                    dim2_lo,
                    dim2_depth,
                    is_signed,
                    is_real: false,
                    is_queue: false,
                    max_len: None,
                    is_string: false,
                    left_idx: lo,
                    right_idx: lo + (depth as i64) - 1,
                    is_two_state: false,
                });
                is_array = true;
            }
            if !is_array {
                Self::upsert_signal(
                    &mut ctx.signals,
                    &mut self.known_signals,
                    SignalDecl {
                        name: vname.clone(),
                        width,
                        is_input: false,
                        is_output: false,
                        type_name: vname.clone(),
                        is_signed,
                        is_two_state,
                        default_expr: None,
                    },
                    true,
                );
            }
            self.enums.insert(
                vname.clone(),
                EnumTypeDef {
                    type_name: vname.clone(),
                    width,
                    variants: variants.clone(),
                    ordered_values: ordered_values.clone(),
                    is_two_state,
                    is_signed,
                },
            );
            if self.eat_sym("=") {
                if let Ok(expr) = self.parse_expr() {
                    ctx.processes.push(ProcProcess::VarInit {
                        body: vec![ProcStmt::BlockingAssign {
                            target: AssignTarget::Signal(vname.clone()),
                            expr,
                            line,
                        }],
                        line,
                    });
                }
            }
            if !self.eat_sym(",") {
                break;
            }
        }
        let _ = self.eat_sym(";");
    }

    fn parse_typedef_enum(&mut self) {
        self.pos += 1; // typedef
        // `typedef struct packed {...} name;` / `typedef union packed ...`
        if self.is_kw("struct") || self.is_kw("union") {
            let is_union = self.eat_kw("union");
            if !is_union {
                let _ = self.eat_kw("struct");
            }
            let _ = self.eat_kw("packed");
            let _ = self.eat_kw("signed");
            let _ = self.eat_kw("unsigned");
            if let Some((width, members)) = self.parse_struct_members(is_union) {
                if let Ok(type_name) = self.expect_ident() {
                    self.register_struct_type(&type_name, width, members);
                }
            }
            let _ = self.eat_sym(";");
            return;
        }
        // `typedef <struct_type> [dims] name;` — an alias or packed array of a
        // previously declared struct type.
        if let Some(TokKind::Ident(tn)) = self.peek().map(|t| t.kind.clone()) {
            if self.structs.contains_key(&tn) {
                self.pos += 1;
                let elem_w = self.structs[&tn].width;
                let mut width = elem_w;
                let mut lo = 0i64;
                let mut depth = 1usize;
                if self.is_sym("[") {
                    let (l, d) = self.parse_array_dim();
                    lo = l;
                    depth = d;
                    width = elem_w.saturating_mul(d.max(1) as u32);
                }
                while self.is_sym("[") {
                    self.skip_brackets();
                }
                if let Ok(name) = self.expect_ident() {
                    if self.is_sym("[") {
                        let (lo_idx, depth_u, left_idx, right_idx, is_queue, max_len) =
                            self.parse_array_dim_full();
                        while self.is_sym("[") {
                            self.skip_brackets();
                        }
                        self.array_typedefs.insert(
                            name.clone(),
                            (
                                width,
                                false,
                                false,
                                false,
                                false,
                                lo_idx,
                                depth_u,
                                left_idx,
                                right_idx,
                                depth_u == 0 || is_queue,
                                is_queue,
                                max_len,
                            ),
                        );
                    } else if depth > 1 {
                        self.struct_array_vars
                            .insert(name.clone(), (tn.clone(), elem_w, lo, depth));
                        self.enums.insert(
                            name.clone(),
                            EnumTypeDef {
                                type_name: name.clone(),
                                width,
                                variants: BTreeMap::new(),
                                ordered_values: Vec::new(),
                                is_two_state: false,
                                is_signed: false,
                            },
                        );
                    } else {
                        self.structs.insert(name.clone(), self.structs[&tn].clone());
                        self.enums.insert(
                            name.clone(),
                            EnumTypeDef {
                                type_name: name.clone(),
                                width,
                                variants: BTreeMap::new(),
                                ordered_values: Vec::new(),
                                is_two_state: false,
                                is_signed: false,
                            },
                        );
                    }
                }
                let _ = self.eat_sym(";");
                return;
            }
        }
        // `typedef <enum_or_integral_type> [dims] name;` — an alias, possibly
        // of a packed array, of a previously declared enum/typedef.
        if let Some(TokKind::Ident(tn)) = self.peek().map(|t| t.kind.clone()) {
            if let Some(base) = self.enums.get(&tn).cloned() {
                if !self.structs.contains_key(&tn) {
                    self.pos += 1;
                    let mut width = base.width;
                    while self.is_sym("[") {
                        let (_lo, depth) = self.parse_array_dim();
                        width = width.saturating_mul(depth.max(1) as u32);
                    }
                    if let Ok(name) = self.expect_ident() {
                        self.enums.insert(
                            name.clone(),
                            EnumTypeDef {
                                type_name: name,
                                width,
                                variants: BTreeMap::new(),
                                ordered_values: Vec::new(),
                                is_two_state: base.is_two_state,
                                is_signed: base.is_signed,
                            },
                        );
                    }
                    let _ = self.eat_sym(";");
                    return;
                }
            }
        }
        let is_enum = self.eat_kw("enum");
        let mut is_two_state = is_enum;
        let mut is_signed = is_enum;
        let mut is_real = false;
        let mut is_string = false;
        // An explicit `signed`/`unsigned` overrides the base type's default.
        let mut explicit_sign: Option<bool> = None;
        let mut width = if is_enum { 32u32 } else { 1u32 };
        while let Some(Tok {
            kind: TokKind::Ident(s),
            ..
        }) = self.peek().cloned()
        {
            match s.as_str() {
                "signed" => {
                    explicit_sign = Some(true);
                    self.pos += 1;
                }
                "unsigned" => {
                    explicit_sign = Some(false);
                    self.pos += 1;
                }
                "logic" | "reg" | "wire" => {
                    is_two_state = false;
                    is_signed = false;
                    // A base type without an explicit range is one bit wide,
                    // including when it is the enum's base type.
                    width = 1;
                    self.pos += 1;
                }
                "bit" => {
                    is_two_state = true;
                    is_signed = false;
                    width = 1;
                    self.pos += 1;
                }
                "integer" => {
                    is_two_state = false;
                    is_signed = true;
                    width = 32;
                    self.pos += 1;
                }
                "byte" | "shortint" | "int" | "longint" => {
                    let (bw, bs) = integral_type_properties(&s);
                    is_two_state = true;
                    is_signed = bs;
                    width = bw;
                    self.pos += 1;
                }
                "real" | "realtime" | "shortreal" => {
                    is_two_state = true;
                    is_signed = true;
                    is_real = true;
                    width = 64;
                    self.pos += 1;
                }
                "string" => {
                    is_two_state = false;
                    is_signed = false;
                    is_string = true;
                    width = 8;
                    self.pos += 1;
                }
                _ => break,
            }
        }
        if self.is_sym("[") {
            width = self.parse_range_width();
            if self.is_sym("[") && self.pending_compile_error.is_none() {
                self.pending_compile_error = Some(format!(
                    "Line {}: enum base type cannot have multiple packed dimensions",
                    self.cur_line()
                ));
            }
        }
        if let Some(s) = explicit_sign {
            is_signed = s;
        }
        let mut variants = BTreeMap::new();
        let mut ordered_values = Vec::new();
        let mut auto_idx = 0i64;
        if self.eat_sym("{") {
            while let Some(_) = self.peek() {
                if self.eat_sym("}") {
                    break;
                }
                auto_idx = self.parse_enum_variant(&mut variants, &mut ordered_values, width, auto_idx);
                let _ = self.eat_sym(",");
            }
        }
        if let Ok(type_name) = self.expect_ident() {
            if self.is_sym("[") {
                let (lo_idx, depth, left_idx, right_idx, is_queue, max_len) =
                    self.parse_array_dim_full();
                while self.is_sym("[") {
                    self.skip_brackets();
                }
                self.array_typedefs.insert(
                    type_name,
                    (
                        width,
                        is_signed,
                        is_two_state,
                        is_real,
                        is_string,
                        lo_idx,
                        depth,
                        left_idx,
                        right_idx,
                        depth == 0 || is_queue,
                        is_queue,
                        max_len,
                    ),
                );
            } else {
                self.enums.insert(
                    type_name.clone(),
                    EnumTypeDef {
                        type_name,
                        width,
                        variants,
                        ordered_values,
                        is_two_state,
                        is_signed,
                    },
                );
            }
        }
        let _ = self.eat_sym(";");
    }

    /// Parse a `<type> [dims] name[, name]*;` member declaration inside a
    /// packed `struct`/`union` body. Returns the declared names together with
    /// the member width and, when the member is a struct or an array of
    /// structs, the type information needed to resolve nested member access.
    #[allow(clippy::type_complexity)]
    fn parse_struct_member_decl(
        &mut self,
    ) -> Option<(
        Vec<String>,
        u32,
        Option<String>,
        Option<(String, u32, i64)>,
        Option<(u32, i64)>,
    )> {
        let tok = self.next()?;
        let tyname = match &tok.kind {
            TokKind::Ident(s) => s.clone(),
            _ => return None,
        };
        let (kw_w, _) = integral_type_properties(&tyname);
        // Inline anonymous `struct packed {...}` / `union packed {...}` member.
        if tyname == "struct" || tyname == "union" {
            let inner_union = tyname == "union";
            let _ = self.eat_kw("packed");
            let _ = self.eat_kw("signed");
            let _ = self.eat_kw("unsigned");
            let (w, members) = self.parse_struct_members(inner_union)?;
            self.next_struct_id += 1;
            let tn = format!("__struct{}", self.next_struct_id);
            self.register_struct_type(&tn, w, members);
            let mut names = Vec::new();
            loop {
                if let Ok(n) = self.expect_ident() {
                    names.push(n);
                } else {
                    break;
                }
                while self.is_sym("[") {
                    self.skip_brackets();
                }
                if !self.eat_sym(",") {
                    break;
                }
            }
            let _ = self.eat_sym(";");
            return if names.is_empty() {
                None
            } else {
                Some((names, w, Some(tn), None, None))
            };
        }
        let mut nested: Option<String> = None;
        let mut arr: Option<(String, u32, i64)> = None;
        let mut packed_elem: Option<(u32, i64)> = None;
        let width: u32;
        if kw_w != 0 || matches!(tyname.as_str(), "logic" | "reg" | "bit" | "wire") {
            let (base, lo0) = if self.is_sym("[") {
                self.parse_range_width_and_lo()
            } else if kw_w != 0 {
                (kw_w, 0)
            } else {
                (1, 0)
            };
            let mut w = base;
            let mut trailing = 1u32;
            let mut extra_dim = false;
            while self.is_sym("[") {
                let d = self.parse_range_width();
                w = w.saturating_mul(d.max(1));
                trailing = trailing.saturating_mul(d.max(1));
                extra_dim = true;
            }
            if extra_dim {
                packed_elem = Some((trailing, lo0));
            }
            width = w;
        } else if let Some(sd) = self.structs.get(&tyname).cloned() {
            let elem_w = sd.width;
            if self.is_sym("[") {
                let (lo, depth) = self.parse_array_dim();
                let mut total = elem_w.saturating_mul(depth.max(1) as u32);
                while self.is_sym("[") {
                    let (_, d2) = self.parse_array_dim();
                    total = total.saturating_mul(d2.max(1) as u32);
                }
                arr = Some((tyname.clone(), elem_w, lo));
                width = total;
            } else {
                nested = Some(tyname.clone());
                width = elem_w;
            }
        } else if let Some(ed) = self.enums.get(&tyname).cloned() {
            let mut w = ed.width;
            while self.is_sym("[") {
                let d = self.parse_range_width();
                w = w.saturating_mul(d.max(1));
            }
            width = w;
        } else {
            // Unknown member type: skip to the terminating semicolon, but never
            // run past the end of the struct body.
            while let Some(t) = self.peek() {
                if matches!(&t.kind, TokKind::Sym(s) if s == "}") {
                    break;
                }
                let is_semi = matches!(&t.kind, TokKind::Sym(s) if s == ";");
                self.pos += 1;
                if is_semi {
                    break;
                }
            }
            return None;
        }
        let mut names = Vec::new();
        loop {
            if let Ok(n) = self.expect_ident() {
                names.push(n);
            } else {
                break;
            }
            while self.is_sym("[") {
                self.skip_brackets();
            }
            if !self.eat_sym(",") {
                break;
            }
        }
        let _ = self.eat_sym(";");
        if names.is_empty() {
            None
        } else {
            Some((names, width, nested, arr, packed_elem))
        }
    }

    /// Parse a `{ member; ... }` struct/union body. Returns the total packed
    /// width and the members with their bit offsets.
    fn parse_struct_members(
        &mut self,
        is_union: bool,
    ) -> Option<(u32, Vec<(String, StructMemberInfo)>)> {
        if !self.eat_sym("{") {
            return None;
        }
        let mut raw: Vec<(
            String,
            u32,
            Option<String>,
            Option<(String, u32, i64)>,
            Option<(u32, i64)>,
        )> = Vec::new();
        while let Some(t) = self.peek() {
            if matches!(&t.kind, TokKind::Sym(s) if s == "}") {
                self.pos += 1;
                break;
            }
            match self.parse_struct_member_decl() {
                Some((names, w, nested, arr, packed_elem)) => {
                    for n in names {
                        raw.push((n, w, nested.clone(), arr.clone(), packed_elem));
                    }
                }
                None => {
                    // Resynchronise at the next `;` without consuming the
                    // closing `}` so a single malformed member cannot swallow
                    // the rest of the body.
                    while let Some(t) = self.peek() {
                        if matches!(&t.kind, TokKind::Sym(s) if s == "}") {
                            break;
                        }
                        let is_semi = matches!(&t.kind, TokKind::Sym(s) if s == ";");
                        self.pos += 1;
                        if is_semi {
                            break;
                        }
                    }
                }
            }
        }
        if raw.is_empty() {
            return None;
        }
        let total: u32 = if is_union {
            raw.iter().map(|r| r.1).max().unwrap_or(1)
        } else {
            raw.iter().map(|r| r.1).sum::<u32>().max(1)
        };
        let mut cursor = total;
        let mut members = Vec::new();
        for (name, w, nested, arr, packed_elem) in raw {
            let lsb = if is_union {
                0
            } else {
                cursor.saturating_sub(w)
            };
            if !is_union {
                cursor = cursor.saturating_sub(w);
            }
            members.push((
                name,
                StructMemberInfo {
                    lsb,
                    width: w,
                    ty: nested,
                    arr,
                    packed_elem,
                },
            ));
        }
        Some((total, members))
    }

    /// Register a parsed struct body under `type_name`.
    fn register_struct_type(
        &mut self,
        type_name: &str,
        width: u32,
        members: Vec<(String, StructMemberInfo)>,
    ) {
        let mut def = StructTypeDef {
            width,
            members: BTreeMap::new(),
        };
        for (n, m) in members {
            def.members.insert(n, m);
        }
        self.structs.insert(type_name.to_string(), def);
        self.enums.insert(
            type_name.to_string(),
            EnumTypeDef {
                type_name: type_name.to_string(),
                width,
                variants: BTreeMap::new(),
                ordered_values: Vec::new(),
                is_two_state: false,
                is_signed: false,
            },
        );
    }

    /// Parse an inline `struct packed {...} name1, name2;` declaration and add
    /// the declared variables to the module body.
    fn parse_struct_decl(&mut self, ctx: &mut ModuleBodyCtx) {
        let is_union = self.eat_kw("union");
        if !is_union {
            let _ = self.eat_kw("struct");
        }
        let _ = self.eat_kw("packed");
        let _ = self.eat_kw("signed");
        let _ = self.eat_kw("unsigned");
        let Some((width, members)) = self.parse_struct_members(is_union) else {
            return;
        };
        self.next_struct_id += 1;
        let tyname = format!("__struct{}", self.next_struct_id);
        self.register_struct_type(&tyname, width, members);
        loop {
            let Ok(name) = self.expect_ident() else {
                break;
            };
            let mut lo = 0i64;
            let mut depth = 1usize;
            if self.is_sym("[") {
                let (l, d) = self.parse_array_dim();
                lo = l;
                depth = d;
            }
            while self.is_sym("[") {
                self.skip_brackets();
            }
            if self.eat_sym("=") {
                let _ = self.parse_expr();
            }
            if depth > 1 {
                // Flatten to one packed signal so `name[i].member` is a bit range.
                self.struct_array_vars
                    .insert(name.clone(), (tyname.clone(), width, lo, depth));
                Self::upsert_signal(
                    &mut ctx.signals,
                    &mut self.known_signals,
                    SignalDecl {
                        name,
                        width: width.saturating_mul(depth as u32),
                        is_input: false,
                        is_output: false,
                        type_name: tyname.clone(),
                        is_signed: false,
                        is_two_state: false,
                        default_expr: None,
                    },
                    true,
                );
            } else {
                Self::upsert_signal(
                    &mut ctx.signals,
                    &mut self.known_signals,
                    SignalDecl {
                        name: name.clone(),
                        width,
                        is_input: false,
                        is_output: false,
                        type_name: tyname.clone(),
                        is_signed: false,
                        is_two_state: false,
                        default_expr: None,
                    },
                    false,
                );
                self.struct_vars.insert(name, tyname.clone());
            }
            if !self.eat_sym(",") {
                break;
            }
        }
        let _ = self.eat_sym(";");
    }

    /// Resolve a chain of `.member` accesses (with optional constant `[idx]`
    /// for array members) starting from struct type `ty` at `offset`.
    /// Returns the absolute `(msb, lsb)` bit range.
    fn follow_struct_members(
        &mut self,
        mut ty: String,
        mut offset: i64,
    ) -> Option<(usize, usize)> {
        let mut width = 0u32;
        let mut any = false;
        while self.is_sym(".")
            && matches!(self.peek_n(1).map(|t| &t.kind), Some(TokKind::Ident(_)))
        {
            let member = match self.peek_n(1).map(|t| t.kind.clone()) {
                Some(TokKind::Ident(s)) => s,
                _ => break,
            };
            let def = match self.structs.get(&ty) {
                Some(d) => d.clone(),
                None => break,
            };
            let m = match def.members.get(&member) {
                Some(m) => m.clone(),
                None => break,
            };
            self.pos += 2;
            offset += m.lsb as i64;
            width = m.width;
            any = true;
            if let Some(nt) = m.ty {
                ty = nt;
                continue;
            }
            if let Some((elem, elem_w, lo)) = m.arr {
                if self.is_sym("[") {
                    self.pos += 1;
                    let idx = self
                        .parse_expr()
                        .ok()
                        .and_then(|e| self.eval_const_expr(&e))?;
                    let _ = self.eat_sym("]");
                    offset += (idx - lo) * elem_w as i64;
                    width = elem_w;
                    ty = elem;
                    continue;
                }
            }
            break;
        }
        if !any || offset < 0 {
            None
        } else {
            Some((offset as usize + width.max(1) as usize - 1, offset as usize))
        }
    }

    /// Declare one or more variables of a `typedef`'d type `alias`.
    fn parse_alias_decl(&mut self, ctx: &mut ModuleBodyCtx, alias: String) {
        let (w, enum_signed, enum_two_state) = match self.enums.get(&alias) {
            Some(e) => (e.width, e.is_signed, e.is_two_state),
            None => return,
        };
        // Struct types (and aliases of packed struct arrays) need their
        // declarators handled here: a dimension written *before* the variable
        // name (`word [2] array;`) is an unpacked dimension, not a packed
        // range, so `parse_signal_decl` would lose the name.
        let struct_array_alias = self.struct_array_vars.get(&alias).cloned();
        if self.structs.contains_key(&alias) || struct_array_alias.is_some() {
            self.pos += 1;
            let (elem_ty, elem_w, base_lo, base_depth) =
                match struct_array_alias {
                    Some((t, ew, l, d)) => (t, ew, l, d.max(1)),
                    None => (alias.clone(), w, 0, 1),
                };
            let mut lead_lo = 0i64;
            let mut lead_depth = 1usize;
            let mut lead_dim2: Option<(i64, usize)> = None;
            if self.is_sym("[") {
                let (l, d) = self.parse_array_dim();
                lead_lo = l;
                lead_depth = d.max(1);
                if self.is_sym("[") {
                    let (l2, d2) = self.parse_array_dim();
                    lead_dim2 = Some((l2, d2.max(1)));
                    lead_depth = lead_depth.saturating_mul(d2.max(1));
                }
                while self.is_sym("[") {
                    self.skip_brackets();
                }
            }
            loop {
                let Ok(name) = self.expect_ident() else {
                    break;
                };
                if let Some((l2, d2)) = lead_dim2 {
                    let d1 = lead_depth / d2.max(1);
                    self.struct_array_2d_dims
                        .insert(name.clone(), (lead_lo, d1, l2, d2, elem_w));
                }
                let mut lo = if lead_depth > 1 { lead_lo } else { base_lo };
                let mut depth = base_depth * lead_depth;
                if self.is_sym("[") {
                    let (l, d) = self.parse_array_dim();
                    lo = l;
                    depth = depth.saturating_mul(d.max(1));
                    while self.is_sym("[") {
                        self.skip_brackets();
                    }
                }
                if self.eat_sym("=") {
                    let _ = self.parse_expr();
                }
                if depth > 1 {
                    // Flatten to one packed signal so `name[i].member` is a
                    // plain bit range of that signal.
                    self.struct_array_vars
                        .insert(name.clone(), (elem_ty.clone(), elem_w, lo, depth));
                    Self::upsert_signal(
                        &mut ctx.signals,
                        &mut self.known_signals,
                        SignalDecl {
                            name,
                            width: elem_w.saturating_mul(depth as u32),
                            is_input: false,
                            is_output: false,
                            type_name: alias.clone(),
                            is_signed: false,
                            is_two_state: false,
                            default_expr: None,
                        },
                        true,
                    );
                } else {
                    Self::upsert_signal(
                        &mut ctx.signals,
                        &mut self.known_signals,
                        SignalDecl {
                            name: name.clone(),
                            width: elem_w,
                            is_input: false,
                            is_output: false,
                            type_name: alias.clone(),
                            is_signed: false,
                            is_two_state: false,
                            default_expr: None,
                        },
                        false,
                    );
                    self.struct_vars.insert(name, alias.clone());
                }
                if !self.eat_sym(",") {
                    break;
                }
            }
            let _ = self.eat_sym(";");
            return;
        }
        let before = ctx.signals.len();
        self.parse_signal_decl(
            &mut ctx.signals,
            &mut ctx.arrays,
            Some(&mut ctx.processes),
            false,
            false,
            Some(w),
        );
        // Keep the alias name so enum decoding still recognises it.
        for sig in &mut ctx.signals[before..] {
            sig.type_name = alias.clone();
            sig.is_signed = enum_signed;
            sig.is_two_state = enum_two_state;
            self.enum_var_names.insert(sig.name.clone());
        }
    }

    fn parse_signal_decl(
        &mut self,
        signals: &mut Vec<SignalDecl>,
        arrays: &mut Vec<ArrayDecl>,
        mut processes: Option<&mut Vec<ProcProcess>>,
        is_input: bool,
        is_output: bool,
        forced_width: Option<u32>,
    ) {
        let decl_line = self.cur_line();
        let mut type_kw = self
            .next()
            .map(|t| match t.kind {
                TokKind::Ident(s) => s,
                _ => "logic".to_string(),
            })
            .unwrap_or_else(|| "logic".to_string());
        let is_net = type_kw == "wire";
        if matches!(type_kw.as_str(), "wire" | "var") {
            if let Some(TokKind::Ident(inner_ty)) = self.peek().map(|t| t.kind.clone()) {
                if matches!(
                    inner_ty.as_str(),
                        "logic" | "reg" | "bit" | "int" | "integer" | "byte" | "shortint"
                        | "longint" | "time" | "real" | "realtime" | "shortreal"
                ) {
                    type_kw = inner_ty;
                    self.pos += 1;
                }
            }
        }
        let (default_width, default_signed) = integral_type_properties(&type_kw);
        let mut is_signed = default_signed;
        while self.is_kw("signed") || self.is_kw("unsigned") {
            is_signed = self.is_kw("signed");
            self.pos += 1;
        }
        let has_explicit_range = self.is_sym("[");
        let mut packed_elem: Option<(u32, i64)> = None;
        let mut packed_dims_chain: Vec<(i64, i64, u32)> = Vec::new();
        let mut packed_lo = 0i64;
        let mut packed_bounds: Option<(i64, i64)> = None;
        let width = if let Some(fw) = forced_width {
            // Alias declarators (`vector [2:0] l;`) may add packed dimensions
            // on top of the aliased type's width.
            let mut w = fw;
            while self.is_sym("[") {
                let d = self.parse_range_width();
                w = w.saturating_mul(d.max(1));
            }
            w
        } else if default_width != 0 {
            while self.is_sym("[") {
                self.parse_range_width();
            }
            default_width
        } else if has_explicit_range {
            let (w0, lo0, left0, right0) = self.parse_range_width_and_bounds();
            packed_lo = lo0;
            packed_bounds = Some((left0, right0));
            let mut raw_dims = vec![(left0, right0, w0)];
            let mut w = w0;
            let mut trailing = 1u32;
            let mut extra_dim = false;
            while self.is_sym("[") {
                let (d, _lo_i, li, ri) = self.parse_range_width_and_bounds();
                raw_dims.push((li, ri, d));
                w = w.saturating_mul(d.max(1));
                trailing = trailing.saturating_mul(d.max(1));
                extra_dim = true;
            }
            if extra_dim {
                packed_elem = Some((trailing, lo0));
                let mut acc = 1u32;
                let mut chain = vec![(0i64, 0i64, 1u32); raw_dims.len()];
                for idx in (0..raw_dims.len()).rev() {
                    let (li, ri, di) = raw_dims[idx];
                    chain[idx] = (li, ri, acc);
                    acc = acc.saturating_mul(di.max(1));
                }
                packed_dims_chain = chain;
            }
            w
        } else {
            1
        };
        loop {
            if let Ok(name) = self.expect_ident() {
                if self.is_sym("[") {
                    let (lo_idx, depth, left_idx, right_idx, is_queue, max_len) =
                        self.parse_array_dim_full();
                    let is_dynamic = depth == 0 || is_queue;
                    let (dim2_lo, dim2_depth) = if self.is_sym("[") {
                        self.parse_array_dim()
                    } else {
                        (0, 0)
                    };
                    while self.is_sym("[") {
                        self.skip_brackets();
                    }
                    let array_init_expr = if self.eat_sym("=") {
                        self.parse_expr().ok()
                    } else {
                        None
                    };
                    self.known_arrays.insert(name.clone());
                    self.array_dims.insert(
                        name.clone(),
                        (lo_idx, depth, dim2_lo, dim2_depth, is_dynamic),
                    );
                    self.array_packed_dims
                        .insert(name.clone(), (packed_lo, width));
                    arrays.push(ArrayDecl {
                        name: name.clone(),
                        elem_width: width,
                        depth,
                        is_dynamic,
                        lo_idx,
                        dim2_lo,
                        dim2_depth,
                        is_signed,
                        is_real: matches!(type_kw.as_str(), "real" | "realtime" | "shortreal"),
                        is_queue,
                        max_len,
                        is_string: type_kw == "string",
                        left_idx,
                        right_idx,
                        is_two_state: matches!(
                            type_kw.as_str(),
                            "bit" | "byte" | "shortint" | "int" | "longint"
                        ),
                    });
                    if let Some(init_expr) = array_init_expr {
                        if let Some(ref mut procs) = processes {
                            self.record_line(decl_line);
                            procs.push(ProcProcess::VarInit {
                                body: vec![ProcStmt::BlockingAssign {
                                    target: AssignTarget::Signal(name),
                                    expr: init_expr,
                                    line: decl_line,
                                }],
                                line: decl_line,
                            });
                        }
                    }
                } else {
                    let is_two_state = matches!(
                        type_kw.as_str(),
                        "bit" | "byte" | "shortint" | "int" | "longint" | "real" | "realtime" | "shortreal"
                    );
                    if packed_lo != 0 {
                        self.signal_lsb.insert(name.clone(), packed_lo);
                    }
                    if let Some((pl, pr)) = packed_bounds {
                        self.signal_ranges.insert(name.clone(), (pl, pr));
                    }
                    Self::upsert_signal(
                        signals,
                        &mut self.known_signals,
                        SignalDecl {
                            name: name.clone(),
                            width,
                            is_input,
                            is_output,
                            type_name: type_kw.clone(),
                            is_signed,
                            is_two_state,
                            default_expr: None,
                        },
                        has_explicit_range || type_kw == "int" || type_kw == "integer",
                    );
                    if let Some((ew, lo)) = packed_elem {
                        self.packed_array_sigs
                            .insert(name.clone(), (ew, width, lo));
                    }
                    if !packed_dims_chain.is_empty() {
                        self.packed_dims_sigs
                            .insert(name.clone(), packed_dims_chain.clone());
                    }
                    if self.eat_sym("=") {
                        if let Ok(expr) = self.parse_expr() {
                            if let Some(ref mut procs) = processes {
                                self.record_line(decl_line);
                                if is_net {
                                    procs.push(ProcProcess::ContinuousAssign {
                                        target: AssignTarget::Signal(name),
                                        expr,
                                        line: decl_line,
                                    });
                                } else {
                                    procs.push(ProcProcess::VarInit {
                                        body: vec![ProcStmt::BlockingAssign {
                                            target: AssignTarget::Signal(name),
                                            expr,
                                            line: decl_line,
                                        }],
                                        line: decl_line,
                                    });
                                }
                            }
                        }
                    }
                }
            }
            if !self.eat_sym(",") {
                break;
            }
        }
        let _ = self.eat_sym(";");
    }

    fn parse_enum_vars(&mut self, enum_name: &str, width: u32, signals: &mut Vec<SignalDecl>) {
        self.pos += 1; // enum type name
        loop {
            if let Ok(name) = self.expect_ident() {
                self.known_signals.insert(name.clone());
                signals.push(SignalDecl {
                    name,
                    width,
                    is_input: false,
                    is_output: false,
                    type_name: enum_name.to_string(),
                    is_signed: false,
                    is_two_state: false,
                    default_expr: None,
                });
            }
            if !self.eat_sym(",") {
                break;
            }
        }
        let _ = self.eat_sym(";");
    }

    /// Like `parse_range_width`, but also returns the lower index of the
    /// dimension (for mapping a packed-array element index onto bit offsets).
    fn parse_range_width_and_bounds(&mut self) -> (u32, i64, i64, i64) {
        if !self.eat_sym("[") {
            return (1, 0, 0, 0);
        }
        if self.eat_sym("]") {
            if self.pending_compile_error.is_none() {
                self.pending_compile_error = Some(format!(
                    "Line {}: empty packed dimension [] is not allowed",
                    self.cur_line()
                ));
            }
            return (1, 0, 0, 0);
        }
        if matches!(self.peek().map(|t| &t.kind), Some(TokKind::SysIdent(s)) if s == "$") {
            self.pos += 1;
            let _ = self.eat_sym("]");
            if self.pending_compile_error.is_none() {
                self.pending_compile_error = Some(format!(
                    "Line {}: queue dimension [$] is not allowed in packed range",
                    self.cur_line()
                ));
            }
            return (1, 0, 0, 0);
        }
        let msb = self
            .parse_expr()
            .ok()
            .and_then(|e| self.eval_const_expr(&e))
            .unwrap_or(0);
        if self.eat_sym(":") {
            let lsb = self
                .parse_expr()
                .ok()
                .and_then(|e| self.eval_const_expr(&e))
                .unwrap_or(0);
            let _ = self.eat_sym("]");
            (((msb - lsb).abs() + 1).clamp(1, 65536) as u32, msb.min(lsb), msb, lsb)
        } else {
            let _ = self.eat_sym("]");
            if self.pending_compile_error.is_none() {
                self.pending_compile_error = Some(format!(
                    "Line {}: packed dimension must specify [msb:lsb] range",
                    self.cur_line()
                ));
            }
            (1, msb, msb, msb)
        }
    }

    fn parse_range_width_and_lo(&mut self) -> (u32, i64) {
        let (w, lo, _, _) = self.parse_range_width_and_bounds();
        (w, lo)
    }

    fn parse_range_width(&mut self) -> u32 {
        self.parse_range_width_and_bounds().0
    }

    fn parse_array_dim_full(&mut self) -> (i64, usize, i64, i64, bool, Option<usize>) {
        if !self.eat_sym("[") {
            return (0, 1, 0, 0, false, None);
        }
        // Dynamic array `[]`.
        if self.eat_sym("]") {
            return (0, 0, 0, -1, false, None);
        }
        // Queue dimension `[$]` or bounded `[$:N]`.
        if matches!(self.peek().map(|t| &t.kind), Some(TokKind::SysIdent(s)) if s == "$") {
            self.pos += 1;
            let max_len = if self.eat_sym(":") {
                let bound = self
                    .parse_expr()
                    .ok()
                    .and_then(|e| self.eval_const_expr(&e))
                    .unwrap_or(0);
                Some((bound + 1).max(1) as usize)
            } else {
                None
            };
            let _ = self.eat_sym("]");
            return (0, 0, 0, -1, true, max_len);
        }
        let first = self
            .parse_expr()
            .ok()
            .and_then(|e| self.eval_const_expr(&e))
            .unwrap_or(0);
        if self.eat_sym(":") {
            let second = self
                .parse_expr()
                .ok()
                .and_then(|e| self.eval_const_expr(&e))
                .unwrap_or(15);
            let _ = self.eat_sym("]");
            let lo = first.min(second);
            let depth = ((first - second).abs() + 1).max(1) as usize;
            (lo, depth, first, second, false, None)
        } else {
            let _ = self.eat_sym("]");
            if first <= 0 {
                self.pending_error
                    .get_or_insert_with(|| "Array dimension size must be positive".to_string());
            }
            let d = first.max(1) as usize;
            (0, d, 0, (d as i64) - 1, false, None)
        }
    }

    fn parse_array_dim(&mut self) -> (i64, usize) {
        let (lo, depth, _, _, _, _) = self.parse_array_dim_full();
        (lo, depth)
    }

    fn skip_brackets(&mut self) {
        if !self.eat_sym("[") {
            return;
        }
        let mut depth = 1usize;
        while let Some(t) = self.next() {
            match &t.kind {
                TokKind::Sym(s) if s == "[" => depth += 1,
                TokKind::Sym(s) if s == "]" => {
                    depth -= 1;
                    if depth == 0 {
                        break;
                    }
                }
                _ => {}
            }
        }
    }

    fn try_parse_instantiations(&mut self) -> Vec<ModuleInstantiation> {
        let save = self.pos;
        let line = self.cur_line();
        let Some(mod_type) = self.next().and_then(|t| match t.kind {
            TokKind::Ident(s) => Some(s),
            _ => None,
        }) else {
            self.pos = save;
            return Vec::new();
        };

        let mut param_overrides = BTreeMap::new();
        let mut real_param_overrides = BTreeMap::new();
        let mut positional_param_overrides = Vec::new();
        if self.eat_sym("#") {
            if !self.eat_sym("(") {
                self.pos = save;
                return Vec::new();
            }
            while let Some(_) = self.peek() {
                if self.eat_sym(")") {
                    break;
                }
                if self.eat_sym(".") {
                    if let Ok(pname) = self.expect_ident() {
                        if self.eat_sym("(") {
                            if let Ok(expr) = self.parse_expr() {
                                if self.is_const_real_expr(&expr) {
                                    if let Some(rf) = self.eval_const_real(&expr) {
                                        real_param_overrides.insert(pname.clone(), rf);
                                    }
                                }
                                if let Some(v) = self.eval_const_expr(&expr) {
                                    param_overrides.insert(pname, v);
                                }
                            }
                            let _ = self.eat_sym(")");
                        }
                    }
                } else if let Ok(expr) = self.parse_expr() {
                    if let Some(v) = self.eval_const_expr(&expr) {
                        positional_param_overrides.push(v);
                    }
                } else {
                    self.pos += 1;
                }
                let _ = self.eat_sym(",");
            }
        }

        let inst_name = match self.next() {
            Some(Tok {
                kind: TokKind::Ident(s),
                ..
            }) => s,
            _ => {
                self.pos = save;
                return Vec::new();
            }
        };

        let inst_range = if self.is_sym("[") {
            Some(self.parse_array_dim())
        } else {
            None
        };
        let mut port_connections = BTreeMap::new();
        let mut expr_port_connections = BTreeMap::new();
        let mut positional_ports = Vec::new();
        let mut wildcard_ports = false;
        let mut unconnected_ports = Vec::new();
        if self.eat_sym("(") {
            while let Some(_) = self.peek() {
                if self.eat_sym(")") {
                    break;
                }
                if self.is_sym(".")
                    && matches!(self.peek_n(1).map(|t| &t.kind), Some(TokKind::Sym(s)) if s == "*")
                {
                    self.pos += 2;
                    wildcard_ports = true;
                } else if self.eat_sym(".") {
                    if let Ok(port_name) = self.expect_ident() {
                        if self.eat_sym("(") {
                            if self.is_sym(")") {
                                unconnected_ports.push(port_name);
                            } else if let Ok(expr) = self.parse_expr() {
                                if let ProcExpr::Ident(sig_name) = &expr {
                                    port_connections.insert(port_name, sig_name.clone());
                                } else {
                                    expr_port_connections.insert(port_name, expr);
                                }
                            }
                            let _ = self.eat_sym(")");
                        } else {
                            // Implicit `.name` connection requires `name` to exist in enclosing scope.
                            if !self.known_signals.contains(&port_name)
                                && !self.known_arrays.contains(&port_name)
                                && !self.constants.contains_key(&port_name)
                                && !self.genvars.contains(&port_name)
                                && self.pending_compile_error.is_none()
                            {
                                self.pending_compile_error = Some(format!(
                                    "Line {}: implicit port connection '.{port_name}' has no matching declaration",
                                    self.cur_line()
                                ));
                            }
                            port_connections.insert(port_name.clone(), port_name);
                        }
                    }
                } else if self.is_sym(",") {
                    positional_ports.push(None);
                } else if let Ok(expr) = self.parse_expr() {
                    positional_ports.push(Some(expr));
                } else {
                    self.pos += 1;
                }
                let _ = self.eat_sym(",");
            }
            let _ = self.eat_sym(";");
        } else if self.known_modules.contains(&mod_type) && self.eat_sym(";") {
            // Portless module instantiation or instance array (e.g. `dut inst[4];`)
        } else {
            self.pos = save;
            return Vec::new();
        }

        if self.unit_end_keyword == "endprogram" && self.pending_compile_error.is_none() {
            self.pending_compile_error = Some(format!(
                "Line {}: module instantiation '{mod_type}' is not allowed inside a program block",
                self.cur_line()
            ));
        }
        if let Some((lo, depth)) = inst_range {
            self.instance_arrays.insert(inst_name.clone());
            (0..depth)
                .map(|idx| ModuleInstantiation {
                    module_type: mod_type.clone(),
                    instance_name: format!("{inst_name}[{}]", lo + idx as i64),
                    param_overrides: param_overrides.clone(),
                    real_param_overrides: real_param_overrides.clone(),
                    positional_param_overrides: positional_param_overrides.clone(),
                    port_connections: port_connections.clone(),
                    expr_port_connections: expr_port_connections.clone(),
                    positional_ports: positional_ports.clone(),
                    wildcard_ports,
                    unconnected_ports: unconnected_ports.clone(),
                    array_slice: Some((idx, depth)),
                    line,
                })
                .collect()
        } else {
            vec![ModuleInstantiation {
                module_type: mod_type,
                instance_name: inst_name,
                param_overrides,
                real_param_overrides,
                positional_param_overrides,
                port_connections,
                expr_port_connections,
                positional_ports,
                wildcard_ports,
                unconnected_ports,
                array_slice: None,
                line,
            }]
        }
    }

    /// Parse an event identifier, preserving any `package::` scope qualifier.
    fn parse_event_name(&mut self) -> Option<String> {
        let mut name = self.expect_ident().ok()?;
        while self.is_sym(":")
            && matches!(self.peek_n(1).map(|t| &t.kind), Some(TokKind::Sym(s)) if s == ":")
        {
            self.pos += 2;
            let seg = self.expect_ident().ok()?;
            name.push_str("::");
            name.push_str(&seg);
        }
        Some(name)
    }

    fn parse_sensitivity_list(&mut self) -> Result<Vec<(String, EdgeKind)>, String> {
        let mut sens = Vec::new();
        let _ = self.eat_sym("@");
        if self.eat_sym("*") {
            return Ok(sens);
        }
        if !self.eat_sym("(") {
            if let Some(sig) = self.parse_event_name() {
                sens.push((sig, EdgeKind::Any));
            }
            return Ok(sens);
        }
        if self.eat_sym("*") {
            let _ = self.eat_sym(")");
            return Ok(sens);
        }
        let mut paren_depth = 1usize;
        let mut pending_edge = EdgeKind::Any;
        while let Some(tok) = self.peek().cloned() {
            match &tok.kind {
                TokKind::Sym(s) if s == "(" => {
                    paren_depth += 1;
                    self.pos += 1;
                }
                TokKind::Sym(s) if s == ")" => {
                    paren_depth -= 1;
                    self.pos += 1;
                    if paren_depth == 0 {
                        break;
                    }
                }
                TokKind::Sym(s) if s == "[" => {
                    self.skip_brackets();
                }
                TokKind::Sym(s) if s == "," || s == "{" || s == "}" => {
                    if s == "," {
                        pending_edge = EdgeKind::Any;
                    }
                    self.pos += 1;
                }
                TokKind::Ident(kw) if kw == "or" => {
                    pending_edge = EdgeKind::Any;
                    self.pos += 1;
                }
                TokKind::Ident(kw) if kw == "posedge" => {
                    pending_edge = EdgeKind::Posedge;
                    self.pos += 1;
                }
                TokKind::Ident(kw) if kw == "negedge" => {
                    pending_edge = EdgeKind::Negedge;
                    self.pos += 1;
                }
                TokKind::Ident(kw) if kw == "edge" => {
                    pending_edge = EdgeKind::Edge;
                    self.pos += 1;
                }
                TokKind::Ident(sig) => {
                    let edge = std::mem::replace(&mut pending_edge, EdgeKind::Any);
                    let mut name = sig.clone();
                    self.pos += 1;
                    // `@(pkg::ev)` or `@(sub.i)` — consume `::` or `.member` qualifiers.
                    while self.is_sym(":")
                        && matches!(
                            self.peek_n(1).map(|t| &t.kind),
                            Some(TokKind::Sym(s)) if s == ":"
                        )
                    {
                        self.pos += 2;
                        if let Ok(seg) = self.expect_ident() {
                            name.push_str("::");
                            name.push_str(&seg);
                        }
                    }
                    while self.is_sym(".")
                        && matches!(self.peek_n(1).map(|t| &t.kind), Some(TokKind::Ident(_)))
                    {
                        self.pos += 1;
                        if let Ok(seg) = self.expect_ident() {
                            name.push('.');
                            name.push_str(&seg);
                        }
                    }
                    sens.push((name, edge));
                }
                _ => {
                    self.pos += 1;
                }
            }
        }
        Ok(sens)
    }

    fn parse_stmt_or_block(&mut self) -> Result<Vec<ProcStmt>, String> {
        if self.eat_kw("begin") {
            let block_name = if self.eat_sym(":") {
                self.expect_ident().ok()
            } else {
                None
            };
            if let Some(ref bn) = block_name {
                self.block_scope_stack.push(bn.clone());
                self.block_static_aliases.push(HashMap::new());
            }
            let mut body = Vec::new();
            while let Some(_) = self.peek() {
                if self.eat_kw("end") {
                    if self.eat_sym(":") {
                        let _ = self.next();
                    }
                    break;
                }
                if let Some(stmt) = self.parse_stmt()? {
                    body.push(stmt);
                }
            }
            if block_name.is_some() {
                self.block_scope_stack.pop();
                if let Some(aliases) = self.block_static_aliases.pop() {
                    for (local_n, scoped_n) in aliases {
                        rename_stmts(&mut body, &local_n, &scoped_n);
                    }
                }
            }
            Ok(body)
        } else if let Some(stmt) = self.parse_stmt()? {
            if let ProcStmt::Repeat {
                count_expr:
                    ProcExpr::Literal {
                        aval: 1,
                        bval: 0,
                        is_unsized_fill: false,
                        ..
                    },
                body,
                ..
            } = stmt
            {
                Ok(body)
            } else {
                Ok(vec![stmt])
            }
        } else {
            Ok(Vec::new())
        }
    }

    fn parse_stmt(&mut self) -> Result<Option<ProcStmt>, String> {
        let tok = match self.peek().cloned() {
            Some(t) => t,
            None => return Ok(None),
        };
        let line = tok.line;

        if self.eat_sym(";") {
            return Ok(None);
        }
        if self.is_kw("begin") {
            let mut stmts = self.parse_stmt_or_block()?;
            return Ok(if stmts.len() == 1 {
                Some(stmts.remove(0))
            } else {
                Some(ProcStmt::Repeat {
                    count_expr: ProcExpr::Literal {
                        aval: 1,
                        bval: 0,
                        width: 32,
                        is_unsized_fill: false,
                        is_signed: false,
                    },
                    body: stmts,
                    line,
                })
            });
        }

        // `fork ... join / join_any / join_none` block
        if self.eat_kw("fork") {
            if self.eat_sym(":") {
                let _ = self.next();
            }
            let mut branches: Vec<Vec<ProcStmt>> = Vec::new();
            let mut kind = ForkJoinKind::Join;
            while let Some(_) = self.peek() {
                if self.eat_kw("join") {
                    kind = ForkJoinKind::Join;
                    if self.eat_sym(":") {
                        let _ = self.next();
                    }
                    break;
                }
                if self.eat_kw("join_any") {
                    kind = ForkJoinKind::JoinAny;
                    if self.eat_sym(":") {
                        let _ = self.next();
                    }
                    break;
                }
                if self.eat_kw("join_none") {
                    kind = ForkJoinKind::JoinNone;
                    if self.eat_sym(":") {
                        let _ = self.next();
                    }
                    break;
                }
                if self.is_kw("begin") {
                    branches.push(self.parse_stmt_or_block()?);
                } else if let Some(st) = self.parse_stmt()? {
                    branches.push(vec![st]);
                }
            }
            return Ok(Some(ProcStmt::Fork {
                branches,
                kind,
                line,
            }));
        }

        // Event trigger: `-> ev;` or `->> ev;` (possibly `pkg::ev`).
        if self.eat_sym("->") || self.eat_sym("->>") {
            if let Some(ev_name) = self.parse_event_name() {
                let _ = self.eat_sym(";");
                self.record_line(line);
                return Ok(Some(ProcStmt::TriggerEvent { name: ev_name, line }));
            }
            let _ = self.eat_sym(";");
            return Ok(None);
        }

        // Prefix increment/decrement statements (`++i;` / `--i;`).
        if self.eat_sym("++") || self.eat_sym("--") {
            let is_inc = matches!(
                self.toks.get(self.pos.saturating_sub(1)).map(|t| &t.kind),
                Some(TokKind::Sym(s)) if s == "++"
            );
            let target = self.parse_assign_target()?;
            let _ = self.eat_sym(";");
            self.record_line(line);
            let lhs_expr = assign_target_to_expr(&target);
            return Ok(Some(ProcStmt::BlockingAssign {
                target,
                expr: ProcExpr::Binary {
                    op: if is_inc { BinaryOp::Add } else { BinaryOp::Sub },
                    lhs: Box::new(lhs_expr),
                    rhs: Box::new(ProcExpr::Literal {
                        aval: 1,
                        bval: 0,
                        width: 32,
                        is_unsized_fill: false,
                        is_signed: true,
                    }),
                },
                line,
            }));
        }

        // Postfix increment/decrement statements (`i++;` / `i--;`).
        if matches!(self.peek().map(|t| &t.kind), Some(TokKind::Ident(_)))
            && matches!(self.peek_n(1).map(|t| &t.kind), Some(TokKind::Sym(s)) if s == "++" || s == "--")
            && matches!(self.peek_n(2).map(|t| &t.kind), Some(TokKind::Sym(s)) if s == ";")
        {
            let name = self.expect_ident()?;
            let is_inc = self.eat_sym("++");
            if !is_inc {
                let _ = self.eat_sym("--");
            }
            let _ = self.eat_sym(";");
            self.record_line(line);
            return Ok(Some(ProcStmt::BlockingAssign {
                target: AssignTarget::Signal(name.clone()),
                expr: ProcExpr::Binary {
                    op: if is_inc { BinaryOp::Add } else { BinaryOp::Sub },
                    lhs: Box::new(ProcExpr::Ident(name)),
                    rhs: Box::new(ProcExpr::Literal {
                        aval: 1,
                        bval: 0,
                        width: 32,
                        is_unsized_fill: false,
                        is_signed: true,
                    }),
                },
                line,
            }));
        }

        // Procedural continuous assign / force / deassign / release / disable
        if self.eat_kw("release") {
            let name = self.expect_ident()?;
            let _ = self.eat_sym(";");
            self.record_line(line);
            return Ok(Some(ProcStmt::Release { name, line }));
        }
        if self.is_kw("assert") || self.is_kw("assume") {
            let _ = self.next();
            if self.eat_sym("#") {
                if matches!(self.peek().map(|t| &t.kind), Some(TokKind::Number(_))) {
                    self.pos += 1;
                }
            } else {
                let _ = self.eat_kw("final");
            }
            if self.eat_sym("(") {
                if let Ok(cond) = self.parse_expr() {
                    let _ = self.eat_sym(")");
                    let mut then_body = Vec::new();
                    let mut else_body = Vec::new();
                    if !self.eat_sym(";") {
                        if !self.is_kw("else") {
                            then_body = self.parse_stmt_or_block()?;
                        }
                        if self.eat_kw("else") {
                            else_body = self.parse_stmt_or_block()?;
                        }
                    }
                    if else_body.is_empty() {
                        else_body.push(ProcStmt::Display {
                            fmt: format!(
                                "ERROR: {}:{}: \n       Time: %0t  Scope: %m",
                                self.file_name, line
                            ),
                            args: vec![ProcExpr::TimeFn { is_realtime: false }],
                            line,
                        });
                    }
                    self.record_line(line);
                    return Ok(Some(ProcStmt::IfElse {
                        branch_id: 0,
                        cond,
                        then_body,
                        else_body,
                        line,
                    }));
                }
            }
        }
        if self.is_kw("wait")
            && matches!(self.peek_n(1).map(|t| &t.kind), Some(TokKind::Ident(s)) if s == "fork")
        {
            self.pos += 2;
            let _ = self.eat_sym(";");
            self.record_line(line);
            return Ok(Some(ProcStmt::WaitFork { line }));
        }
        if self.eat_kw("disable") {
            if self.eat_kw("fork") {
                let _ = self.eat_sym(";");
                self.record_line(line);
                return Ok(Some(ProcStmt::DisableFork { line }));
            }
            while let Some(t) = self.next() {
                if matches!(&t.kind, TokKind::Sym(s) if s == ";") {
                    break;
                }
            }
            return Ok(None);
        }
        if self.eat_kw("deassign") {
            while let Some(t) = self.next() {
                if matches!(&t.kind, TokKind::Sym(s) if s == ";") {
                    break;
                }
            }
            return Ok(None);
        }
        if self.eat_kw("force") {
            let target = self.parse_assign_target()?;
            let _ = self.eat_sym("=");
            let expr = self.parse_expr()?;
            let _ = self.eat_sym(";");
            self.record_line(line);
            return Ok(Some(ProcStmt::ForceAssign { target, expr, line }));
        }
        if self.eat_kw("assign") {
            let target = self.parse_assign_target()?;
            let _ = self.eat_sym("=");
            let expr = self.parse_expr()?;
            let _ = self.eat_sym(";");
            self.record_line(line);
            return Ok(Some(ProcStmt::BlockingAssign { target, expr, line }));
        }

        // Local procedural declarations inside initial / always / function / task blocks
        let has_storage_qual = (self.is_kw("static") || self.is_kw("automatic"))
            && matches!(
                self.peek_n(1).map(|t| &t.kind),
                Some(TokKind::Ident(k))
                    if matches!(
                        k.as_str(),
                        "int" | "integer" | "byte" | "shortint" | "longint" | "logic" | "reg"
                            | "bit" | "time" | "real" | "realtime" | "string" | "signed" | "unsigned"
                    )
            );
        if has_storage_qual
            || self.is_kw("int")
            || self.is_kw("integer")
            || self.is_kw("byte")
            || self.is_kw("shortint")
            || self.is_kw("longint")
            || self.is_kw("logic")
            || self.is_kw("reg")
            || self.is_kw("bit")
            || self.is_kw("time")
            || self.is_kw("real")
            || self.is_kw("realtime")
            || self.is_kw("shortreal")
            || self.is_kw("string")
            || self.is_kw("localparam")
            || (matches!(tok.kind, TokKind::Ident(ref tn) if self.classes.contains_key(tn) || self.array_typedefs.contains_key(tn) || self.enums.contains_key(tn))
                && matches!(self.peek_n(1).map(|t| &t.kind), Some(TokKind::Ident(_))))
        {
            let is_static_decl = self.eat_kw("static");
            let _ = self.eat_kw("automatic");
            let is_lp = self.is_kw("localparam");
            let is_string = self.is_kw("string");
            let type_kw = match self.next().map(|t| t.kind) {
                Some(TokKind::Ident(s)) => s,
                _ => "logic".to_string(),
            };
            let arr_td = self.array_typedefs.get(&type_kw).copied();
            let enum_td = self.enums.get(&type_kw).cloned();
            let (def_w, mut is_signed) = integral_type_properties(&type_kw);
            let is_two_state = matches!(
                type_kw.as_str(),
                "bit" | "byte" | "shortint" | "int" | "longint"
            ) || arr_td.map(|t| t.2).unwrap_or(false)
                || enum_td.as_ref().map(|e| e.is_two_state).unwrap_or(false);
            if let Some(ref e) = enum_td {
                is_signed = e.is_signed;
            }
            while self.is_kw("signed") || self.is_kw("unsigned") || self.is_kw("automatic") {
                if self.is_kw("signed") {
                    is_signed = true;
                } else if self.is_kw("unsigned") {
                    is_signed = false;
                }
                self.pos += 1;
            }
            let width = if let Some(td) = arr_td {
                td.0
            } else if let Some(ref e) = enum_td {
                e.width
            } else if self.is_sym("[") {
                self.parse_range_width()
            } else if def_w != 0 {
                def_w
            } else {
                1
            };
            let mut stmts = Vec::new();
            loop {
                if let Ok(vname) = self.expect_ident() {
                    if let Some(td) = arr_td {
                        self.known_arrays.insert(vname.clone());
                        self.pending_local_arrays.push(ArrayDecl {
                            name: vname.clone(),
                            elem_width: td.0,
                            depth: td.6,
                            is_dynamic: td.9,
                            lo_idx: td.5,
                            dim2_lo: 0,
                            dim2_depth: 0,
                            is_signed: td.1,
                            is_real: td.3,
                            is_queue: td.10,
                            max_len: td.11,
                            is_string: td.4,
                            left_idx: td.7,
                            right_idx: td.8,
                            is_two_state: td.2,
                        });
                    } else if self.is_sym("[") {
                        let (lo_idx, depth, left_idx, right_idx, is_queue, max_len) =
                            self.parse_array_dim_full();
                        while self.is_sym("[") {
                            self.skip_brackets();
                        }
                        self.known_arrays.insert(vname.clone());
                        self.pending_local_arrays.push(ArrayDecl {
                            name: vname.clone(),
                            elem_width: width,
                            depth,
                            is_dynamic: depth == 0 || is_queue,
                            lo_idx,
                            dim2_lo: 0,
                            dim2_depth: 0,
                            is_signed,
                            is_real: matches!(type_kw.as_str(), "real" | "realtime" | "shortreal"),
                            is_queue,
                            max_len,
                            is_string,
                            left_idx,
                            right_idx,
                            is_two_state: matches!(
                                type_kw.as_str(),
                                "bit" | "byte" | "shortint" | "int" | "longint"
                            ),
                        });
                    }
                    self.known_signals.insert(vname.clone());
                    if self.classes.contains_key(&type_kw) {
                        self.class_vars.insert(vname.clone(), type_kw.clone());
                    }
                    if is_string {
                        self.local_strings.push(vname.clone());
                    }
                    let init_expr = if self.eat_sym("=") {
                        self.parse_expr().ok()
                    } else {
                        None
                    };
                    if is_lp {
                        if let Some(ref expr) = init_expr {
                            if let Some(v) = self.eval_const_expr(expr) {
                                self.constants.insert(vname, v);
                            }
                        }
                    } else if is_static_decl && !self.block_scope_stack.is_empty() {
                        let scoped_name =
                            format!("{}.{}", self.block_scope_stack.join("."), vname);
                        self.known_signals.insert(scoped_name.clone());
                        if let Some(aliases) = self.block_static_aliases.last_mut() {
                            aliases.insert(vname, scoped_name.clone());
                        }
                        self.pending_static_vars.push((
                            SignalDecl {
                                name: scoped_name,
                                width,
                                is_input: false,
                                is_output: false,
                                type_name: type_kw.clone(),
                                is_signed,
                                is_two_state,
                                default_expr: None,
                            },
                            init_expr,
                            line,
                        ));
                    } else if !is_lp && !is_static_decl && !is_string && !self.classes.contains_key(&type_kw) {
                        self.pending_local_signals.push(SignalDecl {
                            name: vname.clone(),
                            width,
                            is_input: false,
                            is_output: false,
                            type_name: type_kw.clone(),
                            is_signed,
                            is_two_state,
                            default_expr: None,
                        });
                        if let Some(expr) = init_expr {
                            stmts.push(ProcStmt::BlockingAssign {
                                target: AssignTarget::Signal(vname),
                                expr,
                                line,
                            });
                        }
                    } else if let Some(expr) = init_expr {
                        stmts.push(ProcStmt::BlockingAssign {
                            target: AssignTarget::Signal(vname),
                            expr,
                            line,
                        });
                    }
                } else {
                    break;
                }
                if !self.eat_sym(",") {
                    break;
                }
            }
            let _ = self.eat_sym(";");
            if stmts.is_empty() {
                return Ok(None);
            } else if stmts.len() == 1 {
                return Ok(Some(stmts.remove(0)));
            } else {
                return Ok(Some(ProcStmt::Repeat {
                    count_expr: ProcExpr::Literal {
                        aval: 1,
                        bval: 0,
                        width: 32,
                        is_unsized_fill: false,
                        is_signed: false,
                    },
                    body: stmts,
                    line,
                }));
            }
        }

        if self.eat_kw("return") {
            let expr = if !self.is_sym(";") {
                Some(self.parse_expr()?)
            } else {
                None
            };
            let _ = self.eat_sym(";");
            self.record_line(line);
            return Ok(Some(ProcStmt::Return(expr)));
        }

        // #delay
        if self.eat_sym("#") {
            let (ticks, is_ps) = self.parse_delay_ticks()?;
            self.record_line(line);
            let delay_stmt = if is_ps {
                ProcStmt::DelayPs { delay_ps: ticks, line }
            } else {
                ProcStmt::Delay { ticks, line }
            };
            if self.eat_sym(";")
                || self.is_kw("end")
                || self.is_kw("else")
                || self.is_kw("endcase")
                || self.is_kw("endfunction")
                || self.is_kw("endtask")
            {
                return Ok(Some(delay_stmt));
            }
            if let Some(next_stmt) = self.parse_stmt()? {
                return Ok(Some(ProcStmt::Repeat {
                    count_expr: ProcExpr::Literal {
                        aval: 1,
                        bval: 0,
                        width: 32,
                        is_unsized_fill: false,
                        is_signed: false,
                    },
                    body: vec![delay_stmt, next_stmt],
                    line,
                }));
            }
            return Ok(Some(delay_stmt));
        }

        // @(posedge clk) [optional attached statement;]
        if self.is_sym("@") {
            let sens = self.parse_sensitivity_list()?;
            self.record_line(line);
            let wait_stmt = ProcStmt::WaitEvent { sens, line };
            if self.eat_sym(";") {
                return Ok(Some(wait_stmt));
            }
            if let Some(next_stmt) = self.parse_stmt()? {
                return Ok(Some(ProcStmt::Repeat {
                    count_expr: ProcExpr::Literal {
                        aval: 1,
                        bval: 0,
                        width: 32,
                        is_unsized_fill: false,
                        is_signed: false,
                    },
                    body: vec![wait_stmt, next_stmt],
                    line,
                }));
            }
            return Ok(Some(wait_stmt));
        }

        if (self.is_kw("unique") || self.is_kw("unique0") || self.is_kw("priority"))
            && matches!(
                self.peek_n(1).map(|t| &t.kind),
                Some(TokKind::Ident(k)) if matches!(k.as_str(), "if" | "case" | "casez" | "casex")
            )
        {
            self.pos += 1;
        }

        if self.eat_kw("if") {
            let _ = self.eat_sym("(");
            let cond = self.parse_expr()?;
            let _ = self.eat_sym(")");
            self.record_line(line);
            let then_body = self.parse_stmt_or_block()?;
            let else_body = if self.eat_kw("else") {
                self.parse_stmt_or_block()?
            } else {
                Vec::new()
            };
            let branch_id = self.next_branch_id;
            self.next_branch_id += 1;
            self.branch_decls.push(CoverageBranchDecl {
                id: branch_id,
                line,
                expression: format!("if line {line}"),
                arm_names: vec!["TRUE".into(), "FALSE".into()],
            });
            return Ok(Some(ProcStmt::IfElse {
                branch_id,
                cond,
                then_body,
                else_body,
                line,
            }));
        }

        let case_kind = if self.eat_kw("casez") {
            Some(CaseKind::Casez)
        } else if self.eat_kw("casex") {
            Some(CaseKind::Casex)
        } else if self.eat_kw("case") {
            Some(CaseKind::Normal)
        } else {
            None
        };
        if let Some(kind) = case_kind {
            let _ = self.eat_sym("(");
            let expr = self.parse_expr()?;
            let _ = self.eat_sym(")");
            self.record_line(line);
            let mut arms = Vec::new();
            let mut arm_names = Vec::new();
            while let Some(_) = self.peek() {
                if self.eat_kw("endcase") {
                    break;
                }
                if self.eat_kw("default") {
                    let _ = self.eat_sym(":");
                    arm_names.push("default".into());
                    let body = self.parse_stmt_or_block()?;
                    arms.push((None, body));
                } else {
                    let mut item_exprs = Vec::new();
                    loop {
                        item_exprs.push(self.parse_expr()?);
                        if !self.eat_sym(",") {
                            break;
                        }
                    }
                    let _ = self.eat_sym(":");
                    let body = self.parse_stmt_or_block()?;
                    for item_e in item_exprs {
                        arm_names.push(format!("{:?}", item_e));
                        arms.push((Some(item_e), body.clone()));
                    }
                }
            }
            let branch_id = self.next_branch_id;
            self.next_branch_id += 1;
            self.branch_decls.push(CoverageBranchDecl {
                id: branch_id,
                line,
                expression: format!("case line {line}"),
                arm_names,
            });
            return Ok(Some(ProcStmt::Case {
                branch_id,
                kind,
                expr,
                arms,
                line,
            }));
        }

        if self.eat_kw("repeat") {
            let _ = self.eat_sym("(");
            let count_expr = self.parse_expr()?;
            let _ = self.eat_sym(")");
            self.record_line(line);
            let body = self.parse_stmt_or_block()?;
            return Ok(Some(ProcStmt::Repeat {
                count_expr,
                body,
                line,
            }));
        }

        if self.eat_kw("while") {
            let _ = self.eat_sym("(");
            let cond = self.parse_expr()?;
            let _ = self.eat_sym(")");
            self.record_line(line);
            let body = self.parse_stmt_or_block()?;
            return Ok(Some(ProcStmt::WhileWait { cond, body, line }));
        }

        // `foreach (arr[i])` / `foreach (arr[i, j])`: desugared into loops over
        // the array's declared index range (or its current size if dynamic).
        if self.eat_kw("foreach") {
            let _ = self.eat_sym("(");
            let arr = self.expect_ident()?;
            let mut idx_names: Vec<String> = Vec::new();
            if self.eat_sym("[") {
                loop {
                    if let Ok(n) = self.expect_ident() {
                        idx_names.push(n);
                    }
                    if self.eat_sym(",") {
                        continue;
                    }
                    break;
                }
                let _ = self.eat_sym("]");
            }
            let _ = self.eat_sym(")");
            self.record_line(line);
            let body = self.parse_stmt_or_block()?;
            if idx_names.is_empty() {
                idx_names.push("__foreach_idx".to_string());
            }
            let (lo1, depth1, lo2, depth2, dynamic) = self
                .array_dims
                .get(&arr)
                .cloned()
                .unwrap_or((0, 1, 0, 0, false));
            let packed_dim = self.array_packed_dims.get(&arr).copied();
            let lit = |v: i64| ProcExpr::Literal {
                aval: v as u64,
                bval: 0,
                width: 32,
                is_unsized_fill: false,
                is_signed: true,
            };
            let mut stmt = ProcStmt::Repeat {
                count_expr: lit(1),
                body,
                line,
            };
            let packed_idx_name = if idx_names.len() >= 3 && depth2 > 0 {
                Some(idx_names[2].clone())
            } else if idx_names.len() == 2 && depth2 == 0 {
                packed_dim.filter(|&(_, w)| w > 1).map(|_| idx_names[1].clone())
            } else {
                None
            };
            if let Some(iv) = packed_idx_name {
                let (plo, pw) = packed_dim.unwrap_or((0, 1));
                let pw_i = pw.max(1) as i64;
                stmt = ProcStmt::ForLoop {
                    init_var: iv.clone(),
                    start_expr: lit(plo),
                    cond_expr: ProcExpr::Binary {
                        op: BinaryOp::Le,
                        lhs: Box::new(ProcExpr::Ident(iv)),
                        rhs: Box::new(lit(plo + pw_i - 1)),
                    },
                    step_delta: 1,
                    step_expr: None,
                    body: vec![stmt],
                    line,
                };
            }
            if idx_names.len() >= 2 && depth2 > 0 {
                let iv = idx_names[1].clone();
                stmt = ProcStmt::ForLoop {
                    init_var: iv.clone(),
                    start_expr: lit(lo2),
                    cond_expr: ProcExpr::Binary {
                        op: BinaryOp::Le,
                        lhs: Box::new(ProcExpr::Ident(iv)),
                        rhs: Box::new(lit(lo2 + depth2 as i64 - 1)),
                    },
                    step_delta: 1,
                    step_expr: None,
                    body: vec![stmt],
                    line,
                };
            }
            let iv = idx_names[0].clone();
            let cond = if dynamic {
                ProcExpr::Binary {
                    op: BinaryOp::Lt,
                    lhs: Box::new(ProcExpr::Ident(iv.clone())),
                    rhs: Box::new(ProcExpr::Call {
                        name: format!("{arr}.size"),
                        args: Vec::new(),
                    }),
                }
            } else {
                ProcExpr::Binary {
                    op: BinaryOp::Le,
                    lhs: Box::new(ProcExpr::Ident(iv.clone())),
                    rhs: Box::new(lit(lo1 + depth1.max(1) as i64 - 1)),
                }
            };
            stmt = ProcStmt::ForLoop {
                init_var: iv,
                start_expr: lit(if dynamic { 0 } else { lo1 }),
                cond_expr: cond,
                step_delta: 1,
                step_expr: None,
                body: vec![stmt],
                line,
            };
            return Ok(Some(stmt));
        }

        if self.eat_kw("for") {
            let _ = self.eat_sym("(");
            let declared = self.is_kw("int")
                || self.is_kw("integer")
                || self.is_kw("reg")
                || self.is_kw("logic")
                || self.is_kw("bit")
                || self.is_kw("var");
            let _ = self.eat_kw("int");
            let _ = self.eat_kw("integer");
            let _ = self.eat_kw("reg");
            let _ = self.eat_kw("logic");
            let _ = self.eat_kw("bit");
            let _ = self.eat_kw("var");
            while self.is_sym("[") {
                self.skip_brackets();
            }
            let mut init_var = self.expect_ident()?;
            let _ = self.eat_sym("=");
            let start_expr = self.parse_expr()?;
            let _ = self.eat_sym(";");
            let cond_expr = self.parse_expr()?;
            let _ = self.eat_sym(";");
            let mut step_delta = 1i64;
            let mut step_expr = None;
            if self.eat_sym("++") {
                step_delta = 1;
                let _ = self.expect_ident();
            } else if self.eat_sym("--") {
                step_delta = -1;
                let _ = self.expect_ident();
            } else {
                let _step_var = self.expect_ident().ok();
                if self.eat_sym("++") {
                    step_delta = 1;
                } else if self.eat_sym("--") {
                    step_delta = -1;
                } else if self.is_sym("=") {
                    self.pos += 1;
                    step_expr = self.parse_expr().ok();
                } else {
                    if let Some(op) = self.eat_compound_assign_op() {
                        if let Ok(rhs) = self.parse_expr() {
                            step_expr = Some(ProcExpr::Binary {
                                op,
                                lhs: Box::new(ProcExpr::Ident(init_var.clone())),
                                rhs: Box::new(rhs),
                            });
                        }
                    }
                }
            }
            let _ = self.eat_sym(")");
            self.record_line(line);
            let mut body = self.parse_stmt_or_block()?;
            let mut cond_expr = cond_expr;
            let mut step_expr = step_expr;
            if declared {
                let fresh = format!("__forvar_{}", self.next_branch_id);
                self.next_branch_id += 1;
                let from = init_var.clone();
                rename_expr(&mut cond_expr, &from, &fresh);
                if let Some(e) = step_expr.as_mut() {
                    rename_expr(e, &from, &fresh);
                }
                rename_stmts(&mut body, &from, &fresh);
                init_var = fresh;
            }
            return Ok(Some(ProcStmt::ForLoop {
                init_var,
                start_expr,
                cond_expr,
                step_delta,
                step_expr,
                body,
                line,
            }));
        }

        // System tasks ($display, $finish, $fatal, $error, $warning, $info, $dumpfile, $dumpvars, $sdf_annotate)
        if let TokKind::SysIdent(sys) = &tok.kind {
            let sys_name = sys.clone();
            self.pos += 1;
            self.record_line(line);
            match sys_name.as_str() {
                "$finish" | "$stop" => {
                    if self.eat_sym("(") {
                        while let Some(_) = self.peek() {
                            if self.eat_sym(")") {
                                break;
                            }
                            self.pos += 1;
                        }
                    }
                    let _ = self.eat_sym(";");
                    return Ok(Some(ProcStmt::Finish { line }));
                }
                "$fatal" | "$error" | "$warning" | "$info" => {
                    let is_fatal = sys_name == "$fatal";
                    let is_error = is_fatal || sys_name == "$error";
                    let mut fmt = String::new();
                    let mut args = Vec::new();
                    if self.eat_sym("(") {
                        if is_fatal
                            && matches!(self.peek().map(|t| &t.kind), Some(TokKind::Number(_)))
                        {
                            self.pos += 1;
                            let _ = self.eat_sym(",");
                        }
                        if let Some(Tok {
                            kind: TokKind::Str(s),
                            ..
                        }) = self.peek().cloned()
                        {
                            fmt = s;
                            self.pos += 1;
                            while self.eat_sym(",") {
                                if let Ok(e) = self.parse_expr() {
                                    args.push(e);
                                }
                            }
                        } else if !self.is_sym(")") {
                            if let Ok(e) = self.parse_expr() {
                                args.push(e);
                            }
                            while self.eat_sym(",") {
                                if let Ok(e) = self.parse_expr() {
                                    args.push(e);
                                }
                            }
                        }
                        let _ = self.eat_sym(")");
                    }
                    let _ = self.eat_sym(";");
                    return Ok(Some(ProcStmt::Fatal {
                        stop_sim: is_fatal,
                        fail_sim: is_error,
                        fmt,
                        args,
                        line,
                    }));
                }
                "$display" | "$write" | "$strobe" | "$monitor" | "$fdisplay" | "$fwrite" => {
                    let mut args = Vec::new();
                    let mut fmt = String::new();
                    if self.eat_sym("(") {
                        if matches!(sys_name.as_str(), "$fdisplay" | "$fwrite") && !self.is_sym(")") {
                            let _ = self.parse_expr();
                            let _ = self.eat_sym(",");
                        }
                        if let Some(Tok {
                            kind: TokKind::Str(s),
                            ..
                        }) = self.peek().cloned()
                        {
                            self.pos += 1;
                            if self.is_sym(")") {
                                fmt = s;
                            } else {
                                // The first string literal is always the format
                                // string; any remaining arguments (including
                                // further string literals, which are printed
                                // after the format is exhausted) are arguments.
                                let mut raw_args = vec![ProcExpr::StrLiteral(s)];
                                while self.eat_sym(",") {
                                    if self.is_sym(",") || self.is_sym(")") {
                                        raw_args.push(ProcExpr::StrLiteral(" ".into()));
                                    } else if let Ok(e) = self.parse_expr() {
                                        raw_args.push(e);
                                    }
                                }
                                if let ProcExpr::StrLiteral(first_s) = raw_args.remove(0) {
                                    fmt = first_s;
                                }
                                args = raw_args;
                            }
                        } else if !self.is_sym(")") {
                            loop {
                                if self.is_sym(",") {
                                    args.push(ProcExpr::StrLiteral(" ".into()));
                                } else if !self.is_sym(")") {
                                    if let Ok(e) = self.parse_expr() {
                                        args.push(e);
                                    }
                                }
                                if !self.eat_sym(",") {
                                    break;
                                }
                            }
                        }
                        let _ = self.eat_sym(")");
                    }
                    let _ = self.eat_sym(";");
                    return Ok(Some(ProcStmt::Display { fmt, args, line }));
                }
                "$dumpfile" => {
                    let mut path = String::from("work/vsim.vcd");
                    if self.eat_sym("(") {
                        if let Some(Tok {
                            kind: TokKind::Str(s),
                            ..
                        }) = self.next()
                        {
                            path = s;
                        }
                        let _ = self.eat_sym(")");
                    }
                    let _ = self.eat_sym(";");
                    return Ok(Some(ProcStmt::DumpFile { path, line }));
                }
                "$dumpvars" => {
                    let mut level = 0usize;
                    let mut scope = String::new();
                    if self.eat_sym("(") {
                        if let Ok(e) = self.parse_expr() {
                            level = self.eval_const_expr(&e).unwrap_or(0).max(0) as usize;
                        }
                        if self.eat_sym(",") {
                            if let Ok(s) = self.expect_ident() {
                                scope = s;
                            }
                        }
                        let _ = self.eat_sym(")");
                    }
                    let _ = self.eat_sym(";");
                    return Ok(Some(ProcStmt::DumpVars { level, scope, line }));
                }
                "$sdf_annotate" => {
                    let mut sdf_path = String::new();
                    let mut instance = String::from("*");
                    if self.eat_sym("(") {
                        if let Some(Tok {
                            kind: TokKind::Str(s),
                            ..
                        }) = self.next()
                        {
                            sdf_path = s;
                        }
                        if self.eat_sym(",") {
                            if let Ok(s) = self.expect_ident() {
                                instance = s;
                            }
                        }
                        while let Some(t) = self.next() {
                            if matches!(&t.kind, TokKind::Sym(s) if s == ")") {
                                break;
                            }
                        }
                    }
                    let _ = self.eat_sym(";");
                    return Ok(Some(ProcStmt::SdfAnnotate {
                        sdf_path,
                        instance,
                        line,
                    }));
                }
                _ => {
                    while let Some(t) = self.next() {
                        if matches!(&t.kind, TokKind::Sym(s) if s == ";") {
                            break;
                        }
                    }
                    return Ok(None);
                }
            }
        }

        // Task call statement: my_task(a, b); or my_task;
        if let TokKind::Ident(ident) = &tok.kind {
            if matches!(self.peek_n(1).map(|t| &t.kind), Some(TokKind::Sym(s)) if s == ".")
                && matches!(self.peek_n(2).map(|t| &t.kind), Some(TokKind::Ident(method)) if method == "delete")
                && matches!(self.peek_n(3).map(|t| &t.kind), Some(TokKind::Sym(s)) if s == "(")
            {
                // `q.delete()` clears the whole queue/array; `q.delete(idx)` removes one element.
                self.pos += 3;
                let mut del_args = Vec::new();
                if self.eat_sym("(") && !self.eat_sym(")") {
                    if let Ok(idx_e) = self.parse_expr() {
                        del_args.push(idx_e);
                    }
                    let _ = self.eat_sym(")");
                }
                let _ = self.eat_sym(";");
                self.record_line(line);
                if del_args.is_empty() {
                    return Ok(Some(ProcStmt::ArrayDelete {
                        name: ident.clone(),
                        line,
                    }));
                }
                return Ok(Some(ProcStmt::CallTask {
                    name: format!("{ident}.delete"),
                    args: del_args,
                    line,
                }));
            }
            if matches!(self.peek_n(1).map(|t| &t.kind), Some(TokKind::Sym(s)) if s == ".")
                && matches!(self.peek_n(2).map(|t| &t.kind), Some(TokKind::Ident(_)))
            {
                let mut name = ident.clone();
                let mut look = 1usize;
                let is_method_call = loop {
                    match (self.peek_n(look), self.peek_n(look + 1), self.peek_n(look + 2)) {
                        (Some(dot), Some(member), Some(open)) => {
                            let dot_ok =
                                matches!(&dot.kind, TokKind::Sym(s) if s == ".");
                            let member_name = match &member.kind {
                                TokKind::Ident(m) => Some(m.clone()),
                                _ => None,
                            };
                            let Some(mname) = member_name else { break false };
                            if !dot_ok {
                                break false;
                            }
                            if matches!(&open.kind, TokKind::Sym(s) if s == "(") {
                                name.push('.');
                                name.push_str(&mname);
                                break true;
                            }
                            if !matches!(&open.kind, TokKind::Sym(s) if s == ".") {
                                break false;
                            }
                            name.push('.');
                            name.push_str(&mname);
                            look += 2;
                        }
                        _ => break false,
                    }
                };
                if is_method_call {
                    // Skip receiver + method name, leaving `pos` on `(`.
                    self.pos += look + 2;
                    let mut args = Vec::new();
                    if self.eat_sym("(") {
                        loop {
                            if self.eat_sym(")") {
                                break;
                            }
                            if self.is_sym(",") {
                                args.push(ProcExpr::Ident(DEFAULT_ARG.to_string()));
                                let _ = self.eat_sym(",");
                                continue;
                            }
                            match self.parse_expr() {
                                Ok(e) => args.push(e),
                                Err(_) => {
                                    self.pos += 1;
                                }
                            }
                            if !self.eat_sym(",") {
                                let _ = self.eat_sym(")");
                                break;
                            }
                        }
                    }
                    let _ = self.eat_sym(";");
                    self.record_line(line);
                    return Ok(Some(ProcStmt::CallTask { name, args, line }));
                }
            }
            if matches!(self.peek_n(1).map(|t| &t.kind), Some(TokKind::Sym(s)) if s == "(") {
                let name = ident.clone();
                self.pos += 2; // ident (
                let mut args = Vec::new();
                while let Some(_) = self.peek() {
                    if self.eat_sym(")") {
                        break;
                    }
                    if self.is_sym(",") {
                        args.push(ProcExpr::Ident(DEFAULT_ARG.to_string()));
                    } else if let Ok(e) = self.parse_expr() {
                        args.push(e);
                    } else {
                        self.pos += 1;
                    }
                    if !self.eat_sym(",") {
                        let _ = self.eat_sym(")");
                        break;
                    }
                }
                let _ = self.eat_sym(";");
                self.record_line(line);
                return Ok(Some(ProcStmt::CallTask { name, args, line }));
            }
        }

        // Prefix increment/decrement statement: `++x;` / `--x;`
        if self.is_sym("++") || self.is_sym("--") {
            let is_inc = self.eat_sym("++");
            if !is_inc {
                let _ = self.eat_sym("--");
            }
            let target = self.parse_assign_target()?;
            let _ = self.eat_sym(";");
            self.record_line(line);
            let lhs_expr = assign_target_to_expr(&target);
            return Ok(Some(ProcStmt::BlockingAssign {
                target,
                expr: ProcExpr::Binary {
                    op: if is_inc { BinaryOp::Add } else { BinaryOp::Sub },
                    lhs: Box::new(lhs_expr),
                    rhs: Box::new(ProcExpr::Literal {
                        aval: 1,
                        bval: 0,
                        width: 32,
                        is_unsized_fill: false,
                        is_signed: true,
                    }),
                },
                line,
            }));
        }

        // Assignment statement (`lhs <= expr;`, `lhs = expr;`, `lhs++;`, `lhs--;`, `lhs += expr;`, `lhs -= expr;`)
        let target = self.parse_assign_target()?;
        if self.eat_sym("++") || self.eat_sym("--") {
            let is_inc = matches!(
                self.toks.get(self.pos.saturating_sub(1)).map(|t| &t.kind),
                Some(TokKind::Sym(s)) if s == "++"
            );
            let _ = self.eat_sym(";");
            self.record_line(line);
            let lhs_expr = assign_target_to_expr(&target);
            return Ok(Some(ProcStmt::BlockingAssign {
                target,
                expr: ProcExpr::Binary {
                    op: if is_inc { BinaryOp::Add } else { BinaryOp::Sub },
                    lhs: Box::new(lhs_expr),
                    rhs: Box::new(ProcExpr::Literal {
                        aval: 1,
                        bval: 0,
                        width: 32,
                        is_unsized_fill: false,
                        is_signed: true,
                    }),
                },
                line,
            }));
        }
        if let Some(op) = self.eat_compound_assign_op() {
            let rhs = self.parse_expr()?;
            let _ = self.eat_sym(";");
            self.record_line(line);
            let lhs_expr = assign_target_to_expr(&target);
            return Ok(Some(ProcStmt::BlockingAssign {
                target,
                expr: ProcExpr::Binary {
                    op,
                    lhs: Box::new(lhs_expr),
                    rhs: Box::new(rhs),
                },
                line,
            }));
        }

        let is_nba = if self.eat_sym("<=") {
            true
        } else if self.eat_sym("=") {
            false
        } else if self.eat_sym(";") {
            if let AssignTarget::Signal(name) = target {
                self.record_line(line);
                return Ok(Some(ProcStmt::CallTask {
                    name,
                    args: Vec::new(),
                    line,
                }));
            }
            return Ok(None);
        } else {
            while let Some(t) = self.next() {
                if matches!(&t.kind, TokKind::Sym(s) if s == ";") {
                    break;
                }
            }
            return Ok(None);
        };
        let intra_delay = if self.eat_sym("#") {
            Some(self.parse_delay_ticks()?)
        } else {
            None
        };
        let intra_sens = if intra_delay.is_none() && self.is_sym("@") {
            Some(self.parse_sensitivity_list()?)
        } else {
            None
        };
        let expr = self.parse_expr()?;
        let _ = self.eat_sym(";");
        self.record_line(line);

        let assign_stmt = if is_nba {
            ProcStmt::NonBlockingAssign { target, expr, line }
        } else {
            ProcStmt::BlockingAssign { target, expr, line }
        };
        if let Some((ticks, is_ps)) = intra_delay {
            let delay_stmt = if is_ps {
                ProcStmt::DelayPs { delay_ps: ticks, line }
            } else {
                ProcStmt::Delay { ticks, line }
            };
            return Ok(Some(ProcStmt::Repeat {
                count_expr: ProcExpr::Literal {
                    aval: 1,
                    bval: 0,
                    width: 32,
                    is_unsized_fill: false,
                    is_signed: false,
                },
                body: vec![delay_stmt, assign_stmt],
                line,
            }));
        }
        if let Some(sens) = intra_sens {
            return Ok(Some(ProcStmt::Repeat {
                count_expr: ProcExpr::Literal {
                    aval: 1,
                    bval: 0,
                    width: 32,
                    is_unsized_fill: false,
                    is_signed: false,
                },
                body: vec![ProcStmt::WaitEvent { sens, line }, assign_stmt],
                line,
            }));
        }
        Ok(Some(assign_stmt))
    }

    fn eat_compound_assign_op(&mut self) -> Option<BinaryOp> {
        if self.eat_sym("+=") {
            Some(BinaryOp::Add)
        } else if self.eat_sym("-=") {
            Some(BinaryOp::Sub)
        } else if self.eat_sym("*=") {
            Some(BinaryOp::Mul)
        } else if self.eat_sym("/=") {
            Some(BinaryOp::Div)
        } else if self.eat_sym("%=") {
            Some(BinaryOp::Mod)
        } else if self.eat_sym("&=") {
            Some(BinaryOp::BitAnd)
        } else if self.eat_sym("|=") {
            Some(BinaryOp::BitOr)
        } else if self.eat_sym("^=") {
            Some(BinaryOp::BitXor)
        } else if self.eat_sym("<<=") || (self.eat_sym("<<") && self.eat_sym("=")) {
            Some(BinaryOp::Shl)
        } else if self.eat_sym(">>=") || (self.eat_sym(">>") && self.eat_sym("=")) {
            Some(BinaryOp::Shr)
        } else if self.eat_sym("<<<=") || (self.eat_sym("<<<") && self.eat_sym("=")) {
            Some(BinaryOp::Shl)
        } else if self.eat_sym(">>>=") || (self.eat_sym(">>>") && self.eat_sym("=")) {
            Some(BinaryOp::AShr)
        } else {
            None
        }
    }

    fn parse_delay_ticks(&mut self) -> Result<(u64, bool), String> {
        if self.eat_sym("(") {
            let first = self.parse_expr()?;
            let chosen = if self.eat_sym(":") {
                let typ = self.parse_expr()?;
                if self.eat_sym(":") {
                    let _max = self.parse_expr()?;
                }
                typ
            } else {
                first
            };
            let _ = self.eat_sym(")");
            return Ok((self.eval_const_expr(&chosen).unwrap_or(1).max(0) as u64, false));
        }
        match self.peek().cloned() {
            Some(Tok {
                kind: TokKind::Number(n),
                ..
            }) => {
                self.pos += 1;
                let unit_mult = match self.peek().map(|t| &t.kind) {
                    Some(TokKind::Ident(u))
                        if matches!(u.as_str(), "s" | "ms" | "us" | "ns" | "ps" | "fs") =>
                    {
                        let m = match u.as_str() {
                            "s" => 1e12,
                            "ms" => 1e9,
                            "us" => 1e6,
                            "ns" => 1e3,
                            "ps" => 1.0,
                            "fs" => 1e-3,
                            _ => 1e3,
                        };
                        self.pos += 1;
                        Some(m)
                    }
                    _ => None,
                };
                if unit_mult.is_some()
                    || (!n.contains('\'')
                        && (n.contains('.') || n.contains('e') || n.contains('E')))
                {
                    let f: f64 = n.replace('_', "").parse().unwrap_or(1.0);
                    let mult = unit_mult.unwrap_or(self.unit_ps as f64);
                    let prec = self.prec_ps.max(1) as f64;
                    let ps = ((f * mult) / prec).round().max(0.0) * prec;
                    Ok((ps as u64, true))
                } else {
                    let (v, _, _) = parse_sv_4state_literal(&n);
                    Ok((v.aval, false))
                }
            }
            Some(Tok {
                kind: TokKind::Ident(id),
                ..
            }) => {
                self.pos += 1;
                Ok((self.constants.get(&id).copied().unwrap_or(1).max(0) as u64, false))
            }
            _ => Ok((1, false)),
        }
    }

    fn parse_assign_target(&mut self) -> Result<AssignTarget, String> {
        if self.eat_sym("{") {
            let mut parts = Vec::new();
            while let Some(_) = self.peek() {
                if self.eat_sym("}") {
                    break;
                }
                parts.push(self.parse_assign_target()?);
                if !self.eat_sym(",") {
                    let _ = self.eat_sym("}");
                    break;
                }
            }
            return Ok(AssignTarget::Concat(parts));
        }
        let mut name = self.expect_ident()?;
        // `struct_var.member = ...`
        if self.is_sym(".")
            && matches!(self.peek_n(1).map(|t| &t.kind), Some(TokKind::Ident(_)))
        {
            let member_name = match self.peek_n(1).map(|t| &t.kind) {
                Some(TokKind::Ident(m)) => m.clone(),
                _ => String::new(),
            };
            if let Some(ty) = self.struct_vars.get(&name).cloned() {
                if let Some((msb, lsb)) = self.follow_struct_members(ty.clone(), 0) {
                    let pe = self
                        .structs
                        .get(&ty)
                        .and_then(|sd| sd.members.get(&member_name))
                        .and_then(|m| m.packed_elem);
                    if self.eat_sym("[") {
                        let first = self.parse_expr()?;
                        if self.eat_sym(":") {
                            let second = self.parse_expr()?;
                            let _ = self.eat_sym("]");
                            let h = self.eval_const_expr(&first).unwrap_or(0).max(0) as usize;
                            let l = self.eval_const_expr(&second).unwrap_or(0).max(0) as usize;
                            return Ok(AssignTarget::PartSelect {
                                name,
                                msb: lsb + h.max(l),
                                lsb: lsb + h.min(l),
                            });
                        }
                        let _ = self.eat_sym("]");
                        if let Some((ew, plo)) = pe {
                            let base = self.packed_elem_base(first, ew, plo, lsb as u32);
                            return Ok(AssignTarget::IndexedPartSelect {
                                name,
                                base: Box::new(base),
                                width: Box::new(ProcExpr::Literal {
                                    aval: ew as u64,
                                    bval: 0,
                                    width: 32,
                                    is_unsized_fill: false,
                                    is_signed: true,
                                }),
                                ascending: true,
                            });
                        }
                        let i = self.eval_const_expr(&first).unwrap_or(0).max(0) as usize;
                        return Ok(AssignTarget::PartSelect {
                            name,
                            msb: lsb + i,
                            lsb: lsb + i,
                        });
                    }
                    return Ok(AssignTarget::PartSelect { name, msb, lsb });
                }
            }
        }
        while self.is_sym(".")
            && matches!(self.peek_n(1).map(|t| &t.kind), Some(TokKind::Ident(_)))
        {
            self.pos += 1;
            if let Ok(seg) = self.expect_ident() {
                name.push('.');
                name.push_str(&seg);
            }
        }
        if self.eat_sym("[") {
            let idx_or_msb = self.parse_expr()?;
            if self.eat_sym("+:") {
                let width = Box::new(self.parse_expr()?);
                let _ = self.eat_sym("]");
                Ok(AssignTarget::IndexedPartSelect {
                    name,
                    base: Box::new(idx_or_msb),
                    width,
                    ascending: true,
                })
            } else if self.eat_sym("-:") {
                let width = Box::new(self.parse_expr()?);
                let _ = self.eat_sym("]");
                Ok(AssignTarget::IndexedPartSelect {
                    name,
                    base: Box::new(idx_or_msb),
                    width,
                    ascending: false,
                })
            } else if self.eat_sym(":") {
                let lsb = self
                    .parse_expr()
                    .ok()
                    .and_then(|e| self.eval_const_expr(&e))
                    .unwrap_or(0)
                    .max(0) as usize;
                let msb = self.eval_const_expr(&idx_or_msb).unwrap_or(lsb as i64).max(0) as usize;
                let _ = self.eat_sym("]");
                let lo_adj = self.signal_lsb.get(&name).copied().unwrap_or(0).max(0) as usize;
                Ok(AssignTarget::PartSelect {
                    name,
                    msb: msb.saturating_sub(lo_adj),
                    lsb: lsb.saturating_sub(lo_adj),
                })
            } else {
                let _ = self.eat_sym("]");
                if let Some((lo1, _d1, lo2, d2, ew)) = self.struct_array_2d_dims.get(&name).copied() {
                    if self.eat_sym("[") {
                        let second_idx = self.parse_expr()?;
                        let _ = self.eat_sym("]");
                        if let (Some(i1), Some(i2)) =
                            (self.eval_const_expr(&idx_or_msb), self.eval_const_expr(&second_idx))
                        {
                            let flat = (i1 - lo1) * (d2 as i64) + (i2 - lo2);
                            let off = flat * ew as i64;
                            if off >= 0 {
                                return Ok(AssignTarget::PartSelect {
                                    name,
                                    msb: off as usize + ew.max(1) as usize - 1,
                                    lsb: off as usize,
                                });
                            }
                        }
                    }
                }
                // `array_of_structs[i].member = ...` / `array_of_structs[i] = ...`
                if let Some((elem_ty, elem_w, lo, _)) =
                    self.struct_array_vars.get(&name).cloned()
                {
                    if !self.known_arrays.contains(&name) {
                        let idx_c = self.eval_const_expr(&idx_or_msb);
                        let rel = if self.is_sym(".") {
                            self.follow_struct_members(elem_ty, 0)
                        } else {
                            Some((elem_w.max(1) as usize - 1, 0usize))
                        };
                        if let Some((msb_r, lsb_r)) = rel {
                            let width = (msb_r - lsb_r + 1).max(1) as u32;
                            if let Some(idx) = idx_c {
                                let off = (idx - lo) * elem_w as i64;
                                if off >= 0 {
                                    let base = off as usize;
                                    return Ok(AssignTarget::PartSelect {
                                        name,
                                        msb: base + msb_r,
                                        lsb: base + lsb_r,
                                    });
                                }
                            } else {
                                let lit = |v: u64| ProcExpr::Literal {
                                    aval: v,
                                    bval: 0,
                                    width: 32,
                                    is_unsized_fill: false,
                                    is_signed: true,
                                };
                                let idx_expr = if lo != 0 {
                                    ProcExpr::Binary {
                                        op: BinaryOp::Sub,
                                        lhs: Box::new(idx_or_msb.clone()),
                                        rhs: Box::new(lit(lo as u64)),
                                    }
                                } else {
                                    idx_or_msb.clone()
                                };
                                let mut base = ProcExpr::Binary {
                                    op: BinaryOp::Mul,
                                    lhs: Box::new(idx_expr),
                                    rhs: Box::new(lit(elem_w as u64)),
                                };
                                if lsb_r != 0 {
                                    base = ProcExpr::Binary {
                                        op: BinaryOp::Add,
                                        lhs: Box::new(base),
                                        rhs: Box::new(lit(lsb_r as u64)),
                                    };
                                }
                                return Ok(AssignTarget::IndexedPartSelect {
                                    name,
                                    base: Box::new(base),
                                    width: Box::new(lit(width as u64)),
                                    ascending: true,
                                });
                            }
                        }
                    }
                }
                if self.instance_arrays.contains(&name) && self.is_sym(".") {
                    if let Some(idx) = self.eval_const_expr(&idx_or_msb) {
                        let mut full = format!("{name}[{idx}]");
                        while self.is_sym(".")
                            && matches!(self.peek_n(1).map(|t| &t.kind), Some(TokKind::Ident(_)))
                        {
                            self.pos += 1;
                            if let Ok(seg) = self.expect_ident() {
                                full.push('.');
                                full.push_str(&seg);
                            }
                        }
                        return Ok(AssignTarget::Signal(full));
                    }
                }
                if self.known_arrays.contains(&name) {
                    let index2 = if self.eat_sym("[") {
                        let e2 = self.parse_expr().ok();
                        let is_range = self.eat_sym(":");
                        if is_range {
                            let _ = self.parse_expr();
                        }
                        let _ = self.eat_sym("]");
                        if is_range { None } else { e2.map(Box::new) }
                    } else {
                        None
                    };
                    Ok(AssignTarget::ArrayIndex {
                        name,
                        index: Box::new(idx_or_msb),
                        index2,
                    })
                } else {
                    if let Some(dims) = self.packed_dims_sigs.get(&name).cloned() {
                        let (base, w) = self.parse_packed_dims_access(&dims, idx_or_msb);
                        return Ok(AssignTarget::IndexedPartSelect {
                            name,
                            base: Box::new(base),
                            width: Box::new(w),
                            ascending: true,
                        });
                    }
                    if let Some(&(ew, _tw, plo)) = self.packed_array_sigs.get(&name) {
                        let base = self.packed_elem_base(idx_or_msb, ew, plo, 0);
                        let (base, w) = self.take_subselect(base, ew);
                        return Ok(AssignTarget::IndexedPartSelect {
                            name,
                            base: Box::new(base),
                            width: Box::new(w),
                            ascending: true,
                        });
                    }
                    let adj_idx = if let Some(&lo) = self.signal_lsb.get(&name) {
                        ProcExpr::Binary {
                            op: BinaryOp::Sub,
                            lhs: Box::new(idx_or_msb),
                            rhs: Box::new(ProcExpr::Literal {
                                aval: lo as u64,
                                bval: 0,
                                width: 32,
                                is_unsized_fill: false,
                                is_signed: true,
                            }),
                        }
                    } else {
                        idx_or_msb
                    };
                    Ok(AssignTarget::BitSelect {
                        name,
                        index: Box::new(adj_idx),
                    })
                }
            }
        } else {
            Ok(AssignTarget::Signal(name))
        }
    }

    // Precedence climbing expression parser
    fn parse_expr(&mut self) -> Result<ProcExpr, String> {
        let mut cond = self.parse_log_or()?;
        // Logical equivalence (`<->`) binds looser than `||` but tighter than `?:`.
        while self.eat_sym("<->") {
            let rhs = self.parse_log_or()?;
            cond = ProcExpr::Binary {
                op: BinaryOp::Equiv,
                lhs: Box::new(cond),
                rhs: Box::new(rhs),
            };
        }
        if self.eat_sym("?") {
            let then_expr = self.parse_expr()?;
            let _ = self.eat_sym(":");
            let else_expr = self.parse_expr()?;
            Ok(ProcExpr::Ternary {
                cond: Box::new(cond),
                then_expr: Box::new(then_expr),
                else_expr: Box::new(else_expr),
            })
        } else {
            Ok(cond)
        }
    }

    fn parse_log_or(&mut self) -> Result<ProcExpr, String> {
        let mut lhs = self.parse_log_and()?;
        while self.eat_sym("||") {
            let rhs = self.parse_log_and()?;
            lhs = ProcExpr::Binary {
                op: BinaryOp::LogOr,
                lhs: Box::new(lhs),
                rhs: Box::new(rhs),
            };
        }
        Ok(lhs)
    }

    fn parse_log_and(&mut self) -> Result<ProcExpr, String> {
        let mut lhs = self.parse_bit_or()?;
        while self.eat_sym("&&") {
            let rhs = self.parse_bit_or()?;
            lhs = ProcExpr::Binary {
                op: BinaryOp::LogAnd,
                lhs: Box::new(lhs),
                rhs: Box::new(rhs),
            };
        }
        Ok(lhs)
    }

    fn parse_bit_or(&mut self) -> Result<ProcExpr, String> {
        let mut lhs = self.parse_bit_xor()?;
        loop {
            let op = if self.eat_sym("|") {
                BinaryOp::BitOr
            } else if self.eat_sym("~|") {
                BinaryOp::BitNor
            } else {
                break;
            };
            let rhs = self.parse_bit_xor()?;
            lhs = ProcExpr::Binary {
                op,
                lhs: Box::new(lhs),
                rhs: Box::new(rhs),
            };
        }
        Ok(lhs)
    }

    fn parse_bit_xor(&mut self) -> Result<ProcExpr, String> {
        let mut lhs = self.parse_bit_and()?;
        loop {
            let op = if self.eat_sym("^") {
                BinaryOp::BitXor
            } else if self.eat_sym("~^") || self.eat_sym("^~") {
                BinaryOp::BitXnor
            } else {
                break;
            };
            let rhs = self.parse_bit_and()?;
            lhs = ProcExpr::Binary {
                op,
                lhs: Box::new(lhs),
                rhs: Box::new(rhs),
            };
        }
        Ok(lhs)
    }

    fn parse_bit_and(&mut self) -> Result<ProcExpr, String> {
        let mut lhs = self.parse_equality()?;
        loop {
            let op = if self.eat_sym("&") {
                BinaryOp::BitAnd
            } else if self.eat_sym("~&") {
                BinaryOp::BitNand
            } else {
                break;
            };
            let rhs = self.parse_equality()?;
            lhs = ProcExpr::Binary {
                op,
                lhs: Box::new(lhs),
                rhs: Box::new(rhs),
            };
        }
        Ok(lhs)
    }

    fn parse_equality(&mut self) -> Result<ProcExpr, String> {
        let mut lhs = self.parse_relational()?;
        loop {
            let op = if self.eat_sym("===") {
                BinaryOp::CaseEq
            } else if self.eat_sym("!==") {
                BinaryOp::CaseNeq
            } else if self.eat_sym("==?") {
                BinaryOp::WildEq
            } else if self.eat_sym("!=?") {
                BinaryOp::WildNeq
            } else if self.eat_sym("==") {
                BinaryOp::Eq
            } else if self.eat_sym("!=") {
                BinaryOp::Neq
            } else {
                break;
            };
            let rhs = self.parse_relational()?;
            lhs = ProcExpr::Binary {
                op,
                lhs: Box::new(lhs),
                rhs: Box::new(rhs),
            };
        }
        Ok(lhs)
    }

    fn parse_relational(&mut self) -> Result<ProcExpr, String> {
        let mut lhs = self.parse_shift()?;
        loop {
            let op = if self.eat_sym("<") {
                BinaryOp::Lt
            } else if self.eat_sym(">") {
                BinaryOp::Gt
            } else if self.eat_sym(">=") {
                BinaryOp::Ge
            } else if self.eat_sym("<=") {
                BinaryOp::Le
            } else {
                break;
            };
            let rhs = self.parse_shift()?;
            lhs = ProcExpr::Binary {
                op,
                lhs: Box::new(lhs),
                rhs: Box::new(rhs),
            };
        }
        Ok(lhs)
    }

    fn parse_shift(&mut self) -> Result<ProcExpr, String> {
        let mut lhs = self.parse_add()?;
        loop {
            let op = if self.eat_sym("<<") || self.eat_sym("<<<") {
                BinaryOp::Shl
            } else if self.eat_sym(">>>") {
                BinaryOp::AShr
            } else if self.eat_sym(">>") {
                BinaryOp::Shr
            } else {
                break;
            };
            let rhs = self.parse_add()?;
            lhs = ProcExpr::Binary {
                op,
                lhs: Box::new(lhs),
                rhs: Box::new(rhs),
            };
        }
        Ok(lhs)
    }

    fn parse_add(&mut self) -> Result<ProcExpr, String> {
        let mut lhs = self.parse_mul()?;
        loop {
            let op = if self.eat_sym("+") {
                BinaryOp::Add
            } else if self.eat_sym("-") {
                BinaryOp::Sub
            } else {
                break;
            };
            let rhs = self.parse_mul()?;
            lhs = ProcExpr::Binary {
                op,
                lhs: Box::new(lhs),
                rhs: Box::new(rhs),
            };
        }
        Ok(lhs)
    }

    fn parse_mul(&mut self) -> Result<ProcExpr, String> {
        let mut lhs = self.parse_pow()?;
        loop {
            let op = if self.eat_sym("*") {
                BinaryOp::Mul
            } else if self.eat_sym("/") {
                BinaryOp::Div
            } else if self.eat_sym("%") {
                BinaryOp::Mod
            } else {
                break;
            };
            let rhs = self.parse_pow()?;
            lhs = ProcExpr::Binary {
                op,
                lhs: Box::new(lhs),
                rhs: Box::new(rhs),
            };
        }
        Ok(lhs)
    }

    fn parse_pow(&mut self) -> Result<ProcExpr, String> {
        let lhs = self.parse_unary()?;
        if self.eat_sym("**") {
            let rhs = self.parse_pow()?;
            Ok(ProcExpr::Binary {
                op: BinaryOp::Pow,
                lhs: Box::new(lhs),
                rhs: Box::new(rhs),
            })
        } else {
            Ok(lhs)
        }
    }

    fn parse_unary(&mut self) -> Result<ProcExpr, String> {
        if self.eat_sym("!") {
            return Ok(ProcExpr::Unary {
                op: UnaryOp::Not,
                expr: Box::new(self.parse_unary()?),
            });
        }
        if self.eat_sym("+") {
            return Ok(ProcExpr::Unary {
                op: UnaryOp::Plus,
                expr: Box::new(self.parse_unary()?),
            });
        }
        if self.eat_sym("~") {
            return Ok(ProcExpr::Unary {
                op: UnaryOp::BitNot,
                expr: Box::new(self.parse_unary()?),
            });
        }
        if self.eat_sym("&") {
            return Ok(ProcExpr::Unary {
                op: UnaryOp::RedAnd,
                expr: Box::new(self.parse_unary()?),
            });
        }
        if self.eat_sym("~&") {
            return Ok(ProcExpr::Unary {
                op: UnaryOp::RedNand,
                expr: Box::new(self.parse_unary()?),
            });
        }
        if self.eat_sym("|") {
            return Ok(ProcExpr::Unary {
                op: UnaryOp::RedOr,
                expr: Box::new(self.parse_unary()?),
            });
        }
        if self.eat_sym("~|") {
            return Ok(ProcExpr::Unary {
                op: UnaryOp::RedNor,
                expr: Box::new(self.parse_unary()?),
            });
        }
        if self.eat_sym("^") {
            return Ok(ProcExpr::Unary {
                op: UnaryOp::RedXor,
                expr: Box::new(self.parse_unary()?),
            });
        }
        if self.eat_sym("~^") || self.eat_sym("^~") {
            return Ok(ProcExpr::Unary {
                op: UnaryOp::RedXnor,
                expr: Box::new(self.parse_unary()?),
            });
        }
        if self.eat_sym("-") {
            return Ok(ProcExpr::Unary {
                op: UnaryOp::Neg,
                expr: Box::new(self.parse_unary()?),
            });
        }
        if self.eat_sym("++") {
            let name = self.expect_ident()?;
            return Ok(ProcExpr::IncDec {
                name,
                delta: 1,
                prefix: true,
            });
        }
        if self.eat_sym("--") {
            let name = self.expect_ident()?;
            return Ok(ProcExpr::IncDec {
                name,
                delta: -1,
                prefix: true,
            });
        }
        self.parse_postfix()
    }

    /// Parses a primary expression and applies a trailing postfix `++`/`--`
    /// when the operand is a plain identifier.
    fn parse_postfix(&mut self) -> Result<ProcExpr, String> {
        let base = self.parse_primary()?;
        let mut base = base;
        while self.is_sym(".")
            && matches!(self.peek_n(1).map(|t| &t.kind), Some(TokKind::Ident(_)))
            && matches!(self.peek_n(2).map(|t| &t.kind), Some(TokKind::Sym(s)) if s == "(")
        {
            self.pos += 1;
            let method = self.expect_ident()?;
            let mut args = Vec::new();
            if self.eat_sym("(") {
                loop {
                    if self.eat_sym(")") {
                        break;
                    }
                    args.push(self.parse_expr()?);
                    if !self.eat_sym(",") {
                        let _ = self.eat_sym(")");
                        break;
                    }
                }
            }
            base = ProcExpr::StrMethod {
                recv: Box::new(base),
                method,
                args,
            };
        }
        if let ProcExpr::Ident(name) = &base {
            if self.eat_sym("++") {
                return Ok(ProcExpr::IncDec {
                    name: name.clone(),
                    delta: 1,
                    prefix: false,
                });
            }
            if self.eat_sym("--") {
                return Ok(ProcExpr::IncDec {
                    name: name.clone(),
                    delta: -1,
                    prefix: false,
                });
            }
        }
        Ok(base)
    }

    /// Bit-offset base expression selecting element `idx` of a packed array
    /// (element width `ew`, lower index `lo`), rebased by `member_lsb`.
    fn packed_elem_base(&self, idx: ProcExpr, ew: u32, lo: i64, member_lsb: u32) -> ProcExpr {
        let lit = |v: u64| ProcExpr::Literal {
            aval: v,
            bval: 0,
            width: 32,
            is_unsized_fill: false,
            is_signed: true,
        };
        let mut base = if lo != 0 {
            ProcExpr::Binary {
                op: BinaryOp::Sub,
                lhs: Box::new(idx),
                rhs: Box::new(lit(lo as u64)),
            }
        } else {
            idx
        };
        base = ProcExpr::Binary {
            op: BinaryOp::Mul,
            lhs: Box::new(base),
            rhs: Box::new(lit(ew as u64)),
        };
        if member_lsb != 0 {
            base = ProcExpr::Binary {
                op: BinaryOp::Add,
                lhs: Box::new(base),
                rhs: Box::new(lit(member_lsb as u64)),
            };
        }
        base
    }

    /// Consume an optional trailing `[...]` selecting bits within a packed
    /// element whose base bit offset is `base`. Returns the new bit offset and
    /// width expression.
    fn take_subselect(&mut self, base: ProcExpr, width: u32) -> (ProcExpr, ProcExpr) {
        let lit = |v: u64| ProcExpr::Literal {
            aval: v,
            bval: 0,
            width: 32,
            is_unsized_fill: false,
            is_signed: true,
        };
        let mut base = base;
        let mut w = lit(width as u64);
        if self.eat_sym("[") {
            let first = self.parse_expr().unwrap_or_else(|_| lit(0));
            if self.eat_sym("+:") {
                let we = self.parse_expr().unwrap_or_else(|_| lit(1));
                let _ = self.eat_sym("]");
                base = ProcExpr::Binary {
                    op: BinaryOp::Add,
                    lhs: Box::new(base),
                    rhs: Box::new(first),
                };
                w = we;
            } else if self.eat_sym("-:") {
                let we = self.parse_expr().unwrap_or_else(|_| lit(1));
                let _ = self.eat_sym("]");
                let off = ProcExpr::Binary {
                    op: BinaryOp::Sub,
                    lhs: Box::new(first),
                    rhs: Box::new(ProcExpr::Binary {
                        op: BinaryOp::Sub,
                        lhs: Box::new(we.clone()),
                        rhs: Box::new(lit(1)),
                    }),
                };
                base = ProcExpr::Binary {
                    op: BinaryOp::Add,
                    lhs: Box::new(base),
                    rhs: Box::new(off),
                };
                w = we;
            } else if self.eat_sym(":") {
                let second = self.parse_expr().unwrap_or_else(|_| lit(0));
                let _ = self.eat_sym("]");
                let h = self.eval_const_expr(&first).unwrap_or(0);
                let l = self.eval_const_expr(&second).unwrap_or(0);
                base = ProcExpr::Binary {
                    op: BinaryOp::Add,
                    lhs: Box::new(base),
                    rhs: Box::new(lit(h.min(l).max(0) as u64)),
                };
                w = lit(((h - l).abs() + 1).max(1) as u64);
            } else {
                let _ = self.eat_sym("]");
                base = ProcExpr::Binary {
                    op: BinaryOp::Add,
                    lhs: Box::new(base),
                    rhs: Box::new(first),
                };
                w = lit(1);
            }
        }
        (base, w)
    }

    fn packed_dim_offset(&self, idx: ProcExpr, left: i64, right: i64, elem_w: u32) -> ProcExpr {
        let lit = |v: i64| ProcExpr::Literal {
            aval: v as u64,
            bval: 0,
            width: 32,
            is_unsized_fill: false,
            is_signed: true,
        };
        let rel = if left >= right {
            if right == 0 {
                idx
            } else {
                ProcExpr::Binary {
                    op: BinaryOp::Sub,
                    lhs: Box::new(idx),
                    rhs: Box::new(lit(right)),
                }
            }
        } else {
            ProcExpr::Binary {
                op: BinaryOp::Sub,
                lhs: Box::new(lit(right)),
                rhs: Box::new(idx),
            }
        };
        if elem_w == 1 {
            rel
        } else {
            ProcExpr::Binary {
                op: BinaryOp::Mul,
                lhs: Box::new(rel),
                rhs: Box::new(lit(elem_w as i64)),
            }
        }
    }

    fn parse_packed_dims_access(
        &mut self,
        dims: &[(i64, i64, u32)],
        first_idx: ProcExpr,
    ) -> (ProcExpr, ProcExpr) {
        let lit = |v: u64| ProcExpr::Literal {
            aval: v,
            bval: 0,
            width: 32,
            is_unsized_fill: false,
            is_signed: true,
        };
        let (l0, r0, ew0) = dims[0];
        let mut base = self.packed_dim_offset(first_idx, l0, r0, ew0);
        let mut cur_w = ew0;
        let mut dim_i = 1usize;
        while dim_i < dims.len() && self.eat_sym("[") {
            let idx = self.parse_expr().unwrap_or_else(|_| lit(0));
            if self.eat_sym("+:") {
                let we = self.parse_expr().unwrap_or_else(|_| lit(1));
                let _ = self.eat_sym("]");
                let (ld, rd, ed) = dims[dim_i];
                let off = self.packed_dim_offset(idx, ld, rd, ed);
                base = ProcExpr::Binary {
                    op: BinaryOp::Add,
                    lhs: Box::new(base),
                    rhs: Box::new(off),
                };
                let w_expr = if ed == 1 {
                    we
                } else {
                    ProcExpr::Binary {
                        op: BinaryOp::Mul,
                        lhs: Box::new(we),
                        rhs: Box::new(lit(ed as u64)),
                    }
                };
                return (base, w_expr);
            } else if self.eat_sym("-:") {
                let we = self.parse_expr().unwrap_or_else(|_| lit(1));
                let _ = self.eat_sym("]");
                let (ld, rd, ed) = dims[dim_i];
                let off = self.packed_dim_offset(idx, ld, rd, ed);
                let span = if ed == 1 {
                    we.clone()
                } else {
                    ProcExpr::Binary {
                        op: BinaryOp::Mul,
                        lhs: Box::new(we.clone()),
                        rhs: Box::new(lit(ed as u64)),
                    }
                };
                let adj = ProcExpr::Binary {
                    op: BinaryOp::Sub,
                    lhs: Box::new(off),
                    rhs: Box::new(ProcExpr::Binary {
                        op: BinaryOp::Sub,
                        lhs: Box::new(span.clone()),
                        rhs: Box::new(lit(1)),
                    }),
                };
                base = ProcExpr::Binary {
                    op: BinaryOp::Add,
                    lhs: Box::new(base),
                    rhs: Box::new(adj),
                };
                return (base, span);
            } else if self.eat_sym(":") {
                let second = self.parse_expr().unwrap_or_else(|_| lit(0));
                let _ = self.eat_sym("]");
                let (ld, rd, ed) = dims[dim_i];
                let off1 = self.packed_dim_offset(idx.clone(), ld, rd, ed);
                let off2 = self.packed_dim_offset(second.clone(), ld, rd, ed);
                let h = self.eval_const_expr(&off1).unwrap_or(0);
                let l = self.eval_const_expr(&off2).unwrap_or(0);
                let span = ((h - l).abs() as u32) + ed;
                base = ProcExpr::Binary {
                    op: BinaryOp::Add,
                    lhs: Box::new(base),
                    rhs: Box::new(lit(h.min(l).max(0) as u64)),
                };
                return (base, lit(span as u64));
            }
            let _ = self.eat_sym("]");
            let (ld, rd, ed) = dims[dim_i];
            let off = self.packed_dim_offset(idx, ld, rd, ed);
            base = ProcExpr::Binary {
                op: BinaryOp::Add,
                lhs: Box::new(base),
                rhs: Box::new(off),
            };
            cur_w = ed;
            dim_i += 1;
        }
        if self.is_sym("[") {
            return self.take_subselect(base, cur_w);
        }
        (base, lit(cur_w as u64))
    }

    fn parse_primary(&mut self) -> Result<ProcExpr, String> {
        // Assignment pattern `'{...}` (including the empty `'{}`): the leading
        // apostrophe is a pattern marker, not a cast, so drop it and let the
        // brace parser below build a concatenation/pattern.
        if self.is_sym("'")
            && matches!(self.peek_n(1).map(|t| &t.kind), Some(TokKind::Sym(s)) if s == "{")
        {
            self.pos += 1;
        }
        if self.eat_sym("(") {
            let e = self.parse_expr()?;
            let _ = self.eat_sym(")");
            return Ok(e);
        }
        if self.eat_sym("{") {
            if self.eat_sym("}") {
                // `{}` is the empty array/queue literal; keeping it a concat
                // lets the simulator recognise `arr = {}` as a clear.
                return Ok(ProcExpr::Concat(Vec::new()));
            }
            let first = self.parse_expr()?;
            if self.eat_sym("{") {
                let mut parts = Vec::new();
                while let Some(_) = self.peek() {
                    if self.eat_sym("}") {
                        break;
                    }
                    parts.push(self.parse_expr()?);
                    if !self.eat_sym(",") {
                        let _ = self.eat_sym("}");
                        break;
                    }
                }
                let _ = self.eat_sym("}");
                return Ok(ProcExpr::RepeatConcat {
                    count: Box::new(first),
                    parts,
                });
            }
            let mut parts = vec![first];
            while self.eat_sym(",") {
                if self.is_sym("}") {
                    break;
                }
                parts.push(self.parse_expr()?);
            }
            let _ = self.eat_sym("}");
            return Ok(ProcExpr::Concat(parts));
        }
        let tok = self
            .next()
            .ok_or_else(|| "Unexpected EOF in expression".to_string())?;
        match tok.kind {
            TokKind::Number(n) => {
                // SystemVerilog width cast e.g. 8'(expr)
                if !n.contains('\'')
                    && matches!(self.peek().map(|t| &t.kind), Some(TokKind::Sym(s)) if s == "'")
                    && matches!(self.peek_n(1).map(|t| &t.kind), Some(TokKind::Sym(s)) if s == "(")
                {
                    let w = n.replace('_', "").parse::<u32>().unwrap_or(32).clamp(1, 64);
                    self.pos += 2; // ' (
                    let inner = self.parse_expr()?;
                    let _ = self.eat_sym(")");
                    return Ok(ProcExpr::WidthCast {
                        width: w,
                        is_signed: None,
                        expr: Box::new(inner),
                    });
                }
                if !n.contains('\'') {
                    if let Some(Tok {
                        kind: TokKind::Ident(u),
                        ..
                    }) = self.peek().cloned()
                    {
                        if matches!(u.as_str(), "s" | "ms" | "us" | "ns" | "ps" | "fs") {
                            let f: f64 = n.replace('_', "").parse().unwrap_or(1.0);
                            let mult = match u.as_str() {
                                "s" => 1e12,
                                "ms" => 1e9,
                                "us" => 1e6,
                                "ns" => 1e3,
                                "ps" => 1.0,
                                "fs" => 1e-3,
                                _ => 1e3,
                            };
                            self.pos += 1;
                            let prec = self.prec_ps.max(1) as f64;
                            let ps = ((f * mult) / prec).round().max(0.0) * prec;
                            return Ok(ProcExpr::RealLiteral(ps / (self.unit_ps.max(1) as f64)));
                        }
                    }
                }
                if !n.contains('\'') && (n.contains('.') || n.contains('e') || n.contains('E')) {
                    if let Ok(f) = n.replace('_', "").parse::<f64>() {
                        return Ok(ProcExpr::RealLiteral(f));
                    }
                }
                return Ok(parse_sv_4state_literal_wide_expr(&n));
            }
            TokKind::Str(s) => Ok(ProcExpr::StrLiteral(s)),
            TokKind::SysIdent(s) => match s.as_str() {
                "$time" | "$stime" => Ok(ProcExpr::TimeFn { is_realtime: false }),
                "$realtime" => Ok(ProcExpr::TimeFn { is_realtime: true }),
                "$clog2" => {
                    let arg = if self.eat_sym("(") {
                        let e = self.parse_expr()?;
                        let _ = self.eat_sym(")");
                        e
                    } else {
                        ProcExpr::Literal {
                            aval: 1,
                            bval: 0,
                            width: 32,
                            is_unsized_fill: false,
                            is_signed: true,
                        }
                    };
                    Ok(ProcExpr::Clog2(Box::new(arg)))
                }
                "$bits" => {
                    // Fast path for `$bits(EnumVariant)` / `$bits(EnumType)`:
                    // those names fold to constants during expression parsing,
                    // so the width has to be picked up from the token stream.
                    let paren = self.is_sym("(");
                    let name_off = usize::from(paren);
                    let known_name = match self.peek_n(name_off).map(|t| t.kind.clone()) {
                        Some(TokKind::Ident(tn)) => self
                            .enums
                            .get(&tn)
                            .map(|e| e.width)
                            .or_else(|| self.enum_variant_width.get(&tn).copied()),
                        _ => None,
                    };
                    if let Some(w) = known_name {
                        self.pos += name_off + 1;
                        if paren {
                            let _ = self.eat_sym(")");
                        }
                        return Ok(ProcExpr::Literal {
                            aval: w as u64,
                            bval: 0,
                            width: 32,
                            is_unsized_fill: false,
                            is_signed: true,
                        });
                    }
                    let arg = if self.eat_sym("(") {
                        let e = self.parse_expr()?;
                        let _ = self.eat_sym(")");
                        e
                    } else {
                        ProcExpr::Literal {
                            aval: 0,
                            bval: 0,
                            width: 32,
                            is_unsized_fill: false,
                            is_signed: true,
                        }
                    };
                    // `$bits(TypeName)` — fold the known type width.
                    if let ProcExpr::Ident(tn) = &arg {
                        if let Some(ed) = self.enums.get(tn) {
                            return Ok(ProcExpr::Literal {
                                aval: ed.width as u64,
                                bval: 0,
                                width: 32,
                                is_unsized_fill: false,
                                is_signed: true,
                            });
                        }
                        if let Some(w) = self.enum_variant_width.get(tn) {
                            return Ok(ProcExpr::Literal {
                                aval: *w as u64,
                                bval: 0,
                                width: 32,
                                is_unsized_fill: false,
                                is_signed: true,
                            });
                        }
                    }
                    Ok(ProcExpr::BitsFn(Box::new(arg)))
                }
                "$signed" | "$unsigned" => {
                    let is_signed = s == "$signed";
                    let inner = if self.eat_sym("(") {
                        let e = self.parse_expr()?;
                        let _ = self.eat_sym(")");
                        e
                    } else {
                        ProcExpr::Literal {
                            aval: 0,
                            bval: 0,
                            width: 32,
                            is_unsized_fill: false,
                            is_signed,
                        }
                    };
                    Ok(ProcExpr::CastSigned {
                        is_signed,
                        expr: Box::new(inner),
                    })
                }
                "$size" | "$left" | "$right" | "$low" | "$high" | "$increment"
                | "$sformatf" | "$countbits" | "$countones" | "$isunknown"
                | "$onehot" | "$onehot0" => {
                    let mut args = Vec::new();
                    if self.eat_sym("(") {
                        while let Some(_) = self.peek() {
                            if self.eat_sym(")") {
                                break;
                            }
                            if let Ok(e) = self.parse_expr() {
                                args.push(e);
                            }
                            let _ = self.eat_sym(",");
                        }
                    }
                    Ok(ProcExpr::Call { name: s.clone(), args })
                }
                "$urandom" | "$random" | "$urandom_range" => {
                    let unsigned = s != "$random";
                    if self.eat_sym("(") {
                        while let Some(_) = self.peek() {
                            if self.eat_sym(")") {
                                break;
                            }
                            let _ = self.parse_expr();
                            let _ = self.eat_sym(",");
                        }
                    }
                    Ok(ProcExpr::Random { unsigned })
                }
                _ => {
                    if self.eat_sym("(") {
                        while let Some(_) = self.peek() {
                            if self.eat_sym(")") {
                                break;
                            }
                            let _ = self.parse_expr();
                            let _ = self.eat_sym(",");
                        }
                    }
                    Ok(ProcExpr::Literal {
                        aval: 0,
                        bval: 0,
                        width: 32,
                        is_unsized_fill: false,
                        is_signed: false,
                    })
                }
            },
            TokKind::Ident(mut name) => {
                // Package-scoped reference: `pkg::symbol`.
                if self.is_sym(":")
                    && matches!(self.peek_n(1).map(|t| &t.kind), Some(TokKind::Sym(s)) if s == ":")
                {
                    self.pos += 2;
                    let member = self.expect_ident()?;
                    if let Some((consts, _, econsts)) = self.packages.get(&name) {
                        if let Some(&v) = consts.get(&member).or_else(|| econsts.get(&member)) {
                            return Ok(ProcExpr::Literal {
                                aval: v as u64,
                                bval: 0,
                                width: 32,
                                is_unsized_fill: false,
                                is_signed: true,
                            });
                        }
                    }
                    name.push_str("::");
                    name.push_str(&member);
                }
                if name == "null" {
                    return Ok(ProcExpr::Literal {
                        aval: 0,
                        bval: 0,
                        width: 64,
                        is_unsized_fill: false,
                        is_signed: false,
                    });
                }
                if name == "new" && self.eat_sym("[") {
                    let size = self.parse_expr()?;
                    let _ = self.eat_sym("]");
                    let mut args = vec![size];
                    if self.eat_sym("(") {
                        if !self.is_sym(")") {
                            args.push(self.parse_expr()?);
                        }
                        let _ = self.eat_sym(")");
                    }
                    return Ok(ProcExpr::Call {
                        name: "$new_array".to_string(),
                        args,
                    });
                }
                if name == "new" {
                    if self.eat_sym("(") {
                        let mut args = Vec::new();
                        while let Some(_) = self.peek() {
                            if self.eat_sym(")") {
                                break;
                            }
                            if self.is_sym(",") {
                                args.push(ProcExpr::Ident(DEFAULT_ARG.to_string()));
                            } else {
                                args.push(self.parse_expr()?);
                            }
                            if !self.eat_sym(",") {
                                let _ = self.eat_sym(")");
                                break;
                            }
                        }
                        return Ok(ProcExpr::NewObj {
                            class_type: None,
                            args,
                            copy_of: None,
                        });
                    } else if matches!(self.peek().map(|t| &t.kind), Some(TokKind::Ident(_)))
                        && !self.is_kw("else")
                        && !self.is_kw("end")
                    {
                        let copy_expr = self.parse_expr()?;
                        return Ok(ProcExpr::NewObj {
                            class_type: None,
                            args: Vec::new(),
                            copy_of: Some(Box::new(copy_expr)),
                        });
                    } else {
                        return Ok(ProcExpr::NewObj {
                            class_type: None,
                            args: Vec::new(),
                            copy_of: None,
                        });
                    }
                }
                // Static cast like logic'(expr), int'(expr), or param_width'(expr)
                if matches!(self.peek().map(|t| &t.kind), Some(TokKind::Sym(s)) if s == "'")
                    && matches!(self.peek_n(1).map(|t| &t.kind), Some(TokKind::Sym(s)) if s == "(")
                {
                    self.pos += 2;
                    let inner = self.parse_expr()?;
                    let _ = self.eat_sym(")");
                    if name == "signed" || name == "unsigned" {
                        return Ok(ProcExpr::CastSigned {
                            is_signed: name == "signed",
                            expr: Box::new(inner),
                        });
                    }
                    if name == "real" || name == "realtime" || name == "shortreal" {
                        return Ok(ProcExpr::RealCast(Box::new(inner)));
                    }
                    let cast_spec = match name.as_str() {
                        "byte" => Some((8, Some(true))),
                        "shortint" => Some((16, Some(true))),
                        "int" | "integer" => Some((32, Some(true))),
                        "longint" => Some((64, Some(true))),
                        "time" => Some((64, Some(false))),
                        "logic" | "bit" | "reg" => Some((1, Some(false))),
                        _ => self
                            .enums
                            .get(&name)
                            .map(|ed| (ed.width.clamp(1, 64), Some(ed.is_signed)))
                            .or_else(|| {
                                self.constants
                                    .get(&name)
                                    .map(|&w| ((w.max(1) as u32).clamp(1, 64), None))
                            }),
                    };
                    if let Some((width, is_signed)) = cast_spec {
                        return Ok(ProcExpr::WidthCast {
                            width,
                            is_signed,
                            expr: Box::new(inner),
                        });
                    }
                    return Ok(inner);
                }
                // Packed-struct member access: `var.member[.member]...`.
                if self.is_sym(".")
                    && matches!(self.peek_n(1).map(|t| &t.kind), Some(TokKind::Ident(_)))
                    && !matches!(self.peek_n(2).map(|t| &t.kind), Some(TokKind::Sym(s)) if s == "(")
                {
                    let member_name = match self.peek_n(1).map(|t| &t.kind) {
                        Some(TokKind::Ident(m)) => m.clone(),
                        _ => String::new(),
                    };
                    if let Some(ty) = self.struct_vars.get(&name).cloned() {
                        if let Some((msb, lsb)) = self.follow_struct_members(ty.clone(), 0) {
                            let pe = self
                                .structs
                                .get(&ty)
                                .and_then(|sd| sd.members.get(&member_name))
                                .and_then(|m| m.packed_elem);
                            if self.eat_sym("[") {
                                let first = self.parse_expr()?;
                                if self.eat_sym(":") {
                                    let second = self.parse_expr()?;
                                    let _ = self.eat_sym("]");
                                    let h = self
                                        .eval_const_expr(&first)
                                        .unwrap_or(0)
                                        .max(0) as usize;
                                    let l = self
                                        .eval_const_expr(&second)
                                        .unwrap_or(0)
                                        .max(0) as usize;
                                    return Ok(ProcExpr::PartSelect {
                                        name,
                                        msb: lsb + h.max(l),
                                        lsb: lsb + h.min(l),
                                    });
                                }
                                let _ = self.eat_sym("]");
                                if let Some((ew, plo)) = pe {
                                    let base = self.packed_elem_base(first, ew, plo, lsb as u32);
                                    return Ok(ProcExpr::IndexedPartSelect {
                                        name,
                                        base: Box::new(base),
                                        width: Box::new(ProcExpr::Literal {
                                            aval: ew as u64,
                                            bval: 0,
                                            width: 32,
                                            is_unsized_fill: false,
                                            is_signed: true,
                                        }),
                                        ascending: true,
                                    });
                                }
                                let i = self.eval_const_expr(&first).unwrap_or(0).max(0) as usize;
                                return Ok(ProcExpr::PartSelect {
                                    name,
                                    msb: lsb + i,
                                    lsb: lsb + i,
                                });
                            }
                            return Ok(ProcExpr::PartSelect { name, msb, lsb });
                        }
                    }
                }
                // Hierarchical signal / object property / method access (`u_dut.state`, `obj.base.x`, `obj.method()`).
                while self.is_sym(".")
                    && matches!(self.peek_n(1).map(|t| &t.kind), Some(TokKind::Ident(_)))
                {
                    if matches!(self.peek_n(2).map(|t| &t.kind), Some(TokKind::Sym(s)) if s == "(")
                    {
                        self.pos += 1;
                        let method = self.expect_ident()?;
                        if !self.class_vars.contains_key(&name)
                            && matches!(
                                method.as_str(),
                                "first" | "last" | "num" | "next" | "prev"
                            )
                        {
                            let mut margs = Vec::new();
                            if self.eat_sym("(") {
                                loop {
                                    if self.eat_sym(")") {
                                        break;
                                    }
                                    margs.push(self.parse_expr()?);
                                    if !self.eat_sym(",") {
                                        let _ = self.eat_sym(")");
                                        break;
                                    }
                                }
                            }
                            return Ok(ProcExpr::EnumMethod {
                                name,
                                method,
                                args: margs,
                            });
                        }
                        if !self.class_vars.contains_key(&name) && method == "size" {
                            let _ = self.eat_sym("(");
                            let _ = self.eat_sym(")");
                            return Ok(ProcExpr::Call {
                                name: format!("{name}.size"),
                                args: Vec::new(),
                            });
                        }
                        if !self.class_vars.contains_key(&name)
                            && matches!(
                                method.as_str(),
                                "len" | "substr" | "toupper" | "tolower" | "atoi" | "atohex"
                                    | "atobin" | "atooct" | "atoreal" | "itoa" | "getc" | "putc"
                                    | "name"
                            )
                        {
                            let mut margs = Vec::new();
                            if self.eat_sym("(") {
                                loop {
                                    if self.eat_sym(")") {
                                        break;
                                    }
                                    margs.push(self.parse_expr()?);
                                    if !self.eat_sym(",") {
                                        let _ = self.eat_sym(")");
                                        break;
                                    }
                                }
                            }
                            return Ok(ProcExpr::StrMethod {
                                recv: Box::new(ProcExpr::Ident(name)),
                                method,
                                args: margs,
                            });
                        }
                        name.push('.');
                        name.push_str(&method);
                        break;
                    }
                    self.pos += 1;
                    if let Ok(seg) = self.expect_ident() {
                        if !self.class_vars.contains_key(&name)
                            && matches!(seg.as_str(), "size" | "pop_front" | "pop_back")
                        {
                            return Ok(ProcExpr::Call {
                                name: format!("{name}.{seg}"),
                                args: Vec::new(),
                            });
                        }
                        if !self.class_vars.contains_key(&name)
                            && matches!(
                                seg.as_str(),
                                "first" | "last" | "num" | "next" | "prev"
                            )
                        {
                            return Ok(ProcExpr::EnumMethod {
                                name,
                                method: seg,
                                args: Vec::new(),
                            });
                        }
                        name.push('.');
                        name.push_str(&seg);
                    }
                }
                if self.eat_sym("(") {
                    let mut args = Vec::new();
                    while let Some(_) = self.peek() {
                        if self.eat_sym(")") {
                            break;
                        }
                        // An empty positional slot (`f(5, , 3)`) leaves the
                        // callee's declared default in effect.
                        if self.is_sym(",") {
                            args.push(ProcExpr::Ident(DEFAULT_ARG.to_string()));
                        } else {
                            args.push(self.parse_expr()?);
                        }
                        if !self.eat_sym(",") {
                            let _ = self.eat_sym(")");
                            break;
                        }
                    }
                    return Ok(ProcExpr::Call { name, args });
                }
                if !self.is_sym("[") {
                    if let Some(&rf) = self.constants_real.get(&name) {
                        return Ok(ProcExpr::RealLiteral(rf));
                    }
                    if let Some(&(val, w, s)) = self.constants_4state.get(&name) {
                        return Ok(ProcExpr::Literal {
                            aval: val.aval,
                            bval: val.bval,
                            width: w,
                            is_unsized_fill: false,
                            is_signed: s,
                        });
                    }
                    if let Some(&val) = self.constants.get(&name) {
                        return Ok(ProcExpr::Literal {
                            aval: val as u64,
                            bval: 0,
                            width: 32,
                            is_unsized_fill: false,
                            is_signed: true,
                        });
                    }
                }
                if self.eat_sym("[") {
                    if matches!(self.peek().map(|t| &t.kind), Some(TokKind::SysIdent(s)) if s == "$") {
                        self.pos += 1;
                        let _ = self.eat_sym("]");
                        let idx = ProcExpr::Binary {
                            op: BinaryOp::Sub,
                            lhs: Box::new(ProcExpr::Call {
                                name: format!("{name}.size"),
                                args: Vec::new(),
                            }),
                            rhs: Box::new(ProcExpr::Literal {
                                aval: 1,
                                bval: 0,
                                width: 32,
                                is_unsized_fill: false,
                                is_signed: true,
                            }),
                        };
                        return Ok(ProcExpr::ArrayIndex {
                            name,
                            index: Box::new(idx),
                            index2: None,
                        });
                    }
                    let first = self.parse_expr()?;
                    if let Some(dims) = self.packed_dims_sigs.get(&name).cloned() {
                        if self.eat_sym(":") {
                            let second = self.parse_expr()?;
                            let _ = self.eat_sym("]");
                            let (l0, r0, ew0) = dims[0];
                            let off1 = self.packed_dim_offset(first, l0, r0, ew0);
                            let off2 = self.packed_dim_offset(second, l0, r0, ew0);
                            let h = self.eval_const_expr(&off1).unwrap_or(0).max(0) as usize;
                            let l = self.eval_const_expr(&off2).unwrap_or(0).max(0) as usize;
                            return Ok(ProcExpr::PartSelect {
                                name,
                                msb: h.max(l) + (ew0.saturating_sub(1) as usize),
                                lsb: h.min(l),
                            });
                        }
                        let _ = self.eat_sym("]");
                        let (base, w) = self.parse_packed_dims_access(&dims, first);
                        return Ok(ProcExpr::IndexedPartSelect {
                            name,
                            base: Box::new(base),
                            width: Box::new(w),
                            ascending: true,
                        });
                    }
                    if let Some(&(ew, _tw, plo)) = self.packed_array_sigs.get(&name) {
                        if self.eat_sym(":") {
                            let second = self.parse_expr()?;
                            let _ = self.eat_sym("]");
                            let h = self.eval_const_expr(&first).unwrap_or(0).max(0) as usize;
                            let l = self.eval_const_expr(&second).unwrap_or(0).max(0) as usize;
                            return Ok(ProcExpr::PartSelect {
                                name,
                                msb: h.max(l),
                                lsb: h.min(l),
                            });
                        }
                        let _ = self.eat_sym("]");
                        let base = self.packed_elem_base(first, ew, plo, 0);
                        let (base, w) = self.take_subselect(base, ew);
                        return Ok(ProcExpr::IndexedPartSelect {
                            name,
                            base: Box::new(base),
                            width: Box::new(w),
                            ascending: true,
                        });
                    }
                    if self.eat_sym("+:") {
                        let width = Box::new(self.parse_expr()?);
                        let _ = self.eat_sym("]");
                        Ok(ProcExpr::IndexedPartSelect {
                            name,
                            base: Box::new(first),
                            width,
                            ascending: true,
                        })
                    } else if self.eat_sym("-:") {
                        let width = Box::new(self.parse_expr()?);
                        let _ = self.eat_sym("]");
                        Ok(ProcExpr::IndexedPartSelect {
                            name,
                            base: Box::new(first),
                            width,
                            ascending: false,
                        })
                    } else if self.eat_sym(":") {
                        let lsb = self
                            .parse_expr()
                            .ok()
                            .and_then(|e| self.eval_const_expr(&e))
                            .unwrap_or(0)
                            .max(0) as usize;
                        let msb = self.eval_const_expr(&first).unwrap_or(lsb as i64).max(0) as usize;
                        let _ = self.eat_sym("]");
                        let lo_adj = self.signal_lsb.get(&name).copied().unwrap_or(0).max(0) as usize;
                        Ok(ProcExpr::PartSelect {
                            name,
                            msb: msb.saturating_sub(lo_adj),
                            lsb: lsb.saturating_sub(lo_adj),
                        })
                    } else {
                        let _ = self.eat_sym("]");
                        if let Some((lo1, _d1, lo2, d2, ew)) =
                            self.struct_array_2d_dims.get(&name).copied()
                        {
                            if self.eat_sym("[") {
                                let second = self.parse_expr()?;
                                let _ = self.eat_sym("]");
                                if let (Some(i1), Some(i2)) =
                                    (self.eval_const_expr(&first), self.eval_const_expr(&second))
                                {
                                    let flat = (i1 - lo1) * (d2 as i64) + (i2 - lo2);
                                    let off = flat * ew as i64;
                                    if off >= 0 {
                                        return Ok(ProcExpr::PartSelect {
                                            name,
                                            msb: off as usize + ew.max(1) as usize - 1,
                                            lsb: off as usize,
                                        });
                                    }
                                }
                            }
                        }
                        // `array_of_structs[i].member` (or the whole element
                        // `array_of_structs[i]`) — resolve the member's range
                        // within one element, then add the element's bit offset.
                        if let Some((elem_ty, elem_w, lo, _)) =
                            self.struct_array_vars.get(&name).cloned()
                        {
                            if !self.known_arrays.contains(&name) {
                                let idx_c = self.eval_const_expr(&first);
                                let rel = if self.is_sym(".") {
                                    self.follow_struct_members(elem_ty, 0)
                                } else {
                                    Some((elem_w.max(1) as usize - 1, 0usize))
                                };
                                if let Some((msb_r, lsb_r)) = rel {
                                    let width = (msb_r - lsb_r + 1).max(1) as u32;
                                    if let Some(idx) = idx_c {
                                        let off = (idx - lo) * elem_w as i64;
                                        if off >= 0 {
                                            let base = off as usize;
                                            return Ok(ProcExpr::PartSelect {
                                                name,
                                                msb: base + msb_r,
                                                lsb: base + lsb_r,
                                            });
                                        }
                                    } else {
                                        // Runtime index: use an indexed part
                                        // select whose base is computed at run
                                        // time.
                                        let lit = |v: u64| ProcExpr::Literal {
                                            aval: v,
                                            bval: 0,
                                            width: 32,
                                            is_unsized_fill: false,
                                            is_signed: true,
                                        };
                                        let idx_expr = if lo != 0 {
                                            ProcExpr::Binary {
                                                op: BinaryOp::Sub,
                                                lhs: Box::new(first.clone()),
                                                rhs: Box::new(lit(lo as u64)),
                                            }
                                        } else {
                                            first.clone()
                                        };
                                        let mut base = ProcExpr::Binary {
                                            op: BinaryOp::Mul,
                                            lhs: Box::new(idx_expr),
                                            rhs: Box::new(lit(elem_w as u64)),
                                        };
                                        if lsb_r != 0 {
                                            base = ProcExpr::Binary {
                                                op: BinaryOp::Add,
                                                lhs: Box::new(base),
                                                rhs: Box::new(lit(lsb_r as u64)),
                                            };
                                        }
                                        return Ok(ProcExpr::IndexedPartSelect {
                                            name,
                                            base: Box::new(base),
                                            width: Box::new(lit(width as u64)),
                                            ascending: true,
                                        });
                                    }
                                }
                            }
                        }
                        if self.instance_arrays.contains(&name) && self.is_sym(".") {
                            if let Some(idx) = self.eval_const_expr(&first) {
                                let mut full = format!("{name}[{idx}]");
                                while self.is_sym(".")
                                    && matches!(self.peek_n(1).map(|t| &t.kind), Some(TokKind::Ident(_)))
                                {
                                    self.pos += 1;
                                    if let Ok(seg) = self.expect_ident() {
                                        full.push('.');
                                        full.push_str(&seg);
                                    }
                                }
                                return Ok(ProcExpr::Ident(full));
                            }
                        }
                        let mut res_expr = if self.known_arrays.contains(&name) {
                            let has_dim2 = self
                                .array_dims
                                .get(&name)
                                .map(|d| d.3 > 0)
                                .unwrap_or(false);
                            let index2 = if has_dim2 && self.eat_sym("[") {
                                let e2 = self.parse_expr().ok();
                                let is_range = self.eat_sym(":");
                                if is_range {
                                    let _ = self.parse_expr();
                                }
                                let _ = self.eat_sym("]");
                                if is_range { None } else { e2.map(Box::new) }
                            } else {
                                None
                            };
                            ProcExpr::ArrayIndex {
                                name,
                                index: Box::new(first),
                                index2,
                            }
                        } else {
                            let adj_first = if let Some(&lo) = self.signal_lsb.get(&name) {
                                ProcExpr::Binary {
                                    op: BinaryOp::Sub,
                                    lhs: Box::new(first),
                                    rhs: Box::new(ProcExpr::Literal {
                                        aval: lo as u64,
                                        bval: 0,
                                        width: 32,
                                        is_unsized_fill: false,
                                        is_signed: true,
                                    }),
                                }
                            } else {
                                first
                            };
                            ProcExpr::BitSelect {
                                name,
                                index: Box::new(adj_first),
                            }
                        };
                        while self.eat_sym("[") {
                            let sub_first = self.parse_expr()?;
                            if self.eat_sym(":") {
                                let sub_second = self.parse_expr()?;
                                let _ = self.eat_sym("]");
                                let h = self.eval_const_expr(&sub_first).unwrap_or(0).max(0) as usize;
                                let l = self.eval_const_expr(&sub_second).unwrap_or(0).max(0) as usize;
                                res_expr = ProcExpr::ExprPartSelect {
                                    base: Box::new(res_expr),
                                    msb: h.max(l),
                                    lsb: h.min(l),
                                };
                            } else {
                                let _ = self.eat_sym("]");
                                res_expr = ProcExpr::ExprBitSelect {
                                    base: Box::new(res_expr),
                                    index: Box::new(sub_first),
                                };
                            }
                        }
                        Ok(res_expr)
                    }
                } else {
                    Ok(ProcExpr::Ident(name))
                }
            }
            other => Err(format!(
                "Unexpected token in expression at line {}: {:?}",
                tok.line, other
            )),
        }
    }

    fn is_const_real_expr(&self, expr: &ProcExpr) -> bool {
        match expr {
            ProcExpr::RealLiteral(_) | ProcExpr::RealCast(_) => true,
            ProcExpr::Ident(n) => self.constants_real.contains_key(n),
            ProcExpr::Unary { expr, .. } => self.is_const_real_expr(expr),
            ProcExpr::Binary { op, lhs, rhs } => {
                !matches!(
                    op,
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
                ) && (self.is_const_real_expr(lhs) || self.is_const_real_expr(rhs))
            }
            ProcExpr::Ternary {
                then_expr,
                else_expr,
                ..
            } => self.is_const_real_expr(then_expr) || self.is_const_real_expr(else_expr),
            _ => false,
        }
    }

    fn eval_const_real(&self, expr: &ProcExpr) -> Option<f64> {
        match expr {
            ProcExpr::RealLiteral(f) => Some(*f),
            ProcExpr::RealCast(inner) => self.eval_const_real(inner),
            ProcExpr::Ident(n) => {
                if let Some(&f) = self.constants_real.get(n) {
                    Some(f)
                } else {
                    self.eval_const_expr(expr).map(|i| i as f64)
                }
            }
            ProcExpr::Unary { op, expr } => {
                let v = self.eval_const_real(expr)?;
                match op {
                    UnaryOp::Plus => Some(v),
                    UnaryOp::Neg => Some(-v),
                    _ => None,
                }
            }
            ProcExpr::Binary { op, lhs, rhs } => {
                let l = self.eval_const_real(lhs)?;
                let r = self.eval_const_real(rhs)?;
                match op {
                    BinaryOp::Add => Some(l + r),
                    BinaryOp::Sub => Some(l - r),
                    BinaryOp::Mul => Some(l * r),
                    BinaryOp::Div => Some(l / r),
                    BinaryOp::Pow => Some(l.powf(r)),
                    _ => None,
                }
            }
            ProcExpr::Ternary {
                cond,
                then_expr,
                else_expr,
            } => {
                let c = self.eval_const_real(cond)?;
                if c != 0.0 {
                    self.eval_const_real(then_expr)
                } else {
                    self.eval_const_real(else_expr)
                }
            }
            _ => self.eval_const_expr(expr).map(|v| v as f64),
        }
    }

    fn eval_const_expr(&self, expr: &ProcExpr) -> Option<i64> {
        match expr {
            ProcExpr::Literal { aval, bval, is_unsized_fill, .. } if *bval == 0 => {
                Some(if *is_unsized_fill { (*aval & 1) as i64 } else { *aval as i64 })
            }
            ProcExpr::Ident(n) => self.constants.get(n).copied(),
            ProcExpr::Clog2(inner) => {
                let v = self.eval_const_expr(inner)?;
                if v <= 1 {
                    Some(0)
                } else {
                    Some(((v as u64 - 1).ilog2() + 1) as i64)
                }
            }
            ProcExpr::CastSigned { expr, .. } => self.eval_const_expr(expr),
            ProcExpr::WidthCast { width, is_signed, expr } => {
                let mut v = self.eval_const_expr(expr)?;
                let w = (*width).clamp(1, 64);
                let mask = width_mask_64(w);
                v = (v as u64 & mask) as i64;
                if is_signed.unwrap_or(false) && w < 64 {
                    let shift = 64 - w;
                    v = ((v << shift) as i64) >> shift;
                }
                Some(v)
            }
            ProcExpr::Unary { op, expr } => {
                let v = self.eval_const_expr(expr)?;
                match op {
                    UnaryOp::Plus => Some(v),
                    UnaryOp::Neg => Some(v.wrapping_neg()),
                    UnaryOp::BitNot => Some(!v),
                    UnaryOp::Not => Some(if v == 0 { 1 } else { 0 }),
                    UnaryOp::RedAnd => Some(if v == -1 { 1 } else { 0 }),
                    UnaryOp::RedNand => Some(if v == -1 { 0 } else { 1 }),
                    UnaryOp::RedOr => Some(if v != 0 { 1 } else { 0 }),
                    UnaryOp::RedNor => Some(if v == 0 { 1 } else { 0 }),
                    UnaryOp::RedXor => Some((v.count_ones() & 1) as i64),
                    UnaryOp::RedXnor => Some(1 - (v.count_ones() & 1) as i64),
                }
            }
            ProcExpr::Binary { op, lhs, rhs } => {
                let l = self.eval_const_expr(lhs)?;
                let r = self.eval_const_expr(rhs)?;
                match op {
                    BinaryOp::Add => Some(l.wrapping_add(r)),
                    BinaryOp::Sub => Some(l.wrapping_sub(r)),
                    BinaryOp::Mul => Some(l.wrapping_mul(r)),
                    BinaryOp::Div if r != 0 => Some(l.wrapping_div(r)),
                    BinaryOp::Mod if r != 0 => Some(l.wrapping_rem(r)),
                    BinaryOp::Div | BinaryOp::Mod => None,
                    BinaryOp::Pow => {
                        if r < 0 {
                            Some(0)
                        } else if r >= 63 {
                            Some(0)
                        } else {
                            Some(l.wrapping_pow(r as u32))
                        }
                    }
                    BinaryOp::BitAnd => Some(l & r),
                    BinaryOp::BitNand => Some(!(l & r)),
                    BinaryOp::BitOr => Some(l | r),
                    BinaryOp::BitNor => Some(!(l | r)),
                    BinaryOp::BitXor => Some(l ^ r),
                    BinaryOp::BitXnor => Some(!(l ^ r)),
                    BinaryOp::LogAnd => Some(if l != 0 && r != 0 { 1 } else { 0 }),
                    BinaryOp::LogOr => Some(if l != 0 || r != 0 { 1 } else { 0 }),
                    BinaryOp::Equiv => Some(if (l != 0) == (r != 0) { 1 } else { 0 }),
                    BinaryOp::Eq | BinaryOp::CaseEq | BinaryOp::WildEq => {
                        Some(if l == r { 1 } else { 0 })
                    }
                    BinaryOp::Neq | BinaryOp::CaseNeq | BinaryOp::WildNeq => {
                        Some(if l != r { 1 } else { 0 })
                    }
                    BinaryOp::Lt => Some(if l < r { 1 } else { 0 }),
                    BinaryOp::Le => Some(if l <= r { 1 } else { 0 }),
                    BinaryOp::Gt => Some(if l > r { 1 } else { 0 }),
                    BinaryOp::Ge => Some(if l >= r { 1 } else { 0 }),
                    BinaryOp::Shl => Some((l as u64).checked_shl(r as u32).unwrap_or(0) as i64),
                    BinaryOp::Shr => Some((l as u64).checked_shr(r as u32).unwrap_or(0) as i64),
                    BinaryOp::AShr => Some(if r >= 64 {
                        if l < 0 { -1 } else { 0 }
                    } else if r >= 0 {
                        l.wrapping_shr(r as u32)
                    } else {
                        0
                    }),
                }
            }
            ProcExpr::Ternary {
                cond,
                then_expr,
                else_expr,
            } => {
                if self.eval_const_expr(cond)? != 0 {
                    self.eval_const_expr(then_expr)
                } else {
                    self.eval_const_expr(else_expr)
                }
            }
            ProcExpr::Concat(parts) => {
                let mut acc: u64 = 0;
                let mut shift = 0u32;
                for p in parts.iter().rev() {
                    let w = self.const_expr_width(p);
                    let v = self.eval_const_expr(p)? as u64;
                    if shift < 64 {
                        let m = if w >= 64 { u64::MAX } else { (1u64 << w) - 1 };
                        acc |= (v & m) << shift;
                    }
                    shift = shift.saturating_add(w);
                }
                Some(acc as i64)
            }
            ProcExpr::RepeatConcat { count, parts } => {
                let n = self.eval_const_expr(count)?.clamp(0, 64) as u32;
                let mut unit: u64 = 0;
                let mut unit_w = 0u32;
                for p in parts.iter().rev() {
                    let w = self.const_expr_width(p);
                    let v = self.eval_const_expr(p)? as u64;
                    if unit_w < 64 {
                        let m = if w >= 64 { u64::MAX } else { (1u64 << w) - 1 };
                        unit |= (v & m) << unit_w;
                    }
                    unit_w = unit_w.saturating_add(w);
                }
                let mut acc: u64 = 0;
                let mut shift = 0u32;
                let um = if unit_w >= 64 { u64::MAX } else { (1u64 << unit_w) - 1 };
                for _ in 0..n {
                    if shift >= 64 || unit_w == 0 {
                        break;
                    }
                    acc |= (unit & um) << shift;
                    shift = shift.saturating_add(unit_w);
                }
                Some(acc as i64)
            }
            ProcExpr::Call { name, args } => {
                let cd = self
                    .pending_import_callables
                    .get(name)
                    .or_else(|| self.root_callables.get(name))
                    .or_else(|| {
                        name.split_once("::")
                            .and_then(|(p, f)| self.pkg_callables_by_pkg.get(p).and_then(|m| m.get(f)))
                    })
                    .or_else(|| self.pkg_callables.get(name));
                let cd = cd?.clone();
                let mut arg_vals = Vec::with_capacity(args.len());
                for a in args {
                    arg_vals.push(self.eval_const_expr(a)?);
                }
                self.eval_const_callable(&cd, &arg_vals)
            }
            _ => None,
        }
    }

    fn eval_const_callable(&self, cd: &CallableDecl, arg_vals: &[i64]) -> Option<i64> {
        let mut env: HashMap<String, i64> = HashMap::new();
        for (i, a) in cd.args.iter().enumerate() {
            if let Some(&v) = arg_vals.get(i) {
                env.insert(a.name.clone(), v);
            }
        }
        let mut ret: Option<i64> = None;
        for st in &cd.body {
            match st {
                ProcStmt::BlockingAssign {
                    target: AssignTarget::Signal(n),
                    expr,
                    ..
                } => {
                    let v = eval_const_with_env(self, expr, &env)?;
                    if n == &cd.name {
                        ret = Some(v);
                    } else {
                        env.insert(n.clone(), v);
                    }
                }
                ProcStmt::Return(Some(expr)) => {
                    return eval_const_with_env(self, expr, &env);
                }
                _ => {}
            }
        }
        ret
    }

    fn eval_const_4state(&self, expr: &ProcExpr) -> Option<(Logic4Val, u32, bool)> {
        match expr {
            ProcExpr::Literal {
                aval,
                bval,
                width,
                is_unsized_fill,
                is_signed,
            } => {
                let (v, w) = if *is_unsized_fill {
                    (Logic4Val::new(*aval & 1, *bval & 1), 1)
                } else {
                    let w = (*width).clamp(1, 64);
                    let m = width_mask_64(w);
                    (Logic4Val::new(*aval & m, *bval & m), w)
                };
                Some((v, w, *is_signed))
            }
            ProcExpr::Ident(n) => {
                if let Some(&res) = self.constants_4state.get(n) {
                    return Some(res);
                }
                self.constants
                    .get(n)
                    .map(|&v| (Logic4Val::from_u64(v as u64), 32, true))
            }
            ProcExpr::CastSigned { is_signed, expr } => {
                let (v, w, _) = self.eval_const_4state(expr)?;
                Some((v, w, *is_signed))
            }
            ProcExpr::WidthCast {
                width,
                is_signed,
                expr,
            } => {
                let (mut v, sw, ss) = self.eval_const_4state(expr)?;
                let dw = (*width).clamp(1, 64);
                if dw > sw && ss && sw > 0 {
                    let sbit = 1u64 << (sw - 1);
                    let ext = !width_mask_64(sw);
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
                let dm = width_mask_64(dw);
                Some((
                    Logic4Val::new(v.aval & dm, v.bval & dm),
                    dw,
                    is_signed.unwrap_or(ss),
                ))
            }
            ProcExpr::Clog2(inner) => {
                let (v, w, _) = self.eval_const_4state(inner)?;
                let m = width_mask_64(w);
                if (v.bval & m) != 0 {
                    return Some((Logic4Val::X, 32, true));
                }
                let val = v.aval & m;
                let res = if val <= 1 { 0 } else { (val - 1).ilog2() as u64 + 1 };
                Some((Logic4Val::from_u64(res), 32, true))
            }
            ProcExpr::Unary { op, expr } => {
                let (v, w, s) = self.eval_const_4state(expr)?;
                let m = width_mask_64(w);
                let has_xz = (v.bval & m) != 0;
                match op {
                    UnaryOp::Plus => Some((Logic4Val::new(v.aval & m, v.bval & m), w, s)),
                    UnaryOp::Neg => {
                        if has_xz {
                            Some((Logic4Val::X, w, s))
                        } else {
                            let val = if s && w < 64 {
                                let shift = 64 - w;
                                ((((v.aval & m) << shift) as i64) >> shift).wrapping_neg() as u64
                            } else {
                                (v.aval & m).wrapping_neg()
                            };
                            Some((Logic4Val::from_u64(val & m), w, s))
                        }
                    }
                    UnaryOp::BitNot => Some((Logic4Val::new((!v.aval) & m, v.bval & m), w, s)),
                    UnaryOp::Not => {
                        if has_xz {
                            Some((Logic4Val::SCALAR_X, 1, false))
                        } else {
                            Some((Logic4Val::scalar_bool((v.aval & m) == 0), 1, false))
                        }
                    }
                    _ => {
                        if has_xz {
                            Some((Logic4Val::SCALAR_X, 1, false))
                        } else {
                            let r = match op {
                                UnaryOp::RedAnd => (v.aval & m) == m,
                                UnaryOp::RedNand => (v.aval & m) != m,
                                UnaryOp::RedOr => (v.aval & m) != 0,
                                UnaryOp::RedNor => (v.aval & m) == 0,
                                UnaryOp::RedXor => ((v.aval & m).count_ones() & 1) == 1,
                                UnaryOp::RedXnor => ((v.aval & m).count_ones() & 1) == 0,
                                _ => false,
                            };
                            Some((Logic4Val::scalar_bool(r), 1, false))
                        }
                    }
                }
            }
            ProcExpr::Binary { op, lhs, rhs } => {
                let (l, wl, sl) = self.eval_const_4state(lhs)?;
                let (r, wr, sr) = self.eval_const_4state(rhs)?;
                let ml = width_mask_64(wl);
                let mr = width_mask_64(wr);
                let mw = wl.max(wr);
                let mm = width_mask_64(mw);
                match op {
                    BinaryOp::WildEq | BinaryOp::WildNeq => {
                        let dc = r.bval & mm;
                        let def_mismatch = ((l.aval ^ r.aval) & mm & !dc & !l.bval) != 0;
                        let has_unk = (l.bval & mm & !dc) != 0;
                        let out = if def_mismatch {
                            Logic4Val::scalar_bool(matches!(op, BinaryOp::WildNeq))
                        } else if has_unk {
                            Logic4Val::SCALAR_X
                        } else {
                            Logic4Val::scalar_bool(matches!(op, BinaryOp::WildEq))
                        };
                        Some((out, 1, false))
                    }
                    BinaryOp::Equiv => {
                        if (l.bval & ml) != 0 || (r.bval & mr) != 0 {
                            Some((Logic4Val::SCALAR_X, 1, false))
                        } else {
                            Some((
                                Logic4Val::scalar_bool(((l.aval & ml) != 0) == ((r.aval & mr) != 0)),
                                1,
                                false,
                            ))
                        }
                    }
                    BinaryOp::CaseEq | BinaryOp::CaseNeq => {
                        let eq = (l.aval & mm) == (r.aval & mm) && (l.bval & mm) == (r.bval & mm);
                        let res = if matches!(op, BinaryOp::CaseEq) { eq } else { !eq };
                        Some((Logic4Val::scalar_bool(res), 1, false))
                    }
                    _ => {
                        if (l.bval & ml) == 0 && (r.bval & mr) == 0 {
                            let v = self.eval_const_expr(expr)?;
                            let is_cmp = matches!(
                                op,
                                BinaryOp::Eq
                                    | BinaryOp::Neq
                                    | BinaryOp::Lt
                                    | BinaryOp::Le
                                    | BinaryOp::Gt
                                    | BinaryOp::Ge
                                    | BinaryOp::LogAnd
                                    | BinaryOp::LogOr
                            );
                            if is_cmp {
                                Some((Logic4Val::scalar_bool(v != 0), 1, false))
                            } else {
                                let res_w = if matches!(op, BinaryOp::Shl | BinaryOp::Shr | BinaryOp::AShr) {
                                    wl
                                } else {
                                    mw
                                };
                                let res_s = if matches!(op, BinaryOp::Shl | BinaryOp::Shr | BinaryOp::AShr) {
                                    sl
                                } else {
                                    sl && sr
                                };
                                Some((Logic4Val::from_u64((v as u64) & width_mask_64(res_w)), res_w, res_s))
                            }
                        } else {
                            let is_cmp = matches!(
                                op,
                                BinaryOp::Eq
                                    | BinaryOp::Neq
                                    | BinaryOp::Lt
                                    | BinaryOp::Le
                                    | BinaryOp::Gt
                                    | BinaryOp::Ge
                                    | BinaryOp::LogAnd
                                    | BinaryOp::LogOr
                            );
                            if is_cmp {
                                Some((Logic4Val::SCALAR_X, 1, false))
                            } else {
                                Some((Logic4Val::new(mm, mm), mw, sl && sr))
                            }
                        }
                    }
                }
            }
            _ => self
                .eval_const_expr(expr)
                .map(|v| (Logic4Val::from_u64(v as u64), self.const_expr_width(expr), true)),
        }
    }

    fn const_expr_width(&self, expr: &ProcExpr) -> u32 {
        match expr {
            ProcExpr::Literal { width, .. } => (*width).clamp(1, 64),
            ProcExpr::WideLiteral { width, .. } => *width,
            ProcExpr::CastSigned { expr, .. } => self.const_expr_width(expr),
            ProcExpr::WidthCast { width, .. } => (*width).clamp(1, 64),
            ProcExpr::Concat(parts) => parts.iter().map(|p| self.const_expr_width(p)).sum::<u32>().clamp(1, 64),
            ProcExpr::RepeatConcat { count, parts } => {
                let n = self.eval_const_expr(count).unwrap_or(1).clamp(0, 64) as u32;
                parts.iter().map(|p| self.const_expr_width(p)).sum::<u32>().saturating_mul(n).clamp(1, 64)
            }
            _ => 32,
        }
    }
}

fn stmt_list_has_nba(stmts: &[ProcStmt]) -> bool {
    stmts.iter().any(|s| match s {
        ProcStmt::NonBlockingAssign { .. } => true,
        ProcStmt::IfElse {
            then_body,
            else_body,
            ..
        } => stmt_list_has_nba(then_body) || stmt_list_has_nba(else_body),
        ProcStmt::Case { arms, .. } => arms.iter().any(|(_, b)| stmt_list_has_nba(b)),
        ProcStmt::Repeat { body, .. }
        | ProcStmt::WhileWait { body, .. }
        | ProcStmt::ForLoop { body, .. } => stmt_list_has_nba(body),
        ProcStmt::Fork { branches, .. } => branches.iter().any(|b| stmt_list_has_nba(b)),
        _ => false,
    })
}

fn check_assign_legality(
    target: &AssignTarget,
    expr: &ProcExpr,
    str_sigs: &HashSet<&str>,
    int_sigs: &HashSet<&str>,
) -> Result<(), String> {
    if let AssignTarget::Signal(n) = target {
        if int_sigs.contains(n.as_str()) {
            if let ProcExpr::Ident(rhs) = expr {
                if str_sigs.contains(rhs.as_str()) {
                    return Err(format!(
                        "Cannot assign string '{rhs}' directly to integral variable '{n}' without a cast"
                    ));
                }
            }
        }
    }
    Ok(())
}

fn check_stmts_legality(
    stmts: &[ProcStmt],
    str_sigs: &HashSet<&str>,
    int_sigs: &HashSet<&str>,
) -> Result<(), String> {
    for s in stmts {
        match s {
            ProcStmt::BlockingAssign { target, expr, .. }
            | ProcStmt::NonBlockingAssign { target, expr, .. } => {
                check_assign_legality(target, expr, str_sigs, int_sigs)?;
            }
            ProcStmt::IfElse {
                then_body,
                else_body,
                ..
            } => {
                check_stmts_legality(then_body, str_sigs, int_sigs)?;
                check_stmts_legality(else_body, str_sigs, int_sigs)?;
            }
            ProcStmt::Case { arms, .. } => {
                for (_, b) in arms {
                    check_stmts_legality(b, str_sigs, int_sigs)?;
                }
            }
            ProcStmt::Repeat { body, .. }
            | ProcStmt::WhileWait { body, .. }
            | ProcStmt::ForLoop { body, .. } => {
                check_stmts_legality(body, str_sigs, int_sigs)?;
            }
            _ => {}
        }
    }
    Ok(())
}

fn stmts_have_value_return(stmts: &[ProcStmt]) -> bool {
    stmts.iter().any(|s| match s {
        ProcStmt::Return(Some(_)) => true,
        ProcStmt::IfElse {
            then_body,
            else_body,
            ..
        } => stmts_have_value_return(then_body) || stmts_have_value_return(else_body),
        ProcStmt::Case { arms, .. } => arms.iter().any(|(_, b)| stmts_have_value_return(b)),
        ProcStmt::Repeat { body, .. }
        | ProcStmt::WhileWait { body, .. }
        | ProcStmt::ForLoop { body, .. } => stmts_have_value_return(body),
        _ => false,
    })
}

fn stmt_list_has_timing(stmts: &[ProcStmt]) -> bool {
    stmts.iter().any(|s| match s {
        ProcStmt::Delay { .. } | ProcStmt::DelayPs { .. } | ProcStmt::WaitEvent { .. } => true,
        ProcStmt::IfElse {
            then_body,
            else_body,
            ..
        } => stmt_list_has_timing(then_body) || stmt_list_has_timing(else_body),
        ProcStmt::Case { arms, .. } => arms.iter().any(|(_, b)| stmt_list_has_timing(b)),
        ProcStmt::Repeat { body, .. }
        | ProcStmt::WhileWait { body, .. }
        | ProcStmt::ForLoop { body, .. } => stmt_list_has_timing(body),
        ProcStmt::Fork { .. } | ProcStmt::WaitFork { .. } => true,
        _ => false,
    })
}

fn assign_target_to_expr(t: &AssignTarget) -> ProcExpr {
    match t {
        AssignTarget::Signal(n) => ProcExpr::Ident(n.clone()),
        AssignTarget::BitSelect { name, index } => ProcExpr::BitSelect {
            name: name.clone(),
            index: index.clone(),
        },
        AssignTarget::PartSelect { name, msb, lsb } => ProcExpr::PartSelect {
            name: name.clone(),
            msb: *msb,
            lsb: *lsb,
        },
        AssignTarget::IndexedPartSelect {
            name,
            base,
            width,
            ascending,
        } => ProcExpr::IndexedPartSelect {
            name: name.clone(),
            base: base.clone(),
            width: width.clone(),
            ascending: *ascending,
        },
        AssignTarget::ArrayIndex {
            name,
            index,
            index2,
        } => ProcExpr::ArrayIndex {
            name: name.clone(),
            index: index.clone(),
            index2: index2.clone(),
        },
        AssignTarget::Concat(parts) => {
            ProcExpr::Concat(parts.iter().map(assign_target_to_expr).collect())
        }
    }
}

fn collect_local_gen_names(toks: &[Tok]) -> HashSet<String> {
    let mut names = HashSet::new();
    let mut i = 0usize;
    while i < toks.len() {
        if let TokKind::Ident(kw) = &toks[i].kind {
            if matches!(kw.as_str(), "wire" | "reg" | "logic" | "int" | "integer" | "bit" | "localparam") {
                i += 1;
                while i < toks.len() {
                    if let TokKind::Sym(s) = &toks[i].kind {
                        if s == ";" {
                            break;
                        }
                        if s == "[" {
                            let mut d = 1usize;
                            i += 1;
                            while i < toks.len() && d > 0 {
                                if let TokKind::Sym(bs) = &toks[i].kind {
                                    if bs == "[" {
                                        d += 1;
                                    } else if bs == "]" {
                                        d -= 1;
                                    }
                                }
                                i += 1;
                            }
                            continue;
                        }
                        if s == "=" {
                            let mut pd = 0usize;
                            i += 1;
                            while i < toks.len() {
                                if let TokKind::Sym(es) = &toks[i].kind {
                                    if matches!(es.as_str(), "(" | "[" | "{") {
                                        pd += 1;
                                    } else if matches!(es.as_str(), ")" | "]" | "}") {
                                        pd = pd.saturating_sub(1);
                                    } else if (es == "," || es == ";") && pd == 0 {
                                        break;
                                    }
                                }
                                i += 1;
                            }
                            continue;
                        }
                    } else if let TokKind::Ident(id) = &toks[i].kind {
                        if !matches!(id.as_str(), "signed" | "unsigned") {
                            names.insert(id.clone());
                        }
                    }
                    i += 1;
                }
            } else if i + 1 < toks.len()
                && !matches!(
                    kw.as_str(),
                    "assign"
                        | "always"
                        | "always_comb"
                        | "always_ff"
                        | "always_latch"
                        | "initial"
                        | "if"
                        | "else"
                        | "for"
                        | "while"
                        | "repeat"
                        | "case"
                        | "casez"
                        | "casex"
                        | "endcase"
                        | "begin"
                        | "end"
                        | "input"
                        | "output"
                        | "inout"
                        | "posedge"
                        | "negedge"
                        | "or"
                        | "generate"
                        | "endgenerate"
                        | "genvar"
                )
            {
                let mut scan = i + 1;
                if matches!(toks.get(scan).map(|t| &t.kind), Some(TokKind::Sym(s)) if s == "#") {
                    if matches!(toks.get(scan + 1).map(|t| &t.kind), Some(TokKind::Sym(s)) if s == "(") {
                        scan += 2;
                        let mut d = 1usize;
                        while scan < toks.len() && d > 0 {
                            if let TokKind::Sym(s) = &toks[scan].kind {
                                if s == "(" {
                                    d += 1;
                                } else if s == ")" {
                                    d -= 1;
                                }
                            }
                            scan += 1;
                        }
                    }
                }
                if let Some(Tok {
                    kind: TokKind::Ident(inst_name),
                    ..
                }) = toks.get(scan)
                {
                    let after = if matches!(toks.get(scan + 1).map(|t| &t.kind), Some(TokKind::Sym(s)) if s == "[") {
                        let mut k = scan + 2;
                        let mut d = 1usize;
                        while k < toks.len() && d > 0 {
                            if let TokKind::Sym(s) = &toks[k].kind {
                                if s == "[" {
                                    d += 1;
                                } else if s == "]" {
                                    d -= 1;
                                }
                            }
                            k += 1;
                        }
                        k
                    } else {
                        scan + 1
                    };
                    if matches!(toks.get(after).map(|t| &t.kind), Some(TokKind::Sym(s)) if s == "(") {
                        names.insert(inst_name.clone());
                    }
                }
            }
        }
        i += 1;
    }
    names
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_compile_fifo_controller_and_testbench_procedural_ast() {
        let dut_sv = include_str!("../../../fifo_controller.sv");
        let tb_sv = include_str!("../../../tb_fifo_controller.sv");
        let sys = ProceduralCompiler::compile_sources(
            &[
                ("fifo_controller.sv", dut_sv),
                ("tb_fifo_controller.sv", tb_sv),
            ],
            &[],
            None,
        )
        .expect("compile fifo + tb");

        assert_eq!(sys.top_module, "tb_fifo_controller");
        let dut = &sys.modules["fifo_controller"];
        assert!(dut.enum_constants.contains_key("IDLE"));
        assert!(dut.enum_constants.contains_key("ACK"));
        assert!(!dut.arrays.is_empty());
        assert_eq!(dut.sva_assertions.len(), 1);
        assert!(dut
            .processes
            .iter()
            .any(|p| matches!(p, ProcProcess::AlwaysComb { .. })));
        assert!(dut
            .processes
            .iter()
            .any(|p| matches!(p, ProcProcess::AlwaysFf { .. })));
        assert!(!dut.branch_decls.is_empty());

        let tb = &sys.modules["tb_fifo_controller"];
        assert_eq!(tb.instances.len(), 1);
        assert_eq!(tb.instances[0].module_type, "fifo_controller");
        assert!(tb
            .processes
            .iter()
            .any(|p| matches!(p, ProcProcess::AlwaysPeriodic { delay_ticks: 5, .. })));
    }

    #[test]
    fn test_binary_nand_nor_and_xnor_parse_as_bitwise_operators() {
        let sv = r#"
module bitwise_ops(input logic a, b, output logic nand_o, nor_o, xnor_o);
    assign nand_o = a ~& b;
    assign nor_o = a ~| b;
    assign xnor_o = a ~^ b;
endmodule
"#;
        let sys = ProceduralCompiler::compile_sources(&[("ops.sv", sv)], &[], None)
            .expect("parse binary NAND/NOR/XNOR");
        let module = &sys.modules["bitwise_ops"];
        let operators: Vec<_> = module.processes.iter().filter_map(|p| match p {
            ProcProcess::ContinuousAssign { expr: ProcExpr::Binary { op, .. }, .. } => Some(*op),
            _ => None,
        }).collect();
        assert_eq!(operators, vec![BinaryOp::BitNand, BinaryOp::BitNor, BinaryOp::BitXnor]);
    }

    #[test]
    fn test_preprocessor_macros_includes_and_elsif() {
        let hdr = r#"
`ifdef USE_WIDE
  `define DATA_W 16
`elsif USE_MED
  `define DATA_W 12
`else
  `define DATA_W 8
`endif
`define ADD2(a, b) ((a) + (b))
"#;
        let top = r#"
`include "defs.svh"
module top_pp (
    input  logic [`DATA_W-1:0] a, b,
    output logic [`DATA_W-1:0] y
);
    assign y = `ADD2(a, b);
endmodule
"#;
        let pre = preprocess_directives("`define X 1\n`ifdef X\nwire ok;\n`endif\n", &[]);
        assert!(pre.contains("wire ok;"));
        let sys = ProceduralCompiler::compile_sources(
            &[("defs.svh", hdr), ("top_pp.sv", top)],
            &["USE_MED"],
            None,
        )
        .expect("compile with header and macro");
        let m = &sys.modules["top_pp"];
        let a_sig = m.signals.iter().find(|s| s.name == "a").unwrap();
        let b_sig = m.signals.iter().find(|s| s.name == "b").unwrap();
        let y_sig = m.signals.iter().find(|s| s.name == "y").unwrap();
        assert_eq!(a_sig.width, 12);
        assert_eq!(b_sig.width, 12);
        assert_eq!(y_sig.width, 12);
    }

    #[test]
    fn test_non_ansi_generate_package_and_param_specialization() {
        let sv = r#"
package cfg_pkg;
    localparam int BASE_W = 8;
endpackage

module child #(parameter W = 4) (in_d, out_q);
    input [W-1:0] in_d;
    output reg [W-1:0] out_q;
    always @(in_d) out_q = ~in_d;
endmodule

module top_elaborated;
    import cfg_pkg::*;
    logic [BASE_W-1:0] bus_a, bus_b;
    wire [BASE_W-1:0] rev_a;
    genvar i;
    generate
        for (i = 0; i < BASE_W; i = i + 1) begin : g_rev
            assign rev_a[i] = bus_a[BASE_W - 1 - i];
        end
        if (BASE_W == 8) begin : g_en
            child #(8) u_child (bus_a, bus_b);
        end
    endgenerate
endmodule
"#;
        let sys = ProceduralCompiler::compile_sources(&[("elab.sv", sv)], &[], None)
            .expect("elaborate package + generate + specialization");
        assert_eq!(sys.top_module, "top_elaborated");
        let top = &sys.modules["top_elaborated"];
        let assign_cnt = top
            .processes
            .iter()
            .filter(|p| matches!(p, ProcProcess::ContinuousAssign { .. }))
            .count();
        assert_eq!(assign_cnt, 8);
        assert_eq!(top.instances.len(), 1);
        let child_ty = &top.instances[0].module_type;
        assert!(child_ty.contains("__P_W_8"));
        let child_mod = &sys.modules[child_ty];
        let in_d = child_mod.signals.iter().find(|s| s.name == "in_d").unwrap();
        let out_q = child_mod.signals.iter().find(|s| s.name == "out_q").unwrap();
        assert!(in_d.is_input && out_q.is_output);
        assert_eq!(in_d.width, 8);
        assert_eq!(out_q.width, 8);
        assert!(child_mod.processes.iter().any(|p| matches!(
            p,
            ProcProcess::AlwaysComb { .. } | ProcProcess::Initial { .. }
        )));
    }

    #[test]
    fn test_pass3_arrays_mintypmax_unique_spaced_literals_and_sens_parens() {
        let sv = r#"
module top_p3;
    reg [7:0] a2d [1:4][2:3];
    reg clk, d, q, sel;
    reg [7:0] y;
    localparam [7:0] SP = 8 'D 42;

    always #(2:5:9);

    always @(posedge (clk)) q <= d;

    always @({SP, d}) begin
        unique casez ({2'b10})
            2'b1?: y = a2d[2][3];
            default: y = 8'd0;
        endcase
    end
endmodule
"#;
        let sys = ProceduralCompiler::compile_sources(&[("p3.sv", sv)], &[], None)
            .expect("compile pass3 constructs");
        let top = &sys.modules["top_p3"];
        assert_eq!(top.parameters["SP"], 42);
        assert_eq!(top.arrays.len(), 1);
        let arr = &top.arrays[0];
        assert_eq!(arr.lo_idx, 1);
        assert_eq!(arr.depth, 4);
        assert_eq!(arr.dim2_lo, 2);
        assert_eq!(arr.dim2_depth, 2);
        assert!(top
            .processes
            .iter()
            .any(|p| matches!(p, ProcProcess::AlwaysPeriodic { delay_ticks: 5, .. })));
        assert!(top.processes.iter().any(|p| matches!(
            p,
            ProcProcess::AlwaysFf { sensitivity, .. }
            if sensitivity.iter().any(|(n, e)| n == "clk" && *e == EdgeKind::Posedge)
        )));
    }

    #[test]
    fn test_cli_param_override_dependent_math_and_hier() {
        let sv = r#"
module sub #(parameter int W = 4) (output int ow);
    initial ow = W;
endmodule

module test #(
    parameter int foo = 8,
    parameter int bar = 2,
    parameter int math = bar * foo
);
    int w_out;
    sub u1 (.ow(w_out));
endmodule
"#;
        let sys = ProceduralCompiler::compile_sources_with_options(
            &[("p.sv", sv)],
            &[],
            &[],
            &["test.foo=4", "test.u1.W=16"],
            None,
        )
        .expect("compile with -P overrides");
        let t = &sys.modules["test"];
        assert_eq!(t.parameters["foo"], 4);
        assert_eq!(t.parameters["bar"], 2);
        assert_eq!(t.parameters["math"], 8);
        let child_ty = &t.instances[0].module_type;
        assert_eq!(sys.modules[child_ty].parameters["W"], 16);
    }

    #[test]
    fn test_multi_root_declaration_order_and_explicit_top() {
        let sv = r#"
module z_first;
    final $display("first");
endmodule

module a_second;
    final $display("second");
endmodule
"#;
        let sys_all = ProceduralCompiler::compile_sources(&[("multi.sv", sv)], &[], None)
            .expect("compile multi-root");
        assert_eq!(sys_all.root_modules, vec!["z_first".to_string(), "a_second".to_string()]);
        assert_eq!(sys_all.top_module, "z_first");

        let sys_one = ProceduralCompiler::compile_sources(&[("multi.sv", sv)], &[], Some("a_second"))
            .expect("compile explicit top");
        assert_eq!(sys_one.root_modules, vec!["a_second".to_string()]);
        assert_eq!(sys_one.top_module, "a_second");
    }

    #[test]
    fn test_file_macro_escapes_windows_backslashes() {
        let sv = r#"
module m_file;
    initial $display(`__FILE__);
endmodule
"#;
        let win_path = r"D:\reverse engineering data\ivltests\fileline.v";
        let sys = ProceduralCompiler::compile_sources(&[(win_path, sv)], &[], None)
            .expect("compile __FILE__ with backslashes");
        let m = &sys.modules["m_file"];
        let ProcProcess::Initial { body, .. } = &m.processes[0] else {
            panic!("expected Initial");
        };
        let ProcStmt::Display { fmt, args, .. } = &body[0] else {
            panic!("expected Display");
        };
        assert_eq!(fmt, win_path);
        assert!(args.is_empty());
    }

    #[test]
    fn test_always_at_sig_with_delay_emits_wait_event() {
        let sv = r#"
module m_wait;
    reg [7:0] x = 1;
    always @(x) #5 x = 3;
endmodule
"#;
        let sys = ProceduralCompiler::compile_sources(&[("w.sv", sv)], &[], None)
            .expect("compile always @(x) #5");
        let m = &sys.modules["m_wait"];
        let wait_proc = m
            .processes
            .iter()
            .find_map(|p| match p {
                ProcProcess::Initial { body, .. } => Some(body),
                _ => None,
            })
            .expect("expected Initial WhileWait");
        let ProcStmt::WhileWait { body, .. } = &wait_proc[0] else {
            panic!("expected WhileWait");
        };
        assert!(matches!(body.first(), Some(ProcStmt::WaitEvent { sens, .. }) if sens == &[("x".to_string(), EdgeKind::Any)]));
    }

    #[test]
    fn test_cli_real_param_override_child_and_nested() {
        let sv = r#"
module leaf #(parameter int W = 4, parameter real R = 1.5)();
    initial $display("%m W=%0d R=%g", W, R);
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
        let sys1 = ProceduralCompiler::compile_sources_with_options(
            &[("t.sv", sv)],
            &[],
            &[],
            &["mid.l1.R=9.25"],
            None,
        )
        .expect("compile -Pmid.l1.R=9.25");
        let mid_mod = &sys1.modules["mid"];
        let l1_ty = &mid_mod.instances.iter().find(|i| i.instance_name == "l1").unwrap().module_type;
        let l2_ty = &mid_mod.instances.iter().find(|i| i.instance_name == "l2").unwrap().module_type;
        assert!((sys1.modules[l1_ty].real_parameters["R"] - 9.25).abs() < 1e-9);
        assert!((sys1.modules[l2_ty].real_parameters["R"] - 1.5).abs() < 1e-9);

        let sys2 = ProceduralCompiler::compile_sources_with_options(
            &[("t.sv", sv)],
            &[],
            &[],
            &["top.m1.l1.R=9.25"],
            None,
        )
        .expect("compile -Ptop.m1.l1.R=9.25");
        let top_mod = &sys2.modules["top"];
        let m1_ty = &top_mod.instances.iter().find(|i| i.instance_name == "m1").unwrap().module_type;
        let m2_ty = &top_mod.instances.iter().find(|i| i.instance_name == "m2").unwrap().module_type;
        let m1_l1_ty = &sys2.modules[m1_ty].instances.iter().find(|i| i.instance_name == "l1").unwrap().module_type;
        let m2_l1_ty = &sys2.modules[m2_ty].instances.iter().find(|i| i.instance_name == "l1").unwrap().module_type;
        assert!((sys2.modules[m1_l1_ty].real_parameters["R"] - 9.25).abs() < 1e-9);
        assert!((sys2.modules[m2_l1_ty].real_parameters["R"] - 1.5).abs() < 1e-9);
    }

    #[test]
    fn test_always_posedge_with_delay_emits_wait_event() {
        let sv = r#"
module m_pos;
    reg clk = 0;
    always #10 clk = ~clk;
    always @(posedge clk) #3 $display("t=%0t", $time);
endmodule
"#;
        let sys = ProceduralCompiler::compile_sources(&[("p.sv", sv)], &[], None)
            .expect("compile always @(posedge clk) #3");
        let m = &sys.modules["m_pos"];
        let wait_proc = m
            .processes
            .iter()
            .find_map(|p| match p {
                ProcProcess::Initial { body, .. } => Some(body),
                _ => None,
            })
            .expect("expected Initial WhileWait for always @(posedge clk) #3");
        let ProcStmt::WhileWait { body, .. } = &wait_proc[0] else {
            panic!("expected WhileWait");
        };
        assert!(matches!(
            body.first(),
            Some(ProcStmt::WaitEvent { sens, .. }) if sens == &[("clk".to_string(), EdgeKind::Posedge)]
        ));
        assert!(matches!(body.get(1), Some(ProcStmt::Delay { ticks: 3, .. })));
    }

    #[test]
    fn test_nonexistent_explicit_top_returns_error() {
        let sv = "module real_top; endmodule\n";
        let err = ProceduralCompiler::compile_sources(&[("t.sv", sv)], &[], Some("nope_mod"))
            .unwrap_err();
        assert!(err.contains("nope_mod"));
    }
}

/// Rename identifier `from` to `to` throughout an expression tree. Used to
/// give a for-loop's declared induction variable a private storage slot.
fn rename_expr(e: &mut ProcExpr, from: &str, to: &str) {
    match e {
        ProcExpr::Ident(n) => {
            if n == from {
                *n = to.to_string();
            }
        }
        ProcExpr::BitSelect { name, index } => {
            if name == from {
                *name = to.to_string();
            }
            rename_expr(index, from, to);
        }
        ProcExpr::PartSelect { name, .. } => {
            if name == from {
                *name = to.to_string();
            }
        }
        ProcExpr::IndexedPartSelect { name, base, width, .. } => {
            if name == from {
                *name = to.to_string();
            }
            rename_expr(base, from, to);
            rename_expr(width, from, to);
        }
        ProcExpr::ArrayIndex { name, index, index2 } => {
            if name == from {
                *name = to.to_string();
            }
            rename_expr(index, from, to);
            if let Some(i2) = index2 {
                rename_expr(i2, from, to);
            }
        }
        ProcExpr::Concat(parts) => {
            for p in parts {
                rename_expr(p, from, to);
            }
        }
        ProcExpr::RepeatConcat { count, parts } => {
            rename_expr(count, from, to);
            for p in parts {
                rename_expr(p, from, to);
            }
        }
        ProcExpr::Clog2(x) | ProcExpr::BitsFn(x) | ProcExpr::RealCast(x) => rename_expr(x, from, to),
        ProcExpr::CastSigned { expr, .. } | ProcExpr::WidthCast { expr, .. } => {
            rename_expr(expr, from, to)
        }
        ProcExpr::ExprBitSelect { base, index } => {
            rename_expr(base, from, to);
            rename_expr(index, from, to);
        }
        ProcExpr::ExprPartSelect { base, .. } => rename_expr(base, from, to),
        ProcExpr::IncDec { name, .. } => {
            if name == from {
                *name = to.to_string();
            }
        }
        ProcExpr::Call { args, .. } => {
            for a in args {
                rename_expr(a, from, to);
            }
        }
        ProcExpr::NewObj { args, copy_of, .. } => {
            for a in args {
                rename_expr(a, from, to);
            }
            if let Some(c) = copy_of {
                rename_expr(c, from, to);
            }
        }
        ProcExpr::EnumMethod { name, args, .. } => {
            if name == from {
                *name = to.to_string();
            }
            for a in args {
                rename_expr(a, from, to);
            }
        }
        ProcExpr::StrMethod { recv, args, .. } => {
            rename_expr(recv, from, to);
            for a in args {
                rename_expr(a, from, to);
            }
        }
        ProcExpr::Unary { expr, .. } => rename_expr(expr, from, to),
        ProcExpr::Binary { lhs, rhs, .. } => {
            rename_expr(lhs, from, to);
            rename_expr(rhs, from, to);
        }
        ProcExpr::Ternary { cond, then_expr, else_expr } => {
            rename_expr(cond, from, to);
            rename_expr(then_expr, from, to);
            rename_expr(else_expr, from, to);
        }
        ProcExpr::Literal { .. }
        | ProcExpr::WideLiteral { .. }
        | ProcExpr::StrLiteral(_)
        | ProcExpr::RealLiteral(_)
        | ProcExpr::TimeFn { .. }
        | ProcExpr::Random { .. } => {}
    }
}

fn rename_target(t: &mut AssignTarget, from: &str, to: &str) {
    match t {
        AssignTarget::Signal(n) => {
            if n == from {
                *n = to.to_string();
            }
        }
        AssignTarget::BitSelect { name, index } => {
            if name == from {
                *name = to.to_string();
            }
            rename_expr(index, from, to);
        }
        AssignTarget::PartSelect { name, .. } => {
            if name == from {
                *name = to.to_string();
            }
        }
        AssignTarget::IndexedPartSelect { name, base, width, .. } => {
            if name == from {
                *name = to.to_string();
            }
            rename_expr(base, from, to);
            rename_expr(width, from, to);
        }
        AssignTarget::ArrayIndex { name, index, index2 } => {
            if name == from {
                *name = to.to_string();
            }
            rename_expr(index, from, to);
            if let Some(i2) = index2 {
                rename_expr(i2, from, to);
            }
        }
        AssignTarget::Concat(parts) => {
            for p in parts {
                rename_target(p, from, to);
            }
        }
    }
}

fn rename_stmts(stmts: &mut [ProcStmt], from: &str, to: &str) {
    for st in stmts {
        match st {
            ProcStmt::BlockingAssign { target, expr, .. }
            | ProcStmt::NonBlockingAssign { target, expr, .. } => {
                rename_target(target, from, to);
                rename_expr(expr, from, to);
            }
            ProcStmt::IfElse { cond, then_body, else_body, .. } => {
                rename_expr(cond, from, to);
                rename_stmts(then_body, from, to);
                rename_stmts(else_body, from, to);
            }
            ProcStmt::Case { expr, arms, .. } => {
                rename_expr(expr, from, to);
                for (pat, body) in arms {
                    if let Some(p) = pat {
                        rename_expr(p, from, to);
                    }
                    rename_stmts(body, from, to);
                }
            }
            ProcStmt::ForLoop { init_var, start_expr, cond_expr, step_expr, body, .. } => {
                if init_var == from {
                    *init_var = to.to_string();
                }
                rename_expr(start_expr, from, to);
                rename_expr(cond_expr, from, to);
                if let Some(e) = step_expr {
                    rename_expr(e, from, to);
                }
                rename_stmts(body, from, to);
            }
            ProcStmt::Repeat { count_expr, body, .. } => {
                rename_expr(count_expr, from, to);
                rename_stmts(body, from, to);
            }
            ProcStmt::WhileWait { cond, body, .. } => {
                rename_expr(cond, from, to);
                rename_stmts(body, from, to);
            }
            ProcStmt::Display { args, .. } | ProcStmt::Fatal { args, .. } => {
                for a in args {
                    rename_expr(a, from, to);
                }
            }
            ProcStmt::Return(Some(e)) => rename_expr(e, from, to),
            ProcStmt::CallTask { args, .. } => {
                for a in args {
                    rename_expr(a, from, to);
                }
            }
            ProcStmt::ForceAssign { target, expr, .. } => {
                rename_target(target, from, to);
                rename_expr(expr, from, to);
            }
            ProcStmt::Fork { branches, .. } => {
                for b in branches {
                    rename_stmts(b, from, to);
                }
            }
            _ => {}
        }
    }
}

fn inline_consts_in_expr(expr: &mut ProcExpr, consts: &BTreeMap<String, i64>) {
    match expr {
        ProcExpr::Ident(n) => {
            if let Some(&v) = consts.get(n) {
                *expr = ProcExpr::Literal {
                    aval: v as u64,
                    bval: 0,
                    width: 32,
                    is_unsized_fill: false,
                    is_signed: true,
                };
            }
        }
        ProcExpr::Binary { lhs, rhs, .. } => {
            inline_consts_in_expr(lhs, consts);
            inline_consts_in_expr(rhs, consts);
        }
        ProcExpr::Unary { expr: inner, .. }
        | ProcExpr::Clog2(inner)
        | ProcExpr::BitsFn(inner)
        | ProcExpr::RealCast(inner)
        | ProcExpr::CastSigned { expr: inner, .. }
        | ProcExpr::WidthCast { expr: inner, .. } => inline_consts_in_expr(inner, consts),
        ProcExpr::Ternary {
            cond,
            then_expr,
            else_expr,
        } => {
            inline_consts_in_expr(cond, consts);
            inline_consts_in_expr(then_expr, consts);
            inline_consts_in_expr(else_expr, consts);
        }
        ProcExpr::Call { args, .. } => {
            for a in args {
                inline_consts_in_expr(a, consts);
            }
        }
        ProcExpr::Concat(parts) => {
            for p in parts {
                inline_consts_in_expr(p, consts);
            }
        }
        ProcExpr::RepeatConcat { count, parts } => {
            inline_consts_in_expr(count, consts);
            for p in parts {
                inline_consts_in_expr(p, consts);
            }
        }
        ProcExpr::BitSelect { index, .. } => inline_consts_in_expr(index, consts),
        ProcExpr::ArrayIndex { index, index2, .. } => {
            inline_consts_in_expr(index, consts);
            if let Some(i2) = index2 {
                inline_consts_in_expr(i2, consts);
            }
        }
        _ => {}
    }
}

fn inline_consts_in_stmts(stmts: &mut [ProcStmt], consts: &BTreeMap<String, i64>) {
    for st in stmts {
        match st {
            ProcStmt::BlockingAssign { expr, .. } | ProcStmt::NonBlockingAssign { expr, .. } => {
                inline_consts_in_expr(expr, consts);
            }
            ProcStmt::IfElse {
                cond,
                then_body,
                else_body,
                ..
            } => {
                inline_consts_in_expr(cond, consts);
                inline_consts_in_stmts(then_body, consts);
                inline_consts_in_stmts(else_body, consts);
            }
            ProcStmt::Case { expr, arms, .. } => {
                inline_consts_in_expr(expr, consts);
                for (pat, body) in arms {
                    if let Some(p) = pat {
                        inline_consts_in_expr(p, consts);
                    }
                    inline_consts_in_stmts(body, consts);
                }
            }
            ProcStmt::ForLoop {
                start_expr,
                cond_expr,
                step_expr,
                body,
                ..
            } => {
                inline_consts_in_expr(start_expr, consts);
                inline_consts_in_expr(cond_expr, consts);
                if let Some(e) = step_expr {
                    inline_consts_in_expr(e, consts);
                }
                inline_consts_in_stmts(body, consts);
            }
            ProcStmt::Repeat {
                count_expr, body, ..
            } => {
                inline_consts_in_expr(count_expr, consts);
                inline_consts_in_stmts(body, consts);
            }
            ProcStmt::WhileWait { cond, body, .. } => {
                inline_consts_in_expr(cond, consts);
                inline_consts_in_stmts(body, consts);
            }
            ProcStmt::Display { args, .. }
            | ProcStmt::Fatal { args, .. }
            | ProcStmt::CallTask { args, .. } => {
                for a in args {
                    inline_consts_in_expr(a, consts);
                }
            }
            ProcStmt::Return(Some(e)) => inline_consts_in_expr(e, consts),
            ProcStmt::Fork { branches, .. } => {
                for b in branches {
                    inline_consts_in_stmts(b, consts);
                }
            }
            _ => {}
        }
    }
}

fn eval_const_with_env(
    parser: &ModuleParser<'_>,
    expr: &ProcExpr,
    env: &HashMap<String, i64>,
) -> Option<i64> {
    match expr {
        ProcExpr::Ident(n) => env.get(n).copied().or_else(|| parser.eval_const_expr(expr)),
        ProcExpr::Binary { op, lhs, rhs } => {
            let l = eval_const_with_env(parser, lhs, env)?;
            let r = eval_const_with_env(parser, rhs, env)?;
            match op {
                BinaryOp::Add => Some(l.wrapping_add(r)),
                BinaryOp::Sub => Some(l.wrapping_sub(r)),
                BinaryOp::Mul => Some(l.wrapping_mul(r)),
                BinaryOp::Div if r != 0 => Some(l.wrapping_div(r)),
                BinaryOp::Mod if r != 0 => Some(l.wrapping_rem(r)),
                BinaryOp::BitAnd => Some(l & r),
                BinaryOp::BitOr => Some(l | r),
                BinaryOp::BitXor => Some(l ^ r),
                BinaryOp::Shl => Some((l as u64).checked_shl(r as u32).unwrap_or(0) as i64),
                BinaryOp::Shr => Some((l as u64).checked_shr(r as u32).unwrap_or(0) as i64),
                BinaryOp::Eq => Some(if l == r { 1 } else { 0 }),
                BinaryOp::Neq => Some(if l != r { 1 } else { 0 }),
                BinaryOp::Lt => Some(if l < r { 1 } else { 0 }),
                BinaryOp::Le => Some(if l <= r { 1 } else { 0 }),
                BinaryOp::Gt => Some(if l > r { 1 } else { 0 }),
                BinaryOp::Ge => Some(if l >= r { 1 } else { 0 }),
                _ => None,
            }
        }
        ProcExpr::Unary { op, expr: inner } => {
            let v = eval_const_with_env(parser, inner, env)?;
            match op {
                UnaryOp::Plus => Some(v),
                UnaryOp::Neg => Some(v.wrapping_neg()),
                UnaryOp::BitNot => Some(!v),
                UnaryOp::Not => Some(if v == 0 { 1 } else { 0 }),
                _ => None,
            }
        }
        _ => parser.eval_const_expr(expr),
    }
}
