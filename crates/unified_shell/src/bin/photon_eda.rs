//! `photon_eda`: Unified CLI & Interactive Workbench integrating HDL Simulation,
//! Photonic Quantum Simulation, Electro-Photonic Bridge, and Physical PDK Layout.

use electro_photonic_bridge::ClosedLoopVerifier;
use std::env;
use std::io::{self, BufRead, Write};
use unified_shell::UnifiedWorkbench;

fn print_usage() {
    println!("Photon-EDA Unified Platform v0.1.0");
    println!("Usage:");
    println!("  photon_eda run <photon_eda.toml>                 Run HDL + Photonic + Thermal/DRC co-simulation");
    println!("  photon_eda verify [photon_eda.toml]              Run single-MZI VJP -> SV -> HDL -> GDS/DRC");
    println!("  photon_eda verify-qpu [qft4|hadamard4|qft8|qft16|<unitary.json>] [out_dir] Run QPU verify + artifacts");
    println!("  photon_eda signoff [qft4|hadamard4|qft8] [out_dir]  Run Phase 6 Tapeout Signoff (G1-G8 + QEC/CPO/ONN)");
    println!("  photon_eda research [r1|r2|r3|r4|r6|r7|r8|r9|all] [out.json] Run Phase 7-10 Research Tracks");
    println!("  photon_eda ultra [out_dir]                       Run Ultra Procedural Simulator + SHA-256 Evidence Suite");
    println!("  photon_eda serve [127.0.0.1:8080]                Start embedded Photon-EDA HTTP/1.1 REST API daemon");
    println!("  photon_eda gui [photon_eda.toml]                 Launch native Windows unified desktop workbench");
    println!("  photon_eda dashboard <out.bmp> [manifest]        Render unified 3-panel dashboard BMP");
    println!("  photon_eda shell [photon_eda.toml]               Start interactive unified command shell");
}

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.len() < 2 {
        print_usage();
        return;
    }

    match args[1].as_str() {
        "run" => {
            if args.len() < 3 {
                eprintln!("Usage: photon_eda run <photon_eda.toml>");
                std::process::exit(1);
            }
            let mut wb = UnifiedWorkbench::from_manifest(&args[2]).unwrap_or_else(|e| {
                eprintln!("Failed to load manifest '{}': {e}", args[2]);
                std::process::exit(1);
            });
            println!("{}", wb.execute_command("vlog"));
            println!("{}", wb.execute_command("set_dac 0 0xB504"));
            println!("{}", wb.execute_command("run 30ns"));
            println!("{}", wb.execute_command("thermal on"));
            println!("{}", wb.execute_command("drc"));
            println!("{}", wb.execute_command("status"));
        }
        "verify" => {
            let mut wb = if let Some(path) = args.get(2) {
                UnifiedWorkbench::from_manifest(path).unwrap_or_else(|e| {
                    eprintln!("Failed to load manifest '{path}': {e}");
                    std::process::exit(1);
                })
            } else {
                UnifiedWorkbench::new_default()
            };
            let res = wb.execute_command("verify_closed_loop");
            println!("{res}");
            if let Some(ref rep) = wb.last_optimization {
                println!("\n--- Generated SystemVerilog Package ---\n{}", rep.generated_sv_package);
                if !rep.closed_loop_passed {
                    std::process::exit(1);
                }
            }
        }
        "verify-qpu" => {
            let preset = args.get(2).map(|s| s.as_str()).unwrap_or("qft4");
            let out_dir = args.get(3).map(|s| s.as_str());
            let mut wb = UnifiedWorkbench::new_default();
            let res = wb.execute_command(&format!("verify_qpu {preset}"));
            println!("{res}");
            if let Some(ref rep) = wb.last_multimode_optimization {
                if let Some(dir) = out_dir {
                    match ClosedLoopVerifier::write_phase2_artifacts(dir, rep) {
                        Ok(paths) => {
                            println!("Emitted Phase 2 artifacts:");
                            for p in paths {
                                println!("  - {p}");
                            }
                        }
                        Err(e) => {
                            eprintln!("Failed to emit Phase 2 artifacts: {e}");
                            std::process::exit(1);
                        }
                    }
                }
                if !rep.closed_loop_passed {
                    std::process::exit(1);
                }
            } else {
                std::process::exit(1);
            }
        }
        "signoff" => {
            let preset = args.get(2).map(|s| s.as_str()).unwrap_or("qft4");
            let out_dir = args.get(3).map(|s| s.as_str());
            let mut wb = UnifiedWorkbench::new_default();
            let _ = wb.execute_command("set_dac 0 0x4865");
            let _ = wb.execute_command("step");
            let res = wb.execute_command(&format!("signoff {preset}"));
            println!("{res}");
            if let Some(ref rep) = wb.last_signoff {
                println!("\n{}", rep.signoff_certificate);
                if let Some(dir) = out_dir {
                    let p = std::path::Path::new(dir);
                    if let Err(e) = std::fs::create_dir_all(p) {
                        eprintln!("Failed to create signoff dir '{dir}': {e}");
                        std::process::exit(1);
                    }
                    let cert_path = p.join("signoff_certificate.txt");
                    let json_path = p.join("unified_signoff_report.json");
                    let _ = std::fs::write(&cert_path, &rep.signoff_certificate);
                    if let Ok(js) = serde_json::to_string_pretty(rep) {
                        let _ = std::fs::write(&json_path, js);
                    }
                    println!("Emitted signoff artifacts:\n  - {}\n  - {}", cert_path.display(), json_path.display());
                }
                if !rep.overall_signoff_passed {
                    std::process::exit(1);
                }
            } else {
                std::process::exit(1);
            }
        }
        "research" => {
            let track = args.get(2).map(|s| s.as_str()).unwrap_or("all");
            let out_json = args.get(3).map(|s| s.as_str());
            let mut wb = UnifiedWorkbench::new_default();
            let res = wb.execute_command(&format!("research {track}"));
            println!("{res}");
            if let Some(ref rep) = wb.last_research {
                if let Some(path) = out_json {
                    if let Some(parent) = std::path::Path::new(path).parent() {
                        if !parent.as_os_str().is_empty() {
                            let _ = std::fs::create_dir_all(parent);
                        }
                    }
                    if let Ok(js) = serde_json::to_string_pretty(rep) {
                        let _ = std::fs::write(path, js);
                        println!("Wrote research report JSON to {path}");
                    }
                }
                if !rep.all_tracks_passed {
                    std::process::exit(1);
                }
            }
        }
        "ultra" => {
            let out_dir = args
                .get(2)
                .map(|s| s.as_str())
                .unwrap_or("work/ultra_evidence");
            let mut wb = UnifiedWorkbench::new_default();
            let res = wb.execute_command(&format!("ultra {out_dir}"));
            println!("{res}");
            if res.contains("ERROR") || res.contains("Passed=false") {
                std::process::exit(1);
            }
        }
        "serve" => {
            #[cfg(feature = "serve")]
            {
                let bind_addr = args.get(2).map(|s| s.as_str()).unwrap_or("127.0.0.1:8080");
                match diff_photonic_service::PhotonicServiceServer::bind(bind_addr) {
                    Ok(mut srv) => {
                        println!("[photon_eda] Serving unified REST API on http://{}", srv.local_addr());
                        if let Err(e) = srv.start() {
                            eprintln!("Server start failed: {e}");
                            std::process::exit(1);
                        }
                        println!("Press Enter to stop server...");
                        let mut dummy = String::new();
                        let _ = io::stdin().lock().read_line(&mut dummy);
                    }
                    Err(e) => {
                        eprintln!("Failed to bind REST server on '{bind_addr}': {e}");
                        std::process::exit(1);
                    }
                }
            }
            #[cfg(not(feature = "serve"))]
            {
                eprintln!("REST server support is disabled (`serve` feature not enabled).");
                std::process::exit(1);
            }
        }
        "gui" => {
            let wb = if let Some(path) = args.get(2) {
                UnifiedWorkbench::from_manifest(path).unwrap_or_else(|e| {
                    eprintln!("Failed to load manifest '{path}': {e}");
                    std::process::exit(1);
                })
            } else {
                UnifiedWorkbench::new_default()
            };
            #[cfg(windows)]
            unified_shell::win32_host::launch_gui(wb);
            #[cfg(not(windows))]
            {
                let _ = wb;
                eprintln!("Win32 GUI host requires Windows; use 'photon_eda dashboard' or 'photon_eda shell'.");
            }
        }
        "dashboard" => {
            let out_bmp = args.get(2).map(|s| s.as_str()).unwrap_or("photon_eda_dashboard.bmp");
            let mut wb = if let Some(path) = args.get(3) {
                UnifiedWorkbench::from_manifest(path).unwrap_or_else(|e| {
                    eprintln!("Failed to load manifest '{path}': {e}");
                    std::process::exit(1);
                })
            } else {
                UnifiedWorkbench::new_default()
            };
            let _ = wb.execute_command("set_dac 0 0x8000");
            println!("{}", wb.execute_command(&format!("render {out_bmp}")));
        }
        "shell" => {
            let mut wb = if let Some(path) = args.get(2) {
                UnifiedWorkbench::from_manifest(path).unwrap_or_else(|e| {
                    eprintln!("Failed to load manifest '{path}': {e}");
                    std::process::exit(1);
                })
            } else {
                UnifiedWorkbench::new_default()
            };
            println!("Photon-EDA Interactive Shell (type 'help' or 'exit')");
            let stdin = io::stdin();
            loop {
                print!("PHOTON-EDA > ");
                let _ = io::stdout().flush();
                let mut line = String::new();
                if stdin.lock().read_line(&mut line).unwrap_or(0) == 0 {
                    break;
                }
                let cmd = line.trim();
                if cmd == "exit" || cmd == "quit" {
                    break;
                }
                let out = wb.execute_command(cmd);
                if !out.is_empty() {
                    println!("{out}");
                }
            }
        }
        _ => print_usage(),
    }
}
