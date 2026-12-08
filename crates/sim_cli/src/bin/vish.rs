//! # vish: QuestaSim Visual Shell & GUI Workbench Host (Pure Rust Replicant)
//! Replicates `C:\questasim64_10.4e\win64\vish.exe` by launching the native Win32 Desktop Workbench.

use std::env;
use std::process::Command;

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    println!("QuestaSim-64 vish 10.4e-rust GUI Host 2026.11");
    println!("Launching native Win32 Desktop Workbench...");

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
