//! Integration Test: Two-Tier Oscillation Guard (`DeltaManager`)
//!
//! Verifies:
//! 1. Tier 1 Active evaluation guard aborts infinite combinational feedback loops.
//! 2. Tier 2 Global delta guard aborts zero-delay sequential cascade loops.
//! 3. Guarantees deterministic termination with `exit_code = 2`.

use scheduler::delta_manager::{DeltaManager, SimulatorFatalError};

#[test]
fn test_tier1_active_evaluation_guard() {
    let max_active = 500;
    let max_delta = 100;
    let mut manager = DeltaManager::new(max_active, max_delta);

    let mut terminated = false;
    for _i in 0..max_active + 10 {
        if let Err(err) = manager.record_active_evaluation(42, 101) {
            match err {
                SimulatorFatalError::OscillationLimitReached {
                    culprit_process,
                    culprit_net,
                    evaluations,
                    exit_code,
                    ..
                } => {
                    assert_eq!(exit_code, 2, "Oscillation guard must enforce EXIT_CODE = 2");
                    assert_eq!(culprit_process, Some(42));
                    assert_eq!(culprit_net, Some(101));
                    assert!(evaluations >= max_active);
                    terminated = true;
                    break;
                }
            }
        }
    }

    assert!(terminated, "Zero-delay active evaluation loop must be caught by Tier 1 guard");
}

#[test]
fn test_tier2_global_delta_guard() {
    let max_active = 100_000;
    let max_delta = 50;
    let mut manager = DeltaManager::new(max_active, max_delta);

    let mut terminated = false;
    for _ in 0..max_delta + 10 {
        if let Err(err) = manager.record_iteration() {
            match err {
                SimulatorFatalError::OscillationLimitReached {
                    delta_iteration,
                    exit_code,
                    ..
                } => {
                    assert_eq!(exit_code, 2, "Delta cycle overflow must enforce EXIT_CODE = 2");
                    assert!(delta_iteration >= max_delta);
                    terminated = true;
                    break;
                }
            }
        }
    }

    assert!(terminated, "Zero-delay cascade delta loop must be caught by Tier 2 guard");
}
