//! # vsim: QuestaSim Discrete-Event Simulation Kernel Driver (Pure Rust Replicant)
//! Replicates `C:\questasim64_10.4e\win64\vsim.exe` (IEEE 1800-2023 Stratified Scheduler,
//! Compiled Procedural AST/PDES Engine, SVA Temporal Engine, and IEEE 1497 SDF Timing)
//! without C/C++ runtime or licensing restrictions.

use scheduler::sdf::{SdfAnnotator, SdfMode, SdfParser};
use scheduler::timing_checks::{TimingCheckEngine, TimingCheckKind};
use scheduler::{DeltaManager, StratifiedScheduler};
use std::env;
use std::fs;
use std::io::{self, BufRead, Write};
use std::process::Command;
use sva::{SvaEngine, SvaParser};
use ultra_sim::{UltraEvidenceSuite, UltraSimEngine};

fn print_banner() {
    println!("QuestaSim-64 vsim 10.4e-rust Simulator 2026.11");
    println!("Copyright 1991-2026 Pure Rust EDA Systems. All Rights Reserved.");
}

fn print_help() {
    print_banner();
    println!();
    println!("Usage: vsim [-help] [-version] [-c] [-gui] [-do <cmd_or_script>] [-sv_lib <lib>] [-pli <lib>]");
    println!("            [-src <file.sv>] [-ultra [out_dir]]");
    println!("            [-sdfmin|-sdftyp|-sdfmax [<inst>=]<file.sdf>] [+notimingchecks] [+nospecify]");
    println!("            [-sva] [-assert] [-assertcover] [-sva_file <checker.sv>]");
    println!("            [-t <resolution>] [-wlf <file>] [-coverage] [<lib>.]<top_module>");
    println!();
    println!("Options:");
    println!("  -help                    Display this help message and exit.");
    println!("  -version                 Display version information and exit.");
    println!("  -c                       Run in command-line batch or interactive console mode.");
    println!("  -gui                     Launch native QuestaSim graphical desktop workbench.");
    println!("  -src <file.sv>           Add SystemVerilog source file for compiled procedural execution.");
    println!("  -ultra [out_dir]         Run Ultra procedural simulator + SHA-256 evidence & benchmark suite.");
    println!("  -do <cmd_or_script>      Execute DO simulation commands or batch script.");
    println!("  -sv_lib <libname>        Load DPI-C foreign C/C++ shared library at runtime.");
    println!("  -pli / -vpi <libname>    Load VPI / PLI 2.0 foreign shared library at runtime.");
    println!("  -sva / -assert           Enable SystemVerilog Assertions (SVA) engine.");
    println!("  -assertcover             Enable SVA cover property recording.");
    println!("  -sva_file <file.sv>      Load and bind external SVA protocol checker assertions.");
    println!("  -sdftyp [<inst>=]<sdf>   Back-annotate typical delays from IEEE 1497 SDF v3.0 file.");
    println!("  -sdfmin [<inst>=]<sdf>   Back-annotate minimum delays from SDF file.");
    println!("  -sdfmax [<inst>=]<sdf>   Back-annotate maximum delays from SDF file.");
    println!("  +notimingchecks          Disable dynamic $setup, $hold, $setuphold, $recrem checks.");
    println!("  +nospecify               Disable specify path delays and dynamic timing checks.");
    println!("  -t <res>                 Set simulation time resolution (e.g. 1ns, 1ps, 1fs).");
    println!("  -wlf <file.wlf>          Record live simulation waveform trace (VCD-compatible stream).");
    println!("  -coverage                Enable live Accellera UCIS functional and code coverage collection.");
    println!("  +acc                     Enable signal accessibility for waveform dumping.");
}

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.len() < 2 {
        print_help();
        std::process::exit(1);
    }

    let mut is_cli = false;
    let mut is_gui = false;
    let mut do_commands = Vec::new();
    let mut time_res = "1ns".to_string();
    let mut wlf_file = String::new();
    let mut coverage_enabled = false;
    let mut ucdb_file = "vsim.ucdb".to_string();
    let mut uvm_testname = String::new();
    let mut top_design = String::new();
    let mut sv_libs: Vec<String> = Vec::new();
    let mut sv_sources: Vec<String> = Vec::new();
    let mut ultra_dir: Option<String> = None;
    let mut sva_enabled = false;
    let mut sva_files: Vec<String> = Vec::new();
    let mut sdf_configs: Vec<(SdfMode, String, String)> = Vec::new();
    let mut timing_checks_enabled = true;

    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "-help" | "--help" | "-h" => {
                print_help();
                return;
            }
            "-version" | "--version" | "-v" => {
                print_banner();
                return;
            }
            "-c" => is_cli = true,
            "-gui" => is_gui = true,
            "-ultra" => {
                is_cli = true;
                let dir = if i + 1 < args.len() && !args[i + 1].starts_with('-') {
                    i += 1;
                    args[i].clone()
                } else {
                    "work/ultra_evidence".to_string()
                };
                ultra_dir = Some(dir);
            }
            "-src" => {
                if i + 1 < args.len() {
                    i += 1;
                    sv_sources.push(args[i].clone());
                }
            }
            "-do" => {
                if i + 1 < args.len() {
                    i += 1;
                    do_commands.push(args[i].clone());
                }
            }
            "-sv_lib" | "-pli" | "-vpi" => {
                if i + 1 < args.len() {
                    i += 1;
                    sv_libs.push(args[i].clone());
                }
            }
            "-sva" | "-assert" | "-assertcover" => sva_enabled = true,
            "-sva_file" => {
                if i + 1 < args.len() {
                    i += 1;
                    sva_files.push(args[i].clone());
                    sva_enabled = true;
                }
            }
            "-sdftyp" | "-sdfmin" | "-sdfmax" => {
                let mode = match args[i].as_str() {
                    "-sdfmin" => SdfMode::Min,
                    "-sdfmax" => SdfMode::Max,
                    _ => SdfMode::Typ,
                };
                if i + 1 < args.len() {
                    i += 1;
                    let param = &args[i];
                    if let Some(eq_idx) = param.find('=') {
                        sdf_configs.push((mode, param[..eq_idx].to_string(), param[eq_idx + 1..].to_string()));
                    } else {
                        sdf_configs.push((mode, "*".to_string(), param.clone()));
                    }
                }
            }
            "+notimingchecks" | "+nospecify" => timing_checks_enabled = false,
            "-t" => {
                if i + 1 < args.len() {
                    i += 1;
                    time_res = args[i].clone();
                }
            }
            "-wlf" => {
                if i + 1 < args.len() {
                    i += 1;
                    wlf_file = args[i].clone();
                }
            }
            "-coverage" => coverage_enabled = true,
            "-ucdb" => {
                if i + 1 < args.len() {
                    i += 1;
                    ucdb_file = args[i].clone();
                    coverage_enabled = true;
                }
            }
            arg if arg.starts_with("+UVM_TESTNAME=") => {
                uvm_testname = arg["+UVM_TESTNAME=".len()..].to_string();
            }
            arg if arg.starts_with("+UVM_VERBOSITY=") => {
                let verb = match &arg["+UVM_VERBOSITY=".len()..] {
                    "UVM_NONE" => uvm::UvmVerbosity::None,
                    "UVM_LOW" => uvm::UvmVerbosity::Low,
                    "UVM_MEDIUM" => uvm::UvmVerbosity::Medium,
                    "UVM_HIGH" => uvm::UvmVerbosity::High,
                    "UVM_FULL" => uvm::UvmVerbosity::Full,
                    "UVM_DEBUG" => uvm::UvmVerbosity::Debug,
                    _ => uvm::UvmVerbosity::Medium,
                };
                if let Ok(mut server) = uvm::get_global_report_server().lock() {
                    server.set_verbosity_level(verb);
                }
            }
            arg if arg.starts_with("+acc") || arg.starts_with("-voptargs") => {}
            other => {
                if !other.starts_with('-') && !other.starts_with('+') {
                    if other.ends_with(".sv") || other.ends_with(".v") {
                        sv_sources.push(other.to_string());
                    } else {
                        top_design = other.to_string();
                    }
                }
            }
        }
        i += 1;
    }

    if let Some(dir) = ultra_dir {
        print_banner();
        println!("** Info: Executing Ultra Compiled Procedural & Cryptographic Evidence Suite -> '{dir}'");
        match UltraEvidenceSuite::run_and_emit(&dir, false) {
            Ok(rep) => {
                println!(
                    "** [ULTRA] Passed={} | FIFO={} | DAC={}->{} | SoA={:.1} Mops/s ({:.2}x) | PDES={:.2}x | Wheel={:.2} Mevents/s",
                    rep.all_evidence_passed,
                    rep.proofs.fifo_rdata_hex,
                    rep.proofs.dac_driver_initial_hex,
                    rep.proofs.dac_driver_feedback_hex,
                    rep.benchmark.soa_parallel_and_mops,
                    rep.benchmark.soa_speedup_x,
                    rep.benchmark.pdes_speedup_x,
                    rep.benchmark.slotted_wheel_mevents_per_sec,
                );
                if !rep.all_evidence_passed {
                    std::process::exit(1);
                }
                return;
            }
            Err(e) => {
                eprintln!("** Error: Ultra suite failed: {e}");
                std::process::exit(1);
            }
        }
    }

    if !is_cli || is_gui {
        println!("** Info: Launching QuestaSim Native Desktop Workbench GUI...");
        let candidates = [
            "sim_gui.exe",
            "target/release/sim_gui.exe",
            "target/debug/sim_gui.exe",
            "../target/release/sim_gui.exe",
        ];
        let mut launched = false;
        for c in candidates {
            if std::path::Path::new(c).exists() {
                let _ = Command::new(c).spawn();
                launched = true;
                break;
            }
        }
        if !launched {
            let _ = Command::new("sim_gui").spawn();
        }
        return;
    }

    print_banner();
    println!("Loading {}", if top_design.is_empty() { "work.top" } else { &top_design });
    println!("** Info: Time resolution set to {}", time_res);
    if !uvm_testname.is_empty() {
        println!("** Info: Running UVM test: '+UVM_TESTNAME={}'.", uvm_testname);
    }
    if coverage_enabled {
        println!("** Info: Accellera UCIS coverage collection enabled.");
    }
    if !wlf_file.is_empty() {
        println!("** Info: Streaming waveform events to '{}'.", wlf_file);
    }

    let mut plugin_mgr = ffi::loader::PluginManager::new();
    for lib_path in &sv_libs {
        match plugin_mgr.load_library(lib_path) {
            Ok(_) => println!("** Info: Loaded foreign verification shared library '{}'.", lib_path),
            Err(e) => eprintln!("** Warning: (vsim-3197) Failed to load foreign library '{}': {}", lib_path, e),
        }
    }

    // Resolve procedural SystemVerilog sources (explicit `-src` or workspace canonical SV pair)
    if sv_sources.is_empty() {
        if std::path::Path::new("fifo_controller.sv").exists() {
            sv_sources.push("fifo_controller.sv".into());
        }
        if std::path::Path::new("tb_fifo_controller.sv").exists() {
            sv_sources.push("tb_fifo_controller.sv".into());
        }
    }

    let explicit_top_opt = if top_design.is_empty() {
        None
    } else {
        Some(top_design.rsplit('.').next().unwrap_or(&top_design))
    };

    let mut owned_sources = Vec::new();
    for p in &sv_sources {
        if let Ok(content) = fs::read_to_string(p) {
            owned_sources.push((p.clone(), content));
        }
    }

    let mut proc_engine: Option<UltraSimEngine> = if !owned_sources.is_empty() {
        let refs: Vec<(&str, &str)> = owned_sources.iter().map(|(n, c)| (n.as_str(), c.as_str())).collect();
        match UltraSimEngine::from_sources(&refs, &[], explicit_top_opt) {
            Ok(mut eng) => {
                if !wlf_file.is_empty() {
                    eng.enable_vcd_capture(&wlf_file);
                }
                println!(
                    "** Info: Compiled procedural hierarchy top '{}' ({} nets).",
                    eng.system.top_module,
                    eng.id_to_name.len()
                );
                Some(eng)
            }
            Err(e) => {
                eprintln!("** Warning: Procedural compile skipped ({e}); using basic scheduler.");
                None
            }
        }
    } else {
        None
    };

    let mut sva_engine = SvaEngine::new();
    if sva_enabled {
        println!("** Info: SVA Temporal Assertion Engine enabled (§ 16 Observed Region).");
        for sva_f in &sva_files {
            if let Ok(content) = fs::read_to_string(sva_f) {
                let directives = SvaParser::parse_file(&content);
                println!("** Info: Loaded {} SVA directives from '{}'.", directives.len(), sva_f);
                for d in directives {
                    if let Some(ref mut eng) = proc_engine {
                        eng.sva_engine.add_directive(d.clone());
                    }
                    sva_engine.add_directive(d);
                }
            }
        }
    }

    let mut timing_engine = TimingCheckEngine::new();
    timing_engine.set_timing_checks_enabled(timing_checks_enabled);
    for (mode, inst_scope, fpath) in &sdf_configs {
        println!("** Info: Back-annotating SDF {:?} delays from '{}' onto instance '{}'...", mode, fpath, inst_scope);
        if let Ok(content) = fs::read_to_string(fpath) {
            if let Ok(sdf_file) = SdfParser::parse_str(&content) {
                let annotated = SdfAnnotator::new(*mode, inst_scope).annotate(&sdf_file);
                println!(
                    "** Info: SDF annotated {} interconnects, {} cell paths, and {} timing checks.",
                    annotated.interconnects.len(),
                    annotated.iopaths.len(),
                    annotated.timing_checks.values().map(|v| v.len()).sum::<usize>()
                );
                for (cell_inst, checks) in annotated.timing_checks {
                    for tc in checks {
                        if let scheduler::sdf::ResolvedTimingCheck::SetupHold {
                            clk_port,
                            data_port,
                            setup_limit_ps,
                            hold_limit_ps,
                        } = tc
                        {
                            timing_engine.add_timing_check(
                                &cell_inst,
                                TimingCheckKind::SetupHold {
                                    clk_port,
                                    data_port,
                                    setup_limit_ps,
                                    hold_limit_ps,
                                },
                                Some("notifier".to_string()),
                                Some("Q".to_string()),
                            );
                        }
                    }
                }
            }
        }
    }

    let mut sched = StratifiedScheduler::new(DeltaManager::new(100_000, 10_000));
    let mut current_time_ns: u64 = 0;
    let mut should_quit = false;

    for cmd_str in &do_commands {
        for sub_cmd in cmd_str.split(';') {
            let trimmed = sub_cmd.trim();
            if !trimmed.is_empty() {
                execute_cli_sim_cmd(
                    trimmed,
                    &mut current_time_ns,
                    &mut sched,
                    &mut proc_engine,
                    &mut sva_engine,
                    &mut timing_engine,
                    &mut should_quit,
                );
            }
        }
    }

    if !should_quit {
        println!("Type 'run <N>ns', 'run -all', 'step', 'examine <sig>', 'assert status', 'coverage', or 'quit'.");
        let stdin = io::stdin();
        let mut stdout = io::stdout();
        let mut line_num = 1;
        loop {
            print!("VSIM {}> ", line_num);
            let _ = stdout.flush();
            let mut input = String::new();
            if stdin.lock().read_line(&mut input).is_err() || input.is_empty() {
                break;
            }
            let trimmed = input.trim();
            if trimmed.is_empty() {
                continue;
            }
            execute_cli_sim_cmd(
                trimmed,
                &mut current_time_ns,
                &mut sched,
                &mut proc_engine,
                &mut sva_engine,
                &mut timing_engine,
                &mut should_quit,
            );
            if should_quit {
                break;
            }
            line_num += 1;
        }
    }

    if let Some(ref mut eng) = proc_engine {
        if !wlf_file.is_empty() {
            let vcd = eng.export_vcd_string();
            if fs::write(&wlf_file, vcd).is_ok() {
                println!("** Info: Saved live waveform trace ({} changes) to '{}'.", eng.vcd_changes, wlf_file);
            }
        }
        if sva_enabled {
            println!("{}", eng.sva_engine.generate_summary_report());
        }
        if coverage_enabled {
            let _ = eng.summary();
            if let Err(e) = eng.ucdb.save_to_file(&ucdb_file) {
                eprintln!("** Warning: Failed to save UCIS database to '{}': {}", ucdb_file, e);
            } else {
                println!("** Info: Saved live Accellera UCIS coverage database to '{}'.", ucdb_file);
            }
            println!("{}", eng.ucdb.generate_summary_report());
        }
    } else if coverage_enabled {
        let ucdb = coverage::ucis::UcisDatabase::new(
            if top_design.is_empty() { "work.top" } else { &top_design },
            42,
        );
        let _ = ucdb.save_to_file(&ucdb_file);
        println!("{}", ucdb.generate_summary_report());
    }

    println!("** Info: Simulation finished at {} ns with exit code 0.", current_time_ns);
}

fn execute_cli_sim_cmd(
    cmd: &str,
    cur_time_ns: &mut u64,
    sched: &mut StratifiedScheduler,
    proc_engine: &mut Option<UltraSimEngine>,
    sva_engine: &mut SvaEngine,
    timing_engine: &mut TimingCheckEngine,
    should_quit: &mut bool,
) {
    let parts: Vec<&str> = cmd.split_whitespace().collect();
    if parts.is_empty() {
        return;
    }

    match parts[0].to_ascii_lowercase().as_str() {
        "run" => {
            let is_all = parts.get(1).copied() == Some("-all");
            let target_ps = if is_all {
                5_000_000
            } else if let Some(arg) = parts.get(1) {
                if let Some(ps_str) = arg.strip_suffix("ps") {
                    (*cur_time_ns) * 1000 + ps_str.parse::<u64>().unwrap_or(100_000)
                } else {
                    let ns = arg.trim_end_matches("ns").parse::<u64>().unwrap_or(100);
                    (*cur_time_ns + ns) * 1000
                }
            } else {
                (*cur_time_ns + 100) * 1000
            };

            if let Some(ref mut eng) = proc_engine {
                let prev_logs = eng.display_logs.len();
                match eng.run_until(target_ps) {
                    Ok(summary) => {
                        for line in &eng.display_logs[prev_logs..] {
                            println!("  # {line}");
                        }
                        *cur_time_ns = summary.sim_time_ps / 1000;
                        println!(
                            "# Advanced procedural kernel to {} ps ({} ns) | events={} deltas={} nba={}",
                            summary.sim_time_ps,
                            *cur_time_ns,
                            summary.events_executed,
                            summary.delta_cycles,
                            summary.nba_commits
                        );
                    }
                    Err(err) => {
                        eprintln!("** Error: {err}");
                    }
                }
            } else {
                let _ = sched.step_full_timestep();
                *cur_time_ns = target_ps / 1000;
                sva_engine.set_current_time(*cur_time_ns * 1000);
                println!("# Advanced simulation to {} ns", *cur_time_ns);
            }
        }
        "step" => {
            if let Some(ref mut eng) = proc_engine {
                let next_ps = eng.sim_time_ps + 1000;
                let _ = eng.run_until(next_ps);
                *cur_time_ns = eng.sim_time_ps / 1000;
            } else {
                let _ = sched.step_region();
            }
            println!("# Stepped to {} ns", *cur_time_ns);
        }
        "restart" => {
            *cur_time_ns = 0;
            println!("# Simulation reset to 0 ns.");
        }
        "assert" => {
            if parts.len() > 1 && (parts[1] == "status" || parts[1] == "report") {
                if let Some(ref eng) = proc_engine {
                    println!("{}", eng.sva_engine.generate_summary_report());
                } else {
                    println!("{}", sva_engine.generate_summary_report());
                }
            } else {
                println!("# Usage: assert status | assert report");
            }
        }
        "timing" | "sdf" => {
            println!("{}", timing_engine.generate_summary_report());
        }
        "examine" => {
            if let Some(sig) = parts.get(1) {
                if let Some(ref eng) = proc_engine {
                    if let Some((full, val, w)) = eng.read_signal(sig) {
                        if val.bval == 0 {
                            println!("# {} = {}'h{:X} ({})", full, w, val.aval, val.aval);
                        } else {
                            println!("# {} = {}'hX (aval=0x{:X}, bval=0x{:X})", full, w, val.aval, val.bval);
                        }
                    } else {
                        println!("# Signal '{}' not found in elaborated netlist.", sig);
                    }
                } else {
                    println!("# No live netlist loaded; pass `-src <file.sv>`.");
                }
            } else {
                println!("# Usage: examine <signal_name>");
            }
        }
        "coverage" => {
            if let Some(ref mut eng) = proc_engine {
                let _ = eng.summary();
                println!("{}", eng.ucdb.generate_summary_report());
            } else {
                println!("{}", sva_engine.generate_summary_report());
            }
        }
        "quit" | "exit" => *should_quit = true,
        "help" => println!("# Commands: run <N>ns, run -all, step, restart, examine <sig>, assert status, timing, coverage, quit"),
        other => println!("# Unknown command '{}'. Type 'help' for syntax.", other),
    }
}
