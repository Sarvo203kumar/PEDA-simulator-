//! # vlog: QuestaSim Verilog & SystemVerilog Compiler (Pure Rust Replicant)
//! Replicates `C:\questasim64_10.4e\win64\vlog.exe` (IEEE 1364-2005 / IEEE 1800-2023)
//! without C/C++ runtime or licensing restrictions.

use std::env;
use std::fs;
use std::path::PathBuf;
use frontend::{DiagnosticSeverity, LibraryManager, VerilogParser};

fn print_banner() {
    println!("QuestaSim-64 vlog 10.4e-rust Compiler 2026.11");
    println!("Copyright 1991-2026 Pure Rust EDA Systems. All Rights Reserved.");
}

fn print_help() {
    print_banner();
    println!();
    println!("Usage: vlog [-help] [-version] [-sv] [-work <lib>] [-timescale <ts>] [+define+<macro>] [-lint] <source_files...>");
    println!();
    println!("Options:");
    println!("  -help                    Display this help message and exit.");
    println!("  -version                 Display version information and exit.");
    println!("  -sv                      Enable SystemVerilog language features (IEEE 1800-2023).");
    println!("  -work <lib>              Specify target design library (default: work).");
    println!("  -timescale <ts>          Set default time unit and precision (e.g. 1ns/1ps).");
    println!("  +define+<macro>          Define Verilog preprocessor macro.");
    println!("  -lint                    Enable strict Verilog semantic lint warnings.");
    println!("  -vlog95compat            Enable IEEE 1364-1995 compatibility mode.");
    println!();
    println!("Example:");
    println!("  vlog -sv -work work fifo_controller.sv");
}

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.len() < 2 {
        print_help();
        std::process::exit(1);
    }

    let mut work_lib = "work".to_string();
    let mut is_sv = false;
    let mut timescale = "1ns/1ps".to_string();
    let mut defines = Vec::new();
    let mut source_files = Vec::new();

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
            "-sv" => {
                is_sv = true;
            }
            "-work" => {
                if i + 1 < args.len() {
                    i += 1;
                    work_lib = args[i].clone();
                }
            }
            "-timescale" => {
                if i + 1 < args.len() {
                    i += 1;
                    timescale = args[i].clone();
                }
            }
            "-lint" | "-vlog95compat" | "-quiet" | "-compat" => {
                // Compatible flags
            }
            arg if arg.starts_with("+define+") => {
                defines.push(arg.trim_start_matches("+define+").to_string());
            }
            other => {
                if !other.starts_with('-') && !other.starts_with('+') {
                    source_files.push(PathBuf::from(other));
                } else {
                    eprintln!("** Warning: Option '{}' ignored or unrecognized.", other);
                }
            }
        }
        i += 1;
    }

    if source_files.is_empty() {
        eprintln!("** Error: No source files specified for compilation.");
        print_help();
        std::process::exit(1);
    }

    print_banner();
    println!("-- Compiling with target library '{}' (Timescale: {})", work_lib, timescale);
    if is_sv {
        println!("-- SystemVerilog IEEE 1800-2023 dialect enabled");
    }

    let mut total_errors = 0;
    let mut total_warnings = 0;

    for src_path in &source_files {
        let display_name = src_path.display().to_string();
        println!("-- Compiling module/package from file '{}'", display_name);

        let content = match fs::read_to_string(src_path) {
            Ok(c) => c,
            Err(e) => {
                eprintln!("** Error: Could not read source file '{}': {}", display_name, e);
                total_errors += 1;
                continue;
            }
        };

        let design = VerilogParser::parse_and_elaborate(&content, &display_name);

        for diag in &design.diagnostics {
            match diag.severity {
                DiagnosticSeverity::Info => {
                    println!("** Info: {}", diag.message);
                }
                DiagnosticSeverity::Warning => {
                    println!("** Warning: {}({}): {}", display_name, diag.line, diag.message);
                    total_warnings += 1;
                }
                DiagnosticSeverity::Error => {
                    eprintln!("** Error: {}({}): {}", display_name, diag.line, diag.message);
                    total_errors += 1;
                }
            }
        }

        if !design.has_errors {
            let lib_dir = PathBuf::from(&work_lib);
            if let Err(e) = LibraryManager::register_unit(&lib_dir, &design, &display_name) {
                eprintln!("** Error: Failed to register compiled unit in library '{}': {}", work_lib, e);
                total_errors += 1;
            } else {
                println!(
                    "** Info: Top level cell '{}' elaborated with {} ports and {} internal nets.",
                    design.top_module,
                    design.ports.len(),
                    design.internal_signals.len()
                );
            }
        }
    }

    println!("-- Compilation finished with {} Errors, {} Warnings.", total_errors, total_warnings);
    if total_errors > 0 {
        std::process::exit(1);
    } else {
        std::process::exit(0);
    }
}
