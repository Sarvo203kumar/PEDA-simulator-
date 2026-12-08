//! # uvm: Universal Verification Methodology (UVM) 1.2 OOP Runtime
//!
//! Layer 5 Verification of the IEEE 1800-2023 Discrete-Event HDL Simulator.
//! Implements a generational component arena (`SlotMap`), generational heap for dynamic
//! class instances (`SvClassHeap`), virtual method tables (`VTable`), multi-tier dynamic `$cast`
//! inheritance reflection, constrained-random `randomize()`, and hierarchical `uvm_config_db`.

pub mod component_arena;
pub mod phase_context;
pub mod config_db;
pub mod sv_cast;
pub mod oop_heap;
pub mod vtable;
pub mod sv_object;
pub mod reflection;
pub mod uvm_report;
pub mod tlm;
pub mod factory;
pub mod component;
pub mod phase_runner;

pub use component_arena::*;
pub use phase_context::*;
pub use config_db::*;
pub use sv_cast::*;
pub use oop_heap::*;
pub use vtable::*;
pub use sv_object::*;
pub use uvm_report::*;
pub use tlm::*;
pub use factory::*;
pub use component::*;
pub use phase_runner::*;
