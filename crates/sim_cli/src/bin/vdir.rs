//! # vdir: QuestaSim Library Directory Inspection Tool (Pure Rust Replicant)
//! Replicates `C:\questasim64_10.4e\win64\vdir.exe` without C/C++ runtime or licensing restrictions.

use std::env;
use std::path::PathBuf;
use frontend::LibraryManager;

fn print_banner() {
    println!("QuestaSim-64 vdir 10.4e-rust Library Directory Utility 2026.11");
    println!("Copyright 1991-2026 Pure Rust EDA Systems. All Rights Reserved.");
}

fn print_help() {
    print_banner();
    println!();
    println!("Usage: vdir [-help] [-version] [-lib <library_path>] [<library_name>]");
    println!();
    println!("Options:");
    println!("  -help            Display this help message and exit.");
    println!("  -version         Display version information and exit.");
    println!("  -lib <path>      Specify physical library directory.");
    println!();
    println!("Example:");
    println!("  vdir work        List all compiled design units in library 'work'.");
}

fn main() {
    let args: Vec<String> = env::args().collect();
    let mut lib_target = "work".to_string();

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
            "-lib" => {
                if i + 1 < args.len() {
                    i += 1;
                    lib_target = args[i].clone();
                }
            }
            other => {
                if !other.starts_with('-') {
                    lib_target = other.to_string();
                }
            }
        }
        i += 1;
    }

    let path = PathBuf::from(&lib_target);
    match LibraryManager::read_manifest(&path) {
        Ok(manifest) => {
            print_banner();
            println!();
            println!("Library '{}' [Manifest: {}]:", manifest.library_name, manifest.version);
            println!("  Created: {}", manifest.created_at);
            println!("  Design Units: {}", manifest.units.len());
            println!();
            println!("{:<24} {:<10} {:<6} {:<8} {:<10} {:<24}", "Design Unit", "Type", "Ports", "Signals", "Asserts", "Source File");
            println!("{:-<24} {:-<10} {:-<6} {:-<8} {:-<10} {:-<24}", "", "", "", "", "", "");
            for u in &manifest.units {
                println!(
                    "{:<24} {:<10} {:<6} {:<8} {:<10} {:<24}",
                    u.name, u.kind, u.port_count, u.signal_count, u.assertion_count, u.source_path
                );
            }
        }
        Err(e) => {
            eprintln!("** Error: Could not inspect library '{}': {}", lib_target, e);
            std::process::exit(1);
        }
    }
}
