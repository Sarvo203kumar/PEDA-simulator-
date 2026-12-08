use scheduler::sdf::{SdfAnnotator, SdfMode, SdfParser};
use scheduler::timing_checks::{TimingCheckEngine, TimingCheckKind};
use sim_core::logic4::Logic4Val;

#[test]
fn test_sdf_parser_and_back_annotation() {
    let sdf_source = r#"
(DELAYFILE
  (SDFVERSION "3.0")
  (DESIGN "top")
  (DATE "2026-11-20")
  (VENDOR "Cadence / Synopsys Parity Test")
  (PROGRAM "vsim_native")
  (VERSION "0.1.0")
  (DIVIDER /)
  (VOLTAGE 1.0:1.0:1.0)
  (PROCESS "typical")
  (TEMPERATURE 25.0:25.0:25.0)
  (TIMESCALE 1ps)

  (CELL
    (CELLTYPE "DFF_X1")
    (INSTANCE u_core/u_dff_0)
    (DELAY
      (ABSOLUTE
        (IOPATH CK Q (120:150:180) (100:130:160))
        (PORT D (40:50:60))
        (INTERCONNECT u_inv/Y u_core/u_dff_0/D (80:100:120))
      )
    )
    (TIMINGCHECK
      (SETUPHOLD D (posedge CK) (150:200:250) (80:100:120))
      (WIDTH (posedge CK) (400:500:600))
      (PERIOD (posedge CK) (900:1000:1100))
      (RECREM (negedge RN) (posedge CK) (120:150:180) (60:80:100))
    )
  )

  (CELL
    (CELLTYPE "INV_X1")
    (INSTANCE u_inv)
    (DELAY
      (ABSOLUTE
        (IOPATH A Y (30:45:60) (25:35:50))
      )
    )
  )
)
"#;

    let sdf = SdfParser::parse_str(sdf_source).expect("Failed to parse standard SDF 3.0");
    assert_eq!(sdf.sdf_version, "3.0");
    assert_eq!(sdf.design, "top");
    assert_eq!(sdf.divider, '/');
    assert_eq!(sdf.timescale_factor_ps, 1.0);
    assert_eq!(sdf.cells.len(), 2);

    // Annotate with SdfMode::Typ and scope prefix "top"
    let annotator_typ = SdfAnnotator::new(SdfMode::Typ, "top");
    let db_typ = annotator_typ.annotate(&sdf);

    // Check IOPATH in DFF_X1: (rise=150, fall=130)
    let dff_iopath = db_typ
        .iopaths
        .get(&("top.u_core.u_dff_0".to_string(), "CK".to_string(), "Q".to_string()))
        .expect("DFF CK->Q IOPATH must be annotated");
    assert_eq!(*dff_iopath, (150.0, 130.0));

    // Check INTERCONNECT: top.u_inv.Y -> top.u_core.u_dff_0.D = 100.0 ps
    let ic_delay = db_typ
        .interconnects
        .get(&("top.u_inv.Y".to_string(), "top.u_core.u_dff_0.D".to_string()))
        .expect("Interconnect delay must be annotated");
    assert_eq!(*ic_delay, 100.0);

    // Check Timing checks on top.u_core.u_dff_0
    let checks = db_typ
        .timing_checks
        .get("top.u_core.u_dff_0")
        .expect("Timing checks must be bound to top.u_core.u_dff_0");
    assert_eq!(checks.len(), 4);

    // Annotate with SdfMode::Max
    let annotator_max = SdfAnnotator::new(SdfMode::Max, "top");
    let db_max = annotator_max.annotate(&sdf);
    let dff_iopath_max = db_max
        .iopaths
        .get(&("top.u_core.u_dff_0".to_string(), "CK".to_string(), "Q".to_string()))
        .unwrap();
    assert_eq!(*dff_iopath_max, (180.0, 160.0));
}

#[test]
fn test_dynamic_timing_checks_and_gls_x_propagation() {
    let mut engine = TimingCheckEngine::new();
    let inst = "top.u_dff";

    // Register $setup (limit: 200 ps), notifier: "notifier_reg", corrupt output: "Q"
    engine.add_timing_check(
        inst,
        TimingCheckKind::Setup {
            data_port: "D".to_string(),
            clk_port: "CK".to_string(),
            limit_ps: 200.0,
        },
        Some("notifier_reg".to_string()),
        Some("Q".to_string()),
    );

    // Register $hold (limit: 100 ps), notifier: "notifier_reg", corrupt output: "Q"
    engine.add_timing_check(
        inst,
        TimingCheckKind::Hold {
            clk_port: "CK".to_string(),
            data_port: "D".to_string(),
            limit_ps: 100.0,
        },
        Some("notifier_reg".to_string()),
        Some("Q".to_string()),
    );

    // Register $width (high pulse minimum: 400 ps)
    engine.add_timing_check(
        inst,
        TimingCheckKind::Width {
            port: "CK".to_string(),
            is_high_pulse: true,
            limit_ps: 400.0,
        },
        None,
        None,
    );

    // Register $period (minimum: 1000 ps)
    engine.add_timing_check(
        inst,
        TimingCheckKind::Period {
            port: "CK".to_string(),
            limit_ps: 1000.0,
        },
        None,
        None,
    );

    // 1. Initial State: D=0, CK=0 at 0 ps
    engine.set_current_time(0.0);
    engine.record_signal_transition("top.u_dff.D", Logic4Val::SCALAR_0);
    engine.record_signal_transition("top.u_dff.CK", Logic4Val::SCALAR_0);
    assert_eq!(engine.get_notifier_value("top.u_dff.notifier_reg"), Logic4Val::SCALAR_0);
    assert_eq!(engine.get_output_override("top.u_dff.Q"), None);

    // 2. Normal Timing Cycle:
    // D transitions to 1 at 700 ps
    engine.set_current_time(700.0);
    let viols1 = engine.record_signal_transition("top.u_dff.D", Logic4Val::SCALAR_1);
    assert!(viols1.is_empty());

    // CK posedge at 1000 ps (delta = 300 ps > 200 ps setup limit)
    engine.set_current_time(1000.0);
    let viols2 = engine.record_signal_transition("top.u_dff.CK", Logic4Val::SCALAR_1);
    assert!(viols2.is_empty(), "Normal setup should not trigger violation");
    assert_eq!(engine.get_output_override("top.u_dff.Q"), None);

    // CK negedge at 1500 ps (high pulse width = 500 ps > 400 ps limit)
    engine.set_current_time(1500.0);
    let viols3 = engine.record_signal_transition("top.u_dff.CK", Logic4Val::SCALAR_0);
    assert!(viols3.is_empty());

    // 3. Setup Violation Scenario:
    // D transitions to 0 at 1950 ps
    engine.set_current_time(1950.0);
    engine.record_signal_transition("top.u_dff.D", Logic4Val::SCALAR_0);

    // CK posedge at 2000 ps (delta = 50 ps < 200 ps setup limit -> VIOLATION!)
    engine.set_current_time(2000.0);
    let viols4 = engine.record_signal_transition("top.u_dff.CK", Logic4Val::SCALAR_1);
    assert_eq!(viols4.len(), 1, "Should catch $setup violation");
    assert_eq!(viols4[0].check_name, "$setup");
    assert_eq!(viols4[0].delta_ps, 50.0);
    println!("Caught Violation:\n{}", viols4[0].message);

    // Verify Notifier Toggled and Output Q is corrupted to X!
    assert_eq!(
        engine.get_notifier_value("top.u_dff.notifier_reg"),
        Logic4Val::SCALAR_1,
        "Notifier register must toggle on violation"
    );
    assert_eq!(
        engine.get_output_override("top.u_dff.Q"),
        Some(Logic4Val::SCALAR_X),
        "Output Q must be overridden to X on timing violation for GLS"
    );

    // 4. Hold Violation Scenario:
    // D transitions to 1 at 2050 ps (delta = 50 ps after 2000 ps clock posedge < 100 ps hold limit -> VIOLATION!)
    engine.set_current_time(2050.0);
    let viols5 = engine.record_signal_transition("top.u_dff.D", Logic4Val::SCALAR_1);
    assert_eq!(viols5.len(), 1, "Should catch $hold violation");
    assert_eq!(viols5[0].check_name, "$hold");
    assert_eq!(viols5[0].delta_ps, 50.0);

    // 5. Pulse Width Violation Scenario:
    // CK falls at 2200 ps (duration = 2200 - 2000 = 200 ps < 400 ps min limit -> VIOLATION!)
    engine.set_current_time(2200.0);
    let viols6 = engine.record_signal_transition("top.u_dff.CK", Logic4Val::SCALAR_0);
    assert_eq!(viols6.len(), 1, "Should catch $width violation");
    assert_eq!(viols6[0].check_name, "$width");
    assert_eq!(viols6[0].delta_ps, 200.0);

    // 6. Period Violation Scenario:
    // CK posedge at 2700 ps (period = 2700 - 2000 = 700 ps < 1000 ps min limit -> VIOLATION!)
    engine.set_current_time(2700.0);
    let viols7 = engine.record_signal_transition("top.u_dff.CK", Logic4Val::SCALAR_1);
    assert!(viols7.iter().any(|v| v.check_name == "$period"));

    let summary = engine.generate_summary_report();
    println!("{}", summary);
}
