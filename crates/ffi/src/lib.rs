//! # ffi: Simulation Verification Interfaces (Pure Rust Native API, DPI-C ABI, and VPI Engine)
//!
//! Layer 5 of the IEEE 1800-2023 Discrete-Event HDL Simulator.
//! - Pure Rust Native Verification Interface (`rust_interface.rs`): Async/await coroutines, zero-copy `NetlistArena` access.
//! - DPI-C Standard ABI (`svdpi.rs`): C-ABI backwards compatibility (`include/svdpi.h`).
//! - VPI Engine & C-ABI (`vpi.rs`): PLI 2.0 object model, graph traversal, and callback scheduler (`include/vpi_user.h`).
//! - Dynamic Library Loader (`loader.rs`): Dynamic linking (`dlopen` / `LoadLibrary`) for `-sv_lib` and external C shared objects.
//! - Panic Firewall (`panic_guard.rs`): Session poisoning and non-destructive panic isolation.

pub mod rust_interface;
pub mod svdpi;
pub mod vpi;
pub mod loader;
pub mod panic_guard;
pub mod fiber_context;
pub mod scemi;

pub use rust_interface::*;
pub use svdpi::*;
pub use vpi::*;
pub use loader::*;
pub use panic_guard::*;
pub use fiber_context::*;
pub use scemi::*;
