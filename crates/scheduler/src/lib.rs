//! # scheduler: 17-Region Stratified Scheduler & Delta Engine
//!
//! Layer 2 of the IEEE 1800-2023 Discrete-Event HDL Simulator.
//! Implements the 17-region stratified simulation cycle, two-tier oscillation protection
//! terminating with exit code 2, 64-bit hierarchical timing wheel, adaptive PDES concurrency,
//! IEEE 1497 SDF v3.0 back-annotation, and IEEE 1800 § 31 dynamic timing checks.

pub mod delta_manager;
pub mod timing_wheel;
pub mod stratified_scheduler;
pub mod parallel_engine;
pub mod sdf;
pub mod timing_checks;
pub mod mixed_kernel;

pub use delta_manager::*;
pub use timing_wheel::*;
pub use stratified_scheduler::*;
pub use parallel_engine::*;
pub use sdf::*;
pub use timing_checks::*;
pub use mixed_kernel::*;
