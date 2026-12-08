//! # diff_photonic_circuit
//!
//! Differentiable photonic circuit simulation engine.
//! Provides frequency-domain Schur complement reduction, hand-written reverse-mode
//! adjoint sensitivities (VJP) via Tellegen reciprocity, and time-domain baseband ODE solvers (SVEA).

pub mod circuit;
pub mod schur;
pub mod time_domain;
pub mod adjoint;

pub use circuit::{CircuitNetlist, ComponentInstance, Connection, ExternalPort};
pub use schur::CompiledCircuit;
pub use time_domain::{
    InputPulse, KerrBistabilityResult, KerrCavityODE, OpticalCavityODE, TimeDomainResult,
};
pub use adjoint::ForwardState;
