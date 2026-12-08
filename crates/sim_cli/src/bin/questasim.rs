//! # questasim: Siemens QuestaSim Master Launcher (Pure Rust Replicant)
//! Replicates `C:\questasim64_10.4e\win64\questasim.exe` by launching the native Win32 Desktop Workbench.

use std::env;
use std::process::Command;

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    println!("QuestaSim-64 10.4e-rust Master Launcher 2026.11");
    println!("Copyright 1991-2026 Pure Rust EDA Systems. All Rights Reserved.");

    let candidates = [
        "sim_gui.exe",
        "target/release/sim_gui.exe",
        "target/debug/sim_gui.exe",
        "../target/release/sim_gui.exe",
    ];

    for c in candidates {
        if std::path::Path::new(c).exists() {
            let _ = Command::new(c).args(&args).status();
            return;
        }
    }

    let _ = Command::new("sim_gui").args(&args).status();
}
