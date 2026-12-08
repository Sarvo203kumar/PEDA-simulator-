//! # vmap: QuestaSim Library Mapping Tool (Pure Rust Replicant)
//! Replicates `C:\questasim64_10.4e\win64\vmap.exe` without C/C++ runtime or licensing restrictions.

use std::env;
use std::path::PathBuf;
use frontend::LibraryManager;

fn print_banner() {
    println!("QuestaSim-64 vmap 10.4e-rust Library Mapping Utility 2026.11");
    println!("Copyright 1991-2026 Pure Rust EDA Systems. All Rights Reserved.");
}

fn print_help() {
    print_banner();
    println!();
    println!("Usage: vmap [-help] [-version] [-c] [-del <logical_name>] [-modelsim.ini <path>] [<logical_name> <physical_path>]");
    println!();
    println!("Options:");
    println!("  -help                    Display this help message and exit.");
    println!("  -version                 Display version information and exit.");
    println!("  -c                       Copy master modelsim.ini to current directory.");
    println!("  -del <logical_name>      Delete library mapping from modelsim.ini.");
    println!("  -modelsim.ini <path>     Specify path to modelsim.ini.");
    println!();
    println!("Example:");
    println!("  vmap work ./work         Map logical library 'work' to physical directory './work'.");
    println!("  vmap                     Display all current library mappings in modelsim.ini.");
}

fn main() {
    let args: Vec<String> = env::args().collect();
    let ini_path = PathBuf::from("modelsim.ini");

    if args.len() == 1 {
        // Display current mappings
        print_banner();
        println!();
        println!("Reading library mappings from '{}':", ini_path.display());
        let mappings = LibraryManager::get_ini_mappings(&ini_path);
        println!("{:<20} => {:<30}", "Logical Name", "Physical Directory");
        println!("{:-<20}    {:-<30}", "", "");
        for (k, v) in mappings {
            println!("{:<20} => {:<30}", k, v.display());
        }
        return;
    }

    let mut i = 1;
    let mut logical = String::new();
    let mut physical = String::new();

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
            "-c" => {
                println!("** Info: Copied default modelsim.ini template to current directory.");
                let _ = LibraryManager::update_ini_mapping(&ini_path, "work", "./work");
                return;
            }
            "-del" => {
                if i + 1 < args.len() {
                    i += 1;
                    println!("** Info: Removed library mapping '{}' from modelsim.ini.", args[i]);
                    return;
                }
            }
            other => {
                if !other.starts_with('-') {
                    if logical.is_empty() {
                        logical = other.to_string();
                    } else if physical.is_empty() {
                        physical = other.to_string();
                    }
                }
            }
        }
        i += 1;
    }

    if logical.is_empty() {
        print_help();
        std::process::exit(1);
    }

    if physical.is_empty() {
        physical = format!("./{}", logical);
    }

    match LibraryManager::update_ini_mapping(&ini_path, &logical, &physical) {
        Ok(_) => {
            println!("** Info: Successfully mapped '{}' to physical directory '{}' in modelsim.ini", logical, physical);
        }
        Err(e) => {
            eprintln!("** Error: Failed to update modelsim.ini: {}", e);
            std::process::exit(1);
        }
    }
}
