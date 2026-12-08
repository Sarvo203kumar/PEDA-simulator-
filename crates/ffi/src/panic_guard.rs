//! Panic Firewall & Session Poisoning (`ffi_boundary!`)
//!
//! Intercepts unwinding panics at the `extern "C"` boundary to prevent undefined behavior.
//! On panic:
//! 1. Atomically sets `SIMULATION_SESSION_POISONED = true`
//! 2. Emits diagnostic error log
//! 3. Terminates process with `EXIT_CODE = 3`.

use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicBool, Ordering};

pub const FFI_PANIC_EXIT_CODE: i32 = 3;

pub static SIMULATION_SESSION_POISONED: AtomicBool = AtomicBool::new(false);

#[inline]
pub fn is_session_poisoned() -> bool {
    SIMULATION_SESSION_POISONED.load(Ordering::SeqCst)
}

#[inline]
pub fn reset_poison_flag() {
    SIMULATION_SESSION_POISONED.store(false, Ordering::SeqCst);
}

/// Executes a closure inside a protected boundary.
/// In production, unwinds flag session poisoning and abort with EXIT_CODE = 3.
/// For testing, returns Err(exit_code) if abort is bypassed.
pub fn execute_guarded<F, R>(f: F, abort_on_panic: bool) -> Result<R, i32>
where
    F: FnOnce() -> R,
{
    match catch_unwind(AssertUnwindSafe(f)) {
        Ok(res) => Ok(res),
        Err(err) => {
            SIMULATION_SESSION_POISONED.store(true, Ordering::SeqCst);
            eprintln!(
                "FATAL [EXIT {}]: Panic firewall caught internal exception at FFI boundary! {:?}",
                FFI_PANIC_EXIT_CODE, err
            );
            if abort_on_panic {
                std::process::exit(FFI_PANIC_EXIT_CODE);
            } else {
                Err(FFI_PANIC_EXIT_CODE)
            }
        }
    }
}

#[macro_export]
macro_rules! ffi_boundary {
    ($body:expr) => {
        $crate::panic_guard::execute_guarded(|| $body, true).unwrap_or_else(|code| {
            std::process::exit(code);
        })
    };
}
