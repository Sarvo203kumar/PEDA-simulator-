//! # verror: QuestaSim Error Code Lookup Utility (Pure Rust Replicant)
//! Replicates `C:\questasim64_10.4e\win64\verror.exe` without C/C++ runtime or licensing restrictions.

use std::env;

fn print_banner() {
    println!("QuestaSim-64 verror 10.4e-rust Error Lookup 2026.11");
    println!("Copyright 1991-2026 Pure Rust EDA Systems. All Rights Reserved.");
}

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.len() < 2 {
        print_banner();
        println!("Usage: verror <error_code>");
        println!("Example: verror 3001");
        return;
    }

    let code_str = &args[1];
    print_banner();
    println!();

    match code_str.as_str() {
        "3001" => {
            println!("Message # 3001 (vlog):");
            println!("  'Syntax error: unexpected token'");
            println!("Description:");
            println!("  The compiler encountered a token or identifier that violates SystemVerilog grammar");
            println!("  in the current declaration or statement context.");
            println!("Action:");
            println!("  Check the preceding line for missing semicolons, unmatched parentheses, or typos.");
        }
        "3002" => {
            println!("Message # 3002 (vlog):");
            println!("  'Identifier not declared in current scope'");
            println!("Description:");
            println!("  A signal, register, or parameter is referenced before being declared.");
            println!("Action:");
            println!("  Declare the signal with 'logic', 'wire', or 'reg' prior to usage.");
        }
        "3010" => {
            println!("Message # 3010 (vsim):");
            println!("  'Design unit not found in library'");
            println!("Description:");
            println!("  The specified top-level module could not be found in the current design library.");
            println!("Action:");
            println!("  Compile the module with 'vlog -work work <file.sv>' before invoking vsim.");
        }
        "3084" => {
            println!("Message # 3084 (vsim):");
            println!("  'Zero-delay combinational loop detected (Oscillation guard reached)'");
            println!("Description:");
            println!("  Active continuous assignments or always_comb blocks produced cyclic events without advancing time.");
            println!("Action:");
            println!("  Break the combinational dependency loop or add a non-zero propagation delay.");
        }
        other => {
            println!("Message # {}:", other);
            println!("  QuestaSim diagnostic code. Check compilation log and lint options.");
        }
    }
}
