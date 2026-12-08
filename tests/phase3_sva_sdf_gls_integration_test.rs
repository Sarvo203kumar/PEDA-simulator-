//! Phase 3 Integration Test: SVA Temporal Assertion Engine & IEEE 1497 SDF Dynamic Timing Back-Annotation
//!
//! Validates Phase 3 exit criteria:
//! 1. `templates/sva_protocol_checker.sv` executes and catches protocol violations in dynamic simulation.
//! 2. Post-layout netlists execute with SDF back-annotation, accurately detecting setup/hold violations and propagating X states.

use std::collections::HashMap;
use std::fs;
use scheduler::sdf::{SdfAnnotator, SdfMode, SdfParser};
use scheduler::timing_checks::{TimingCheckEngine, TimingCheckKind};
use sim_core::logic4::Logic4Val;
use sva::{SvaEngine, SvaEvent, SvaParser};

#[test]
fn test_phase3_sva_protocol_checker_exit_criteria() {
    let sv_path = "templates/sva_protocol_checker.sv";
    let content = fs::read_to_string(sv_path)
        .or_else(|_| fs::read_to_string(format!("D:/reverse engineering data/{}", sv_path)))
        .expect("sva_protocol_checker.sv must be accessible");

    // 1. Parse SVA directives
    let directives = SvaParser::parse_file(&content);
    assert!(directives.len() >= 6, "Expected at least 6 SVA directives in protocol checker");

    let mut engine = SvaEngine::new();
    for d in directives {
        engine.add_directive(d);
    }

    // Scenario A: Clean operation with backpressure and transfer
    // Cycle 0: In reset (rst_n = 0)
    let mut sigs = HashMap::new();
    sigs.insert("clk".to_string(), Logic4Val::SCALAR_1);
    sigs.insert("rst_n".to_string(), Logic4Val::SCALAR_0);
    sigs.insert("valid_in".to_string(), Logic4Val::SCALAR_0);
    sigs.insert("data_in".to_string(), Logic4Val::SCALAR_0);
    sigs.insert("ready_in".to_string(), Logic4Val::SCALAR_0);
    sigs.insert("valid_out".to_string(), Logic4Val::SCALAR_0);
    sigs.insert("data_out".to_string(), Logic4Val::SCALAR_0);
    engine.step_preponed(&sigs);
    let events0 = engine.step_observed("clk", true);
    assert!(events0.iter().any(|e| matches!(e, SvaEvent::Pass { name, .. } if name == "a_reset_quiescent")));

    // Cycle 1: Deassert reset, start transfer under backpressure (valid_in=1, ready_in=0, data_in=32'hA5A5)
    sigs.insert("rst_n".to_string(), Logic4Val::SCALAR_1);
    sigs.insert("valid_in".to_string(), Logic4Val::SCALAR_1);
    sigs.insert("ready_in".to_string(), Logic4Val::SCALAR_0);
    sigs.insert("data_in".to_string(), Logic4Val::SCALAR_1);
    engine.step_preponed(&sigs);
    let _ = engine.step_observed("clk", true);

    // Cycle 2: Hold valid_in=1 and data_in stable, ready_in becomes 1 (handshake occurs)
    sigs.insert("ready_in".to_string(), Logic4Val::SCALAR_1);
    engine.step_preponed(&sigs);
    let events2 = engine.step_observed("clk", true);
    assert!(events2.iter().any(|e| matches!(e, SvaEvent::Pass { name, .. } if name == "a_valid_hold")));
    assert!(events2.iter().any(|e| matches!(e, SvaEvent::Pass { name, .. } if name == "a_data_stable")));
    assert!(events2.iter().any(|e| matches!(e, SvaEvent::CoverHit { name, .. } if name == "c_backpressured_transfer")));

    // Scenario B: Protocol Violation: Drop valid_in while ready_in is still 0!
    // Cycle 3: New transfer valid_in=1, ready_in=0
    sigs.insert("valid_in".to_string(), Logic4Val::SCALAR_1);
    sigs.insert("ready_in".to_string(), Logic4Val::SCALAR_0);
    engine.step_preponed(&sigs);
    let _ = engine.step_observed("clk", true);

    // Cycle 4: Illegally drop valid_in to 0 without ready_in having arrived!
    sigs.insert("valid_in".to_string(), Logic4Val::SCALAR_0);
    engine.step_preponed(&sigs);
    let events4 = engine.step_observed("clk", true);

    // Verify protocol violation caught!
    let violation_caught = events4.iter().any(|e| matches!(e, SvaEvent::Fail { name, .. } if name == "a_valid_hold"));
    assert!(violation_caught, "Expected a_valid_hold assertion failure on illegal valid_in deassertion");

    println!("=== SVA Verification Summary ===");
    println!("{}", engine.generate_summary_report());
}

#[test]
fn test_phase3_sdf_gls_timing_exit_criteria() {
    let sdf_content = r#"
(DELAYFILE
  (SDFVERSION "3.0")
  (DESIGN "top")
  (TIMESCALE 1ps)
  (CELL
    (CELLTYPE "FD1Q")
    (INSTANCE u_dut/u_reg0)
    (DELAY
      (ABSOLUTE
        (IOPATH CP Q (100:150:200) (80:120:160))
        (INTERCONNECT u_mux/Z u_dut/u_reg0/D (50:75:100))
      )
    )
    (TIMINGCHECK
      (SETUPHOLD D (posedge CP) (120:180:240) (50:70:90))
      (WIDTH (posedge CP) (300:400:500))
      (PERIOD (posedge CP) (800:1000:1200))
    )
  )
)
"#;

    let sdf = SdfParser::parse_str(sdf_content).expect("SDF parse should succeed");
    let annotator = SdfAnnotator::new(SdfMode::Typ, "top");
    let annotated = annotator.annotate(&sdf);

    assert_eq!(annotated.interconnects.len(), 1);
    assert_eq!(annotated.iopaths.len(), 1);
    assert_eq!(annotated.timing_checks.len(), 1);

    let mut timing_engine = TimingCheckEngine::new();
    let cell_inst = "top.u_dut.u_reg0";

    // Wire back-annotated timing checks
    for tc in annotated.timing_checks.get(cell_inst).unwrap() {
        match tc {
            scheduler::sdf::ResolvedTimingCheck::SetupHold { clk_port, data_port, setup_limit_ps, hold_limit_ps } => {
                timing_engine.add_timing_check(
                    cell_inst,
                    TimingCheckKind::SetupHold {
                        clk_port: clk_port.clone(),
                        data_port: data_port.clone(),
                        setup_limit_ps: *setup_limit_ps,
                        hold_limit_ps: *hold_limit_ps,
                    },
                    Some("notifier".to_string()),
                    Some("Q".to_string()),
                );
            }
            _ => {}
        }
    }

    // 1. Normal transition: D changes at 500 ps, CP posedge at 1000 ps (delta = 500 ps > 180 ps setup limit)
    timing_engine.set_current_time(500.0);
    timing_engine.record_signal_transition("top.u_dut.u_reg0.D", Logic4Val::SCALAR_1);
    timing_engine.set_current_time(1000.0);
    let viols_normal = timing_engine.record_signal_transition("top.u_dut.u_reg0.CP", Logic4Val::SCALAR_1);
    assert!(viols_normal.is_empty(), "No timing violation under valid margin");
    assert_eq!(timing_engine.get_output_override("top.u_dut.u_reg0.Q"), None);

    // CK negedge at 1500 ps
    timing_engine.set_current_time(1500.0);
    timing_engine.record_signal_transition("top.u_dut.u_reg0.CP", Logic4Val::SCALAR_0);

    // 2. Setup Violation: D changes at 1900 ps, CP posedge at 2000 ps (delta = 100 ps < 180 ps setup limit)
    timing_engine.set_current_time(1900.0);
    timing_engine.record_signal_transition("top.u_dut.u_reg0.D", Logic4Val::SCALAR_0);
    timing_engine.set_current_time(2000.0);
    let viols_setup = timing_engine.record_signal_transition("top.u_dut.u_reg0.CP", Logic4Val::SCALAR_1);

    assert_eq!(viols_setup.len(), 1, "Setup violation must be flagged");
    assert_eq!(viols_setup[0].check_name, "$setuphold (setup)");
    assert_eq!(viols_setup[0].delta_ps, 100.0);

    // 3. Verify Notifier Toggling & Gate-Level Simulation (GLS) X-propagation!
    assert_eq!(
        timing_engine.get_notifier_value("top.u_dut.u_reg0.notifier"),
        Logic4Val::SCALAR_1,
        "Notifier register must toggle"
    );
    assert_eq!(
        timing_engine.get_output_override("top.u_dut.u_reg0.Q"),
        Some(Logic4Val::SCALAR_X),
        "Metastable cell output Q must propagate X to netlist"
    );

    println!("=== GLS Dynamic Timing Violation Summary ===");
    println!("{}", timing_engine.generate_summary_report());
}
