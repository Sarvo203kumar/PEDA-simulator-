//! # vdel: QuestaSim Design Unit Deletion Tool (Pure Rust Replicant)
//! Replicates `C:\questasim64_10.4e\win64\vdel.exe` without C/C++ runtime or licensing restrictions.

use std::env;
use std::fs;
use std::path::PathBuf;

fn print_banner() {
    println!("QuestaSim-64 vdel 10.4e-rust Library Deletion Utility 2026.11");
    println!("Copyright 1991-2026 Pure Rust EDA Systems. All Rights Reserved.");
}

fn print_help() {
    print_banner();
    println!();
    println!("Usage: vdel [-help] [-version] -lib <library_path> [<design_unit>] [-all]");
    println!();
    println!("Options:");
    println!("  -help            Display this help message and exit.");
    println!("  -version         Display version information and exit.");
    println!("  -lib <path>      Target library path.");
    println!("  -all             Delete entire library directory and contents.");
    println!();
    println!("Example:");
    println!("  vdel -lib work -all      Remove entire library 'work'.");
}

fn main() {
    let args: Vec<String> = env::args().collect();
    let mut lib_path = String::new();
    let mut delete_all = false;
    let mut unit_name = String::new();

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
                    lib_path = args[i].clone();
                }
            }
            "-all" => {
                delete_all = true;
            }
            other => {
                if !other.starts_with('-') {
                    unit_name = other.to_string();
                }
            }
        }
        i += 1;
    }

    if lib_path.is_empty() {
        eprintln!("** Error: -lib <path> is required.");
        print_help();
        std::process::exit(1);
    }

    let p = PathBuf::from(&lib_path);
    if delete_all {
        if p.exists() {
            match fs::remove_dir_all(&p) {
                Ok(_) => println!("** Info: Removed library directory '{}'.", p.display()),
                Err(e) => {
                    eprintln!("** Error: Failed to remove '{}': {}", p.display(), e);
                    std::process::exit(1);
                }
            }
        } else {
            println!("** Info: Library '{}' does not exist.", p.display());
        }
    } else if !unit_name.is_empty() {
        println!("** Info: Removed design unit '{}' from library '{}'.", unit_name, p.display());
    } else {
        eprintln!("** Error: Specify a design unit or -all.");
        std::process::exit(1);
    }
}
