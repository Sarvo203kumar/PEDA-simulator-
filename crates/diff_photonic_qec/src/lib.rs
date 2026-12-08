//! # diff_photonic_qec: Fault-Tolerant Optical Quantum Error Correction Engine
//! Implements GKP continuous-variable quMode stabilizers, 3D Raussendorf-Harrington-Gottesman (RHG)
//! topological cluster states, Blossom MWPM & Union-Find syndrome decoders, and magic state distillation.

pub mod gkp;
pub mod rhg;
pub mod decoder;
pub mod distillation;

pub use gkp::{GkpLogicalState, GkpQuMode};
pub use rhg::{LatticeCoord, PauliError, RhgLattice};
pub use decoder::{DecoderResult, BlossomMwpmDecoder, UnionFindDecoder};
pub use distillation::MagicStateFactory;
