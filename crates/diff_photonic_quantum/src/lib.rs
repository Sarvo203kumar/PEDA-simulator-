//! # diff_photonic_quantum
//!
//! Quantum Photonic Bridge mapping circuit-level S-parameters to photon-level quantum state evolution:
//! Halmos-Stinespring unitary dilation U(2M), Hong-Ou-Mandel (HOM) two-photon interference,
//! SNSPD/PNRD POVM detector models, Clements multiport unitary synthesis,
//! on-chip nonlinear quantum light sources (SFWM/SPDC JSA & Schmidt decomposition),
//! Continuous-Variable (CV) symplectic Gaussian state mechanics,
//! Hafnian and Torontonian Gaussian Boson Sampling (GBS), and Wigner non-Gaussian distributions.

pub mod boson_sampling;
pub mod clements;
pub mod detector;
pub mod dilation;
pub mod fock_state;
pub mod gaussian;
pub mod hafnian;
pub mod hom;
pub mod sources;
pub mod stochastic;
pub mod wigner;

pub use boson_sampling::{compute_permanent, compute_permanent_real, BosonSampler};
pub use clements::{ClementsMesh, MziCell};
pub use detector::{PnrdDetector, SnspdDetector};
pub use dilation::UnitaryDilation;
pub use fock_state::FockStateVector;
pub use gaussian::GaussianState;
pub use hafnian::{
    compute_hafnian, compute_hafnian_real, compute_loop_hafnian, GaussianBosonSampler,
};
pub use hom::{HomResult, HongOuMandelEngine};
pub use sources::{JointSpectralAmplitude, SfwmRingSource, SpdcWaveguideSource};
pub use stochastic::{DeterministicRng, OrnsteinUhlenbeckNoise};
pub use wigner::{HeraldedWignerResult, WignerEvaluator, WignerGrid2D};
