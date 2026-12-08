#![cfg_attr(feature = "portable_simd", feature(portable_simd))]
//! # sim_core: 4-State SIMD Logic Engine, Drive Strengths, and Netlist Memory
//!
//! Layer 3 Core of the IEEE 1800-2023 Discrete-Event HDL Simulator.
//! Implements packed dual-rail bitplanes, constant-time reductions, 8-level drive strengths,
//! staged netlist evaluation, and generational memory safety.

pub mod logic4;
pub mod wide_logic4;
pub mod logic9;
pub mod cross_logic_bridge;
pub mod crypto_hash;
pub mod reductions;
pub mod drive_strength;
pub mod netlist_engine;
pub mod netlist_arena;
pub mod vector_batch;

pub use logic4::*;
pub use wide_logic4::*;
pub use logic9::*;
pub use cross_logic_bridge::*;
pub use crypto_hash::*;
pub use reductions::*;
pub use drive_strength::*;
pub use netlist_engine::*;
pub use netlist_arena::*;
pub use vector_batch::*;
