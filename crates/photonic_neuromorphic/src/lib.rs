//! # photonic_neuromorphic: High-Performance Neuromorphic Photonic Computing Engine
//! Provides in-situ Optical Neural Network (ONN) matrix-vector multiplication (MVM),
//! non-volatile optical phase change material (O-PCM) synapses (GST, GSST, Sb2Se3),
//! all-optical nonlinear activations (Saturable absorber, microring bistability),
//! and hardware noise-aware training in pure Rust.

pub mod pcm;
pub mod activation;
pub mod mvm;
pub mod training;

pub use pcm::{PcmMaterial, PcmSynapse};
pub use activation::{ActivationFunctionKind, OpticalActivation};
pub use mvm::{MziCell, ClementsMesh, OpticalTensorCore};
pub use training::{OpticalLayer, OpticalNeuralNetwork};
