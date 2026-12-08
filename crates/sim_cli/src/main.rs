//! # sim_cli: Native Rust IEEE 1800-2023 Discrete-Event HDL Simulator Driver
//!
//! Top-level CLI driver application (QuestaSim `vsim` / `qrun` functional equivalent).
//! Parses CLI options, compiles SystemVerilog procedural AST + hierarchy via `ultra_sim`,
//! executes the 17-region DES kernel with O(1) slotted timing wheel & Rayon PDES,
//! emits live VCD/SAIF/UCDB & SHA-256 cryptographic evidence ledgers, and enforces exit codes:
//! - 0: Simulation completed successfully
//! - 1: Testbench verification or SVA fatal failure
//! - 2: Two-tier oscillation guard limit reached (combinational loop)
//! - 3: FFI panic boundary exception (session poisoned)

use clap::Parser;
use frontend::{CompilationOptions, SlangLoweringWorker, SourceFile};
use scheduler::SimulatorFatalError;
use std::fs;
use std::path::PathBuf;
use ultra_sim::{UltraEvidenceSuite, UltraSimEngine};

#[derive(Parser, Debug)]
#[command(
    name = "sim_cli",
    author = "EDA Systems Engineering Team",
    version = "0.2.0-ultra",
    about = "Native Rust IEEE 1800-2023 Compiled Procedural & PDES Discrete-Event HDL Simulator"
)]
pub struct CliOptions {
    /// Top-level module name (auto-detected from uninstantiated root if omitted)
    #[arg(short, long)]
    pub top: Option<String>,

    /// Maximum active continuous evaluations before halting oscillation (Tier 1)
    #[arg(long, default_value_t = 100_000)]
    pub maxactive: u64,

    /// Maximum delta iterations per time step before halting oscillation (Tier 2)
    #[arg(long, default_value_t = 10_000)]
    pub maxdelta: u64,

    /// Maximum simulation duration in picoseconds when $finish is not reached
    #[arg(long, default_value_t = 5_000_000)]
    pub max_time_ps: u64,

    /// Optional VCD waveform dump output path
    #[arg(long)]
    pub dump_vcd: Option<PathBuf>,

    /// Optional IEEE 1801 SAIF switching activity output path
    #[arg(long)]
    pub dump_saif: Option<PathBuf>,

    /// Optional Accellera UCIS `.ucdb` output path
    #[arg(long)]
    pub dump_ucdb: Option<PathBuf>,

    /// Run full Ultra Simulator Evidence & Benchmark Suite into directory
    #[arg(long)]
    pub ultra: Option<PathBuf>,

    /// Preprocessor macro defines (`+define+NAME` or `--define NAME`)
    #[arg(short = 'D', long)]
    pub define: Vec<String>,

    /// Include directories (`-I dir`, `--incdir dir`, or `+incdir+dir1+dir2`)
    #[arg(short = 'I', long = "incdir")]
    pub incdirs: Vec<String>,

    /// Hierarchical parameter overrides (`-P<hier.param>=<val>` or `--param <hier.param>=<val>`)
    #[arg(short = 'P', long = "param", allow_hyphen_values = true)]
    pub param_overrides: Vec<String>,

    /// Input SystemVerilog source files
    #[arg(required = false)]
    pub sources: Vec<PathBuf>,
}

fn normalized_cli_args() -> Vec<String> {
    let mut out = Vec::new();
    for arg in std::env::args() {
        if let Some(rest) = arg.strip_prefix("+incdir+") {
            for dir in rest.split('+').filter(|d| !d.is_empty()) {
                out.push(format!("--incdir={dir}"));
            }
        } else if let Some(rest) = arg.strip_prefix("+define+") {
            for def in rest.split('+').filter(|d| !d.is_empty()) {
                out.push(format!("--define={def}"));
            }
        } else if let Some(rest) = arg.strip_prefix("-P") {
            if !rest.is_empty() {
                out.push(format!("--param={rest}"));
            } else {
                out.push(arg);
            }
        } else {
            out.push(arg);
        }
    }
    out
}

fn main() {
    let opts = CliOptions::parse_from(normalized_cli_args());

    println!("====================================================================");
    println!("  IEEE 1800-2023 Ultra Rust Compiled Procedural HDL Simulator       ");
    println!("====================================================================");
    if let Some(ref top) = opts.top {
        println!("  Top Module   : {}", top);
    }
    println!("  Max Active   : {}", opts.maxactive);
    println!("  Max Delta    : {}", opts.maxdelta);
    println!("  Max Time (ps): {}", opts.max_time_ps);

    if let Some(ref ultra_dir) = opts.ultra {
        let dir_str = ultra_dir.to_string_lossy();
        match UltraEvidenceSuite::run_and_emit(&dir_str, false) {
            Ok(rep) => {
                println!(
                    "[ULTRA] Passed={} | FIFO rdata={} | DAC init={}->{} | SoA={:.1} Mops/s ({:.2}x) | PDES={:.2}x | Wheel={:.2} Mevents/s | Procedural={:.0} ev/s",
                    rep.all_evidence_passed,
                    rep.proofs.fifo_rdata_hex,
                    rep.proofs.dac_driver_initial_hex,
                    rep.proofs.dac_driver_feedback_hex,
                    rep.benchmark.soa_parallel_and_mops,
                    rep.benchmark.soa_speedup_x,
                    rep.benchmark.pdes_speedup_x,
                    rep.benchmark.slotted_wheel_mevents_per_sec,
                    rep.benchmark.procedural_events_per_sec,
                );
                if !rep.all_evidence_passed {
                    std::process::exit(1);
                }
                std::process::exit(0);
            }
            Err(e) => {
                eprintln!("[-] Ultra evidence run failed: {e}");
                std::process::exit(1);
            }
        }
    }

    if opts.sources.is_empty() {
        eprintln!("[-] No input .sv source files provided (pass `<file.sv...>` or `--ultra <out_dir>`).");
        std::process::exit(1);
    }

    let mut worker = SlangLoweringWorker::new();
    let src_files: Vec<SourceFile> = opts
        .sources
        .iter()
        .map(|p| SourceFile {
            path: p.clone(),
            is_include: false,
        })
        .collect();
    let comp_opts = CompilationOptions {
        top_module: opts.top.clone().unwrap_or_else(|| "top".into()),
        timescale: "1ns/1ps".into(),
        defines: opts.define.clone(),
    };
    if let Ok(ir) = worker.compile_and_reclaim(&src_files, &comp_opts) {
        println!("[+] Front-end lowered {} nets across root '{}'.", ir.nets.len(), ir.top_name);
    }

    let mut owned_sources = Vec::new();
    for p in &opts.sources {
        match fs::read_to_string(p) {
            Ok(content) => owned_sources.push((p.to_string_lossy().into_owned(), content)),
            Err(e) => {
                eprintln!("[-] Failed to read '{}': {e}", p.display());
                std::process::exit(1);
            }
        }
    }
    let borrowed: Vec<(&str, &str)> = owned_sources
        .iter()
        .map(|(n, c)| (n.as_str(), c.as_str()))
        .collect();
    let def_refs: Vec<&str> = opts.define.iter().map(|s| s.as_str()).collect();

    let inc_refs: Vec<&str> = opts.incdirs.iter().map(|s| s.as_str()).collect();
    let param_refs: Vec<&str> = opts.param_overrides.iter().map(|s| s.as_str()).collect();
    let mut engine = match UltraSimEngine::from_sources_with_options(
        &borrowed,
        &def_refs,
        &inc_refs,
        &param_refs,
        opts.top.as_deref(),
    ) {
        Ok(e) => e,
        Err(e) => {
            eprintln!("[-] Procedural compilation failed: {e}");
            std::process::exit(1);
        }
    };
    engine.scheduler.delta_manager =
        scheduler::DeltaManager::new(opts.maxactive, opts.maxdelta);

    if let Some(ref vcd) = opts.dump_vcd {
        engine.enable_vcd_capture(&vcd.to_string_lossy());
    }

    println!("[*] Running compiled procedural DES kernel (top = '{}')...", engine.system.top_module);
    let summary = match engine.run_until(opts.max_time_ps) {
        Ok(s) => s,
        Err(SimulatorFatalError::OscillationLimitReached { exit_code, .. }) => {
            eprintln!("[-] Oscillation guard triggered (exit {exit_code}).");
            std::process::exit(exit_code);
        }
    };

    for msg in &engine.display_logs {
        println!("  [DUT/TB] {msg}");
    }

    if let Some(ref vcd) = opts.dump_vcd {
        let vcd_txt = engine.export_vcd_string();
        if let Some(parent) = vcd.parent() {
            if !parent.as_os_str().is_empty() {
                let _ = fs::create_dir_all(parent);
            }
        }
        if let Err(e) = fs::write(vcd, vcd_txt) {
            eprintln!("[-] Failed writing VCD '{}': {e}", vcd.display());
        } else {
            println!("[+] Wrote live VCD trace ({} changes) to {}", summary.vcd_changes_recorded, vcd.display());
        }
    }
    if let Some(ref saif) = opts.dump_saif {
        let (_, saif_txt) = engine.export_saif_string();
        if let Err(e) = fs::write(saif, saif_txt) {
            eprintln!("[-] Failed writing SAIF '{}': {e}", saif.display());
        } else {
            println!("[+] Wrote live IEEE 1801 SAIF switching activity to {}", saif.display());
        }
    }
    if let Some(ref ucdb) = opts.dump_ucdb {
        if let Err(e) = engine.ucdb.save_to_file(&ucdb.to_string_lossy()) {
            eprintln!("[-] Failed writing UCDB '{}': {e}", ucdb.display());
        } else {
            println!("[+] Wrote live Accellera UCIS database to {}", ucdb.display());
        }
    }

    if ffi::is_session_poisoned() {
        eprintln!("FATAL: Simulation session was poisoned by an FFI panic!");
        std::process::exit(3);
    }

    println!(
        "[+] Finished @ {} ps | deltas={} events={} nba={} | Line={:.1}% Branch={:.1}% FSM={:.1}% Toggle={:.1}%",
        summary.sim_time_ps,
        summary.delta_cycles,
        summary.events_executed,
        summary.nba_commits,
        summary.ucis_line_pct,
        summary.ucis_branch_pct,
        summary.ucis_fsm_state_pct,
        summary.ucis_toggle_pct,
    );
    if summary.tb_failed || summary.sva_assertions_failed > 0 {
        if summary.tb_failed {
            eprintln!("[-] Simulation testbench failed ($error / $fatal).");
        }
        std::process::exit(1);
    }
}
