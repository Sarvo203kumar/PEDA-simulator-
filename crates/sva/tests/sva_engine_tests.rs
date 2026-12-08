use std::collections::HashMap;
use sim_core::logic4::Logic4Val;
use sva::{
    SvaDirective, SvaEngine, SvaExpr, SvaParser, SvaProperty, SvaSequence,
};

#[test]
fn test_sva_sampling_builtins() {
    let mut engine = SvaEngine::new();

    // Cycle 0: clk = 0, sig = 0
    let mut sigs = HashMap::new();
    sigs.insert("clk".to_string(), Logic4Val::SCALAR_0);
    sigs.insert("data".to_string(), Logic4Val::SCALAR_0);
    sigs.insert("valid".to_string(), Logic4Val::SCALAR_0);
    sigs.insert("bus_x".to_string(), Logic4Val::SCALAR_X);
    engine.step_preponed(&sigs);

    assert_eq!(engine.sampled_db().get_sampled("data"), Logic4Val::SCALAR_0);
    assert!(!engine.sampled_db().rose("data"));
    assert!(!engine.sampled_db().fell("data"));
    assert!(engine.sampled_db().is_unknown("bus_x"));
    assert!(!engine.sampled_db().is_unknown("data"));

    // Cycle 1: data rises to 1, valid stays 0
    sigs.insert("data".to_string(), Logic4Val::SCALAR_1);
    engine.step_preponed(&sigs);

    assert_eq!(engine.sampled_db().get_sampled("data"), Logic4Val::SCALAR_1);
    assert!(engine.sampled_db().rose("data"));
    assert!(!engine.sampled_db().fell("data"));
    assert!(!engine.sampled_db().stable("data"));
    assert!(engine.sampled_db().stable("valid"));
    assert_eq!(engine.sampled_db().past("data", 1), Logic4Val::SCALAR_0);

    // Cycle 2: data stays 1, valid rises to 1
    sigs.insert("valid".to_string(), Logic4Val::SCALAR_1);
    engine.step_preponed(&sigs);

    assert!(engine.sampled_db().stable("data"));
    assert!(engine.sampled_db().rose("valid"));
    assert_eq!(engine.sampled_db().past("data", 2), Logic4Val::SCALAR_0);

    // Cycle 3: data drops to 0
    sigs.insert("data".to_string(), Logic4Val::SCALAR_0);
    engine.step_preponed(&sigs);

    assert!(engine.sampled_db().fell("data"));
    assert!(!engine.sampled_db().rose("data"));
}

#[test]
fn test_sva_temporal_sequence_and_implication() {
    let mut engine = SvaEngine::new();

    // Define property: @(posedge clk) req |=> ack ##[1:2] done
    let prop = SvaProperty::NonOverlappingImplication {
        antecedent: SvaSequence::Expr(SvaExpr::Signal("req".to_string())),
        consequent: Box::new(SvaProperty::Seq(SvaSequence::Concat {
            left: Box::new(SvaSequence::Expr(SvaExpr::Signal("ack".to_string()))),
            delay_min: 1,
            delay_max: Some(2),
            right: Box::new(SvaSequence::Expr(SvaExpr::Signal("done".to_string()))),
        })),
    };

    engine.add_directive(SvaDirective::new_assert(
        "a_handshake",
        "clk",
        true,
        prop,
        Some("Handshake protocol violation".to_string()),
    ));

    // Cycle 0: req=0 -> Vacuous pass
    let mut sigs = HashMap::new();
    sigs.insert("clk".to_string(), Logic4Val::SCALAR_1);
    sigs.insert("req".to_string(), Logic4Val::SCALAR_0);
    sigs.insert("ack".to_string(), Logic4Val::SCALAR_0);
    sigs.insert("done".to_string(), Logic4Val::SCALAR_0);
    engine.step_preponed(&sigs);

    let events0 = engine.step_observed("clk", true);
    assert_eq!(events0.len(), 1);
    assert!(matches!(events0[0], sva::SvaEvent::VacuousPass { .. }));

    // Cycle 1: req=1 -> Antecedent matches! Consequent begins next cycle (|=>)
    sigs.insert("req".to_string(), Logic4Val::SCALAR_1);
    engine.step_preponed(&sigs);
    let events1 = engine.step_observed("clk", true);
    // Attempt 2 starts; evaluating
    assert!(events1.is_empty());

    // Cycle 2: req=0, ack=1 -> Consequent matches first stage (ack)!
    sigs.insert("req".to_string(), Logic4Val::SCALAR_0);
    sigs.insert("ack".to_string(), Logic4Val::SCALAR_1);
    sigs.insert("done".to_string(), Logic4Val::SCALAR_0);
    engine.step_preponed(&sigs);
    let _events2 = engine.step_observed("clk", true);

    // Cycle 3: ack=0, done=1 -> Consequent matches second stage (done with delay 1)!
    sigs.insert("ack".to_string(), Logic4Val::SCALAR_0);
    sigs.insert("done".to_string(), Logic4Val::SCALAR_1);
    engine.step_preponed(&sigs);
    let events3 = engine.step_observed("clk", true);

    // Verify assertion passed!
    let pass_found = events3.iter().any(|e| matches!(e, sva::SvaEvent::Pass { .. }));
    assert!(pass_found, "Expected assertion pass event at cycle 3");
}

#[test]
fn test_sva_parse_and_evaluate_protocol_checker() {
    let sv_content = std::fs::read_to_string("templates/sva_protocol_checker.sv")
        .or_else(|_| std::fs::read_to_string("D:/reverse engineering data/templates/sva_protocol_checker.sv"))
        .expect("sva_protocol_checker.sv must exist");

    let directives = SvaParser::parse_file(&sv_content);
    assert!(!directives.is_empty(), "Parsed directives should not be empty");
    println!("Parsed {} SVA directives from protocol checker:", directives.len());
    for d in &directives {
        println!("  - [{:?}] {} (clk: {}): {:?}", d.kind, d.name, d.clock_signal, d.property);
    }

    // Must find our key assertions and coverages
    let has_reset = directives.iter().any(|d| d.name == "a_reset_quiescent");
    let has_valid_hold = directives.iter().any(|d| d.name == "a_valid_hold");
    let has_data_stable = directives.iter().any(|d| d.name == "a_data_stable");
    let has_no_unknown = directives.iter().any(|d| d.name == "a_no_unknown");
    let has_cover = directives.iter().any(|d| d.kind == sva::SvaDirectiveKind::Cover);

    assert!(has_reset, "Should parse a_reset_quiescent");
    assert!(has_valid_hold, "Should parse a_valid_hold");
    assert!(has_data_stable, "Should parse a_data_stable");
    assert!(has_no_unknown, "Should parse a_no_unknown");
    assert!(has_cover, "Should parse cover properties");

    // Initialize engine with all parsed directives
    let mut engine = SvaEngine::new();
    for d in directives {
        engine.add_directive(d);
    }

    // Step 0: In reset (rst_n = 0), valid_out = 0 -> a_reset_quiescent passes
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
    assert!(events0.iter().any(|e| matches!(e, sva::SvaEvent::Pass { name, .. } if name == "a_reset_quiescent")));

    // Step 1: Release reset (rst_n = 1), valid_in = 1, ready_in = 0 (backpressure)
    sigs.insert("rst_n".to_string(), Logic4Val::SCALAR_1);
    sigs.insert("valid_in".to_string(), Logic4Val::SCALAR_1);
    sigs.insert("data_in".to_string(), Logic4Val::SCALAR_1);
    sigs.insert("ready_in".to_string(), Logic4Val::SCALAR_0);
    engine.step_preponed(&sigs);
    let events1 = engine.step_observed("clk", true);
    println!("Events at Step 1 (count={}):", events1.len());
    for e in &events1 {
        println!("  Step 1: {:?}", e);
    }

    // Step 2: Under backpressure, valid_in MUST stay 1 and data_in MUST stay stable
    sigs.insert("valid_in".to_string(), Logic4Val::SCALAR_1);
    sigs.insert("data_in".to_string(), Logic4Val::SCALAR_1);
    sigs.insert("ready_in".to_string(), Logic4Val::SCALAR_1); // handshake completing!
    engine.step_preponed(&sigs);
    let events2 = engine.step_observed("clk", true);
    println!("Events at Step 2 (count={}):", events2.len());
    for e in &events2 {
        println!("  Step 2: {:?}", e);
    }

    // Verify valid_hold passed
    assert!(events2.iter().any(|e| matches!(e, sva::SvaEvent::Pass { name, .. } if name == "a_valid_hold")));

    let summary = engine.generate_summary_report();
    println!("{}", summary);
}
