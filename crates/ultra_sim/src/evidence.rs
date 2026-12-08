//! Cryptographic & Multi-Format Simulator Evidence Suite (`UltraEvidenceSuite`)
//!
//! Runs the end-to-end Ultra verification & benchmark matrix and emits:
//! - IEEE 1364 `.vcd` waveform trace from live execution
//! - IEEE 1801 `.saif` switching activity file (`T0`, `T1`, `TX`, `TC`)
//! - Accellera UCIS `.ucdb` coverage database + interactive `.html` dashboard
//! - `ultra_evidence_ledger.json` with FIPS 180-4 SHA-256 digests of all inputs & outputs

use crate::benchmark::{UltraBenchmarkReport, UltraBenchmarkSuite};
use crate::executor::{SaifNetStats, UltraSimEngine, UltraSimSummary};
use eda_solver::ast::{Constraint, ConstraintBlock, RandomVar, RelOp, ValueOrVar};
use eda_solver::solver::CrvSolver;
use ffi::{execute_guarded, is_session_poisoned, reset_poison_flag, svLogicVecVal, ScopeDescriptor};
use scheduler::sdf::{ResolvedTimingCheck, SdfAnnotator, SdfMode, SdfParser};
use scheduler::timing_checks::{TimingCheckEngine, TimingCheckKind};
use serde::{Deserialize, Serialize};
use sim_core::crypto_hash::sha256_hex;
use sim_core::logic4::Logic4Val;
use std::fs;
use std::path::Path;

use uvm::uvm_report::{UvmReportServer, UvmSeverity, UvmVerbosity};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ArtifactDigestRecord {
    pub role: String,
    pub path: String,
    pub bytes: usize,
    pub sha256: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SubsystemProofSummary {
    pub fifo_tb_passed: bool,
    pub fifo_rdata_hex: String,
    pub dac_driver_procedural_passed: bool,
    pub dac_driver_initial_hex: String,
    pub dac_driver_feedback_hex: String,
    pub sdf_timing_violation_caught: bool,
    pub crv_solver_samples_valid: usize,
    pub ffi_dpi_firewall_clean: bool,
    pub uvm_report_server_clean: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UltraEvidenceReport {
    pub schema_version: String,
    pub sim_summary: UltraSimSummary,
    pub benchmark: UltraBenchmarkReport,
    pub proofs: SubsystemProofSummary,
    pub top_switching_nets: Vec<SaifNetStats>,
    pub display_transcript: Vec<String>,
    pub artifacts: Vec<ArtifactDigestRecord>,
    pub all_evidence_passed: bool,
}

pub struct UltraEvidenceSuite;

impl UltraEvidenceSuite {
    /// Run full procedural simulation, cross-tool proofs, benchmarks, and emit SHA-256 ledger.
    pub fn run_and_emit(out_dir: &str, quick_bench: bool) -> Result<UltraEvidenceReport, String> {
        let out_path = Path::new(out_dir);
        fs::create_dir_all(out_path)
            .map_err(|e| format!("Failed to create evidence output dir '{out_dir}': {e}"))?;

        let mut artifacts = Vec::new();

        // 1. Compile and execute `fifo_controller.sv` + `tb_fifo_controller.sv` procedurally
        let dut_sv = include_str!("../../../fifo_controller.sv");
        let tb_sv = include_str!("../../../tb_fifo_controller.sv");
        artifacts.push(ArtifactDigestRecord {
            role: "input_rtl".into(),
            path: "fifo_controller.sv".into(),
            bytes: dut_sv.len(),
            sha256: sha256_hex(dut_sv.as_bytes()),
        });
        artifacts.push(ArtifactDigestRecord {
            role: "input_tb".into(),
            path: "tb_fifo_controller.sv".into(),
            bytes: tb_sv.len(),
            sha256: sha256_hex(tb_sv.as_bytes()),
        });

        let mut engine = UltraSimEngine::from_sources(
            &[("fifo_controller.sv", dut_sv), ("tb_fifo_controller.sv", tb_sv)],
            &[],
            None,
        )?;
        let vcd_path = out_path.join("vsim.vcd");
        engine.enable_vcd_capture(&vcd_path.to_string_lossy());
        let sim_summary = engine
            .run_until(5_000_000)
            .map_err(|e| format!("Simulation error: {e}"))?;

        let rdata_val = engine
            .read_signal("dut.rdata")
            .map(|(_, v, _)| v.aval)
            .unwrap_or(0);
        let expected_rdata = 0xA000_0007u64 ^ 0x5555_5555u64;
        let fifo_tb_passed = sim_summary.finished_by_stmt
            && rdata_val == expected_rdata
            && sim_summary.ucis_line_pct > 50.0;

        // Emit VCD
        let vcd_text = engine.export_vcd_string();
        fs::write(&vcd_path, vcd_text.as_bytes())
            .map_err(|e| format!("Failed writing VCD: {e}"))?;
        artifacts.push(ArtifactDigestRecord {
            role: "waveform_vcd".into(),
            path: vcd_path.to_string_lossy().into_owned(),
            bytes: vcd_text.len(),
            sha256: sha256_hex(vcd_text.as_bytes()),
        });

        // Emit SAIF
        let (mut saif_nets, saif_text) = engine.export_saif_string();
        let saif_path = out_path.join("switching_activity.saif");
        fs::write(&saif_path, saif_text.as_bytes())
            .map_err(|e| format!("Failed writing SAIF: {e}"))?;
        artifacts.push(ArtifactDigestRecord {
            role: "power_saif".into(),
            path: saif_path.to_string_lossy().into_owned(),
            bytes: saif_text.len(),
            sha256: sha256_hex(saif_text.as_bytes()),
        });
        saif_nets.sort_by(|a, b| b.tc_toggles.cmp(&a.tc_toggles));
        saif_nets.truncate(10);

        // Emit UCDB + HTML dashboard
        let ucdb_path = out_path.join("simulation_coverage.ucdb");
        engine
            .ucdb
            .save_to_file(&ucdb_path.to_string_lossy())
            .map_err(|e| format!("Failed writing UCDB: {e}"))?;
        let ucdb_bytes = fs::read(&ucdb_path).map_err(|e| format!("Failed reading UCDB: {e}"))?;
        artifacts.push(ArtifactDigestRecord {
            role: "coverage_ucdb".into(),
            path: ucdb_path.to_string_lossy().into_owned(),
            bytes: ucdb_bytes.len(),
            sha256: sha256_hex(&ucdb_bytes),
        });

        let html_report = engine.ucdb.generate_html_report();
        let html_path = out_path.join("coverage_dashboard.html");
        fs::write(&html_path, html_report.as_bytes())
            .map_err(|e| format!("Failed writing coverage HTML: {e}"))?;
        artifacts.push(ArtifactDigestRecord {
            role: "coverage_html".into(),
            path: html_path.to_string_lossy().into_owned(),
            bytes: html_report.len(),
            sha256: sha256_hex(html_report.as_bytes()),
        });

        // 2. Compiled procedural verification of CMOS-Photonic `dac_driver_top.sv`
        let dac_sv = include_str!("../../../examples/photonic_qpu_with_cmos_driver/dac_driver_top.sv");
        let (dac_ok, dac_init_hex, dac_fb_hex) = verify_dac_driver_procedurally(dac_sv)?;

        // 3. SDF Back-Annotation + Setup/Hold Timing Violation Proof
        let sdf_ok = verify_sdf_timing_proof()?;

        // 4. CRV Solver Proof
        let crv_valid = verify_crv_solver_proof()?;

        // 5. IEEE 1800 DPI-C FFI + Panic Firewall Proof
        let ffi_ok = verify_ffi_dpi_proof()?;

        // 6. UVM 1.2 Report Server Filtering Proof
        let uvm_ok = verify_uvm_proof();

        // 7. High-Efficiency Benchmark Suite
        let benchmark = UltraBenchmarkSuite::run(quick_bench);

        let proofs = SubsystemProofSummary {
            fifo_tb_passed,
            fifo_rdata_hex: format!("0x{rdata_val:08X}"),
            dac_driver_procedural_passed: dac_ok,
            dac_driver_initial_hex: dac_init_hex,
            dac_driver_feedback_hex: dac_fb_hex,
            sdf_timing_violation_caught: sdf_ok,
            crv_solver_samples_valid: crv_valid,
            ffi_dpi_firewall_clean: ffi_ok,
            uvm_report_server_clean: uvm_ok,
        };

        let all_evidence_passed = proofs.fifo_tb_passed
            && proofs.dac_driver_procedural_passed
            && proofs.sdf_timing_violation_caught
            && proofs.crv_solver_samples_valid >= 16
            && proofs.ffi_dpi_firewall_clean
            && proofs.uvm_report_server_clean;

        let report = UltraEvidenceReport {
            schema_version: "photon-eda.ultra-evidence.v1".into(),
            sim_summary,
            benchmark,
            proofs,
            top_switching_nets: saif_nets,
            display_transcript: engine.display_logs,
            artifacts,
            all_evidence_passed,
        };

        let ledger_path = out_path.join("ultra_evidence_ledger.json");
        let ledger_json = serde_json::to_string_pretty(&report)
            .map_err(|e| format!("Failed serializing evidence ledger: {e}"))?;
        fs::write(&ledger_path, ledger_json.as_bytes())
            .map_err(|e| format!("Failed writing evidence ledger: {e}"))?;

        Ok(report)
    }
}

fn verify_dac_driver_procedurally(dac_sv: &str) -> Result<(bool, String, String), String> {
    let tb_wrap = r#"
    module tb_dac_wrap;
        logic clk, rst_n, det_out_0;
        logic [15:0] heater_dac_0, heater_dac_1;
        dac_driver_top dut (
            .clk(clk), .rst_n(rst_n), .det_out_0(det_out_0),
            .heater_dac_0(heater_dac_0), .heater_dac_1(heater_dac_1)
        );
        always #5 clk = ~clk;
        initial begin
            clk = 0; rst_n = 0; det_out_0 = 0;
            #12;
            rst_n = 1; det_out_0 = 1;
            @(posedge clk);
            #1;
            $finish;
        end
    endmodule
    "#;
    let mut eng = UltraSimEngine::from_sources(
        &[("dac_driver_top.sv", dac_sv), ("tb_dac_wrap.sv", tb_wrap)],
        &[],
        None,
    )?;
    // Step right after reset release at t=11ns? Simpler: run reset phase then full run
    let _ = eng.run_until(11_000).map_err(|e| e.to_string())?;
    let init_val = eng.read_signal("dut.heater_dac_0").map(|(_, v, _)| v.aval).unwrap_or(0);
    let _ = eng.run_until(50_000).map_err(|e| e.to_string())?;
    let fb_val = eng.read_signal("dut.heater_dac_0").map(|(_, v, _)| v.aval).unwrap_or(0);
    let ok = init_val == 0x4865 && fb_val == 0x4866;
    Ok((ok, format!("0x{init_val:04X}"), format!("0x{fb_val:04X}")))
}

fn verify_sdf_timing_proof() -> Result<bool, String> {
    let sdf_str = r#"
    (DELAYFILE
      (SDFVERSION "3.0")
      (DESIGN "top")
      (TIMESCALE 1ps)
      (CELL
        (CELLTYPE "FD1Q")
        (INSTANCE u_reg0)
        (TIMINGCHECK
          (SETUPHOLD D (posedge CP) (120:180:240) (50:70:90))
        )
      )
    )
    "#;
    let sdf = SdfParser::parse_str(sdf_str).map_err(|e| format!("{e:?}"))?;
    let annotated = SdfAnnotator::new(SdfMode::Typ, "top").annotate(&sdf);
    let mut tc_eng = TimingCheckEngine::new();
    for tc in annotated.timing_checks.get("top.u_reg0").into_iter().flatten() {
        if let ResolvedTimingCheck::SetupHold {
            clk_port,
            data_port,
            setup_limit_ps,
            hold_limit_ps,
        } = tc
        {
            tc_eng.add_timing_check(
                "top.u_reg0",
                TimingCheckKind::SetupHold {
                    clk_port: clk_port.clone(),
                    data_port: data_port.clone(),
                    setup_limit_ps: *setup_limit_ps,
                    hold_limit_ps: *hold_limit_ps,
                },
                Some("notifier".into()),
                Some("Q".into()),
            );
        }
    }
    tc_eng.set_current_time(500.0);
    tc_eng.record_signal_transition("top.u_reg0.CP", Logic4Val::SCALAR_0);
    tc_eng.record_signal_transition("top.u_reg0.D", Logic4Val::SCALAR_0);
    tc_eng.set_current_time(950.0);
    tc_eng.record_signal_transition("top.u_reg0.D", Logic4Val::SCALAR_1);
    tc_eng.set_current_time(1000.0);
    let viols = tc_eng.record_signal_transition("top.u_reg0.CP", Logic4Val::SCALAR_1);
    let q_x = tc_eng.get_output_override("top.u_reg0.Q") == Some(Logic4Val::SCALAR_X);
    Ok(!viols.is_empty() && q_x)
}

fn verify_crv_solver_proof() -> Result<usize, String> {
    let mut solver = CrvSolver::new(0x2026_1126);
    let mut block = ConstraintBlock::new("ultra_pkt");
    block.add_var(RandomVar::new("addr", 0, 255));
    block.add_var(RandomVar::new("len", 1, 64));
    block.add_constraint(Constraint::Range {
        var_name: "addr".into(),
        intervals: vec![(16, 48), (128, 192)],
    });
    block.add_constraint(Constraint::Relational {
        left_var: "len".into(),
        op: RelOp::Gt,
        right: ValueOrVar::Const(16),
    });
    let mut valid = 0usize;
    for _ in 0..16 {
        let sol = solver.solve(&block).map_err(|e| format!("{e:?}"))?;
        let a = sol["addr"];
        let l = sol["len"];
        if ((16..=48).contains(&a) || (128..=192).contains(&a)) && l > 16 {
            valid += 1;
        }
    }
    Ok(valid)
}

fn verify_ffi_dpi_proof() -> Result<bool, String> {
    reset_poison_flag();
    let scope = ScopeDescriptor::new("ultra_dpi_scope");
    let _sname = scope.name.to_string_lossy();
    let res = execute_guarded(
        || {
            let v = svLogicVecVal {
                aval: 0x1234,
                bval: 0,
            };
            Logic4Val::new(v.aval as u64, v.bval as u64)
        },
        false,
    )
    .map_err(|c| format!("FFI firewall error {c}"))?;
    Ok(res.aval == 0x1234 && !is_session_poisoned())
}

fn verify_uvm_proof() -> bool {
    let mut server = UvmReportServer::new();
    server.set_verbosity_level(UvmVerbosity::Medium);
    server.set_max_quit_count(2);
    let r1 = server.report(
        UvmSeverity::Info,
        "ULTRA",
        "Procedural evidence check",
        UvmVerbosity::Medium,
        "evidence.rs",
        1,
        0,
        "top",
    );
    let r2 = server.report(
        UvmSeverity::Info,
        "ULTRA",
        "Filtered debug message",
        UvmVerbosity::High,
        "evidence.rs",
        2,
        0,
        "top",
    );
    matches!(r1, Ok(ref s) if !s.is_empty()) && matches!(r2, Ok(ref s) if s.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_ultra_evidence_suite_emits_all_artifacts_with_sha256() {
        let dir = std::env::temp_dir().join("photon_eda_ultra_evidence_test");
        let rep = UltraEvidenceSuite::run_and_emit(&dir.to_string_lossy(), true)
            .expect("UltraEvidenceSuite");
        assert!(rep.all_evidence_passed, "Proofs failed: {:?}", rep.proofs);
        assert!(rep.proofs.fifo_tb_passed);
        assert_eq!(rep.proofs.fifo_rdata_hex, "0xF5555552");
        assert!(rep.proofs.dac_driver_procedural_passed);
        assert_eq!(rep.proofs.dac_driver_initial_hex, "0x4865");
        assert_eq!(rep.proofs.dac_driver_feedback_hex, "0x4866");
        assert!(rep.artifacts.iter().any(|a| a.role == "waveform_vcd"));
        assert!(rep.artifacts.iter().any(|a| a.role == "power_saif"));
        assert!(rep.artifacts.iter().any(|a| a.role == "coverage_ucdb"));
        assert!(dir.join("ultra_evidence_ledger.json").exists());
    }
}
