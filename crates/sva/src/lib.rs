//! # sva: SystemVerilog Assertions (SVA) Engine & CDC Disambiguation
//!
//! Layer 4 Verification of the IEEE 1800-2023 Discrete-Event HDL Simulator.
//! Implements Observed region temporal NFA automata, Preponed input latching,
//! vacuous pass truncation (§ 16.14.8), multi-clock CDC coincident edge staging (§ 16.13.1),
//! and full parser for SystemVerilog assertion and coverage directives.

pub mod ast;
pub mod sampling;
pub mod temporal_automata;
pub mod vacuous_eval;
pub mod cdc_engine;
pub mod parser;
pub mod engine;

pub use ast::*;
pub use sampling::*;
pub use temporal_automata::*;
pub use vacuous_eval::*;
pub use cdc_engine::*;
pub use parser::*;
pub use engine::*;
