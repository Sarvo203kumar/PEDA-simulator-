//! Integration Test: Multi-Clock CDC Coincident Edge Disambiguation
//!
//! Verifies IEEE 1800-2023 § 16.13.1 semantics:
//! Non-overlapping cross-domain assertions (`|=>`) must NOT evaluate on coincident clock edges.

use sva::cdc_engine::{CdcEngine, ClockDomainId, SvaAttempt};

#[test]
fn test_cdc_coincident_edge_suppression() {
    let mut cdc = CdcEngine::new();
    let clk_slow = ClockDomainId(2);

    // Stage an assertion attempt triggered at T = 100 ns
    let attempt = SvaAttempt {
        attempt_id: 1,
        target_domain: clk_slow,
        handoff_timestamp: 100,
        cycle_delay: 1,
        expression_id: 5,
    };
    cdc.handoff_cdc_attempt(attempt);

    // 1. Target clock edge arrives at the EXACT coincident time T = 100 ns
    // Must suppress evaluation!
    let eval_at_100 = cdc.step_clock_domain(clk_slow, 100);
    assert!(
        eval_at_100.is_empty(),
        "IEEE 1800 § 16.13.1 requires suppressing evaluation on coincident clock edge"
    );

    // Post-Observed region commits staged attempts
    cdc.commit_staged_cdc_attempts();

    // 2. Next clock edge arrives at T = 150 ns (subsequent cycle)
    // Must now evaluate!
    let eval_at_150 = cdc.step_clock_domain(clk_slow, 150);
    assert_eq!(
        eval_at_150.len(),
        1,
        "CDC attempt must be evaluated on the subsequent clock tick"
    );
    assert_eq!(eval_at_150[0].attempt_id, 1);
}
