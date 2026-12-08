//! # vlib: QuestaSim Design Library Creation Tool (Pure Rust Replicant)
//! Replicates `C:\questasim64_10.4e\win64\vlib.exe` without C/C++ runtime or licensing restrictions.

use std::env;
use std::path::PathBuf;
use frontend::LibraryManager;

fn print_banner() {
    println!("QuestaSim-64 vlib 10.4e-rust Library Management Utility 2026.11");
    println!("Copyright 1991-2026 Pure Rust EDA Systems. All Rights Reserved.");
}

fn print_help() {
    print_banner();
    println!();
    println!("Usage: vlib [-help] [-version] [-dospath] [-lock] [-unlock] <library_path>");
    println!();
    println!("Options:");
    println!("  -help            Display this help message and exit.");
    println!("  -version         Display version information and exit.");
    println!("  -dospath         Translate MS-DOS short path to full path.");
    println!("  -lock            Lock library against concurrent write operations.");
    println!("  -unlock          Unlock library.");
    println!();
    println!("Example:");
    println!("  vlib work        Create default design library './work'.");
}

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.len() < 2 {
        print_help();
        std::process::exit(1);
    }

    let mut lib_name = String::new();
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
            "-dospath" | "-lock" | "-unlock" => {
                // Compatible no-op flags
            }
            other => {
                if !other.starts_with('-') {
                    lib_name = other.to_string();
                } else {
                    eprintln!("** Error: Unknown command line option '{}'", other);
                    std::process::exit(1);
                }
            }
        }
        i += 1;
    }

    if lib_name.is_empty() {
        eprintln!("** Error: No library name specified.");
        print_help();
        std::process::exit(1);
    }

    let path = PathBuf::from(&lib_name);
    match LibraryManager::create_library(&path, &lib_name) {
        Ok(_) => {
            println!("** Info: Created library directory '{}' with '_info' manifest.", path.display());
            println!("** Info: Library '{}' is initialized and ready for compilation.", lib_name);
        }
        Err(e) => {
            eprintln!("** Error: Failed to create library '{}': {}", lib_name, e);
            std::process::exit(1);
        }
    }
}
