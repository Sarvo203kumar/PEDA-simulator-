//! Integration Test: FFI Panic Firewall & Session Poisoning
//!
//! Verifies:
//! 1. Panics inside Rust code during FFI calls are caught via `catch_unwind`.
//! 2. `SIMULATION_SESSION_POISONED` atomic flag is set to `true`.
//! 3. Standard exit code 3 is returned.

use ffi::panic_guard::{execute_guarded, is_session_poisoned, reset_poison_flag, FFI_PANIC_EXIT_CODE};

#[test]
fn test_ffi_panic_interception_and_session_poisoning() {
    reset_poison_flag();
    assert!(!is_session_poisoned(), "Session flag should initially be unpoisoned");

    let result = execute_guarded(
        || {
            // Simulate an unexpected internal panic inside a DPI-C export
            panic!("Simulated internal simulator panic inside DPI-C callback");
        },
        false, // bypass process::exit for test execution
    );

    assert_eq!(
        result,
        Err(FFI_PANIC_EXIT_CODE),
        "FFI boundary must return exit code 3 upon catching panic"
    );
    assert!(
        is_session_poisoned(),
        "SIMULATION_SESSION_POISONED flag must be set to true"
    );
}
