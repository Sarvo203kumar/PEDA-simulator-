//! # ultra_sim
//!
//! Unified High-Efficiency IEEE 1800-2023 Procedural Simulation Kernel & Cryptographic Evidence Engine.
//! Combines `frontend::procedural`, `scheduler` (Rayon PDES + 1024-slot O(1) calendar wheel +
//! 17-region stratified state machine), `sim_core` (SoA vectorized 4-state bitplanes + SHA-256),
//! `sva`, `coverage`, `ffi`, and `eda_solver` into one cohesive high-speed execution core.

pub mod benchmark;
pub mod evidence;
pub mod executor;

pub use benchmark::{UltraBenchmarkReport, UltraBenchmarkSuite};
pub use evidence::{
    ArtifactDigestRecord, SubsystemProofSummary, UltraEvidenceReport, UltraEvidenceSuite,
};
pub use executor::{SaifNetStats, UltraSimEngine, UltraSimSummary};
