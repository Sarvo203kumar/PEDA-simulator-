//! # eda_solver: Two-Tier Constrained-Random Verification (CRV) Randomization Engine
//!
//! Layer 4 Verification of the IEEE 1800-2023 Discrete-Event HDL Simulator.
//! - Tier 1: Pure Rust BDD & Interval Constraint Propagation (fast uniform sampling in < 1 us)
//! - Tier 2: Analytical SMT & cyclic dependency solver with uniform solution sampling.
//! - Deterministic seed-based PRNG (SplitMix64 + Xoshiro256**).

pub mod prng;
pub mod ast;
pub mod tier1_icp;
pub mod tier2_smt;
pub mod solver;

pub use prng::*;
pub use ast::*;
pub use tier1_icp::*;
pub use tier2_smt::*;
pub use solver::*;
