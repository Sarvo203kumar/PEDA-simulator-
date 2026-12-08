//! # electro_photonic_bridge
//!
//! Connects the three core engineering islands into a single closed-loop system:
//! 1. **HDL Simulator (`sim_core`, `scheduler`, `frontend`)**: 4-state `Logic4Val` DAC registers & detector inputs
//! 2. **Photonic Quantum Stack (`diff_photonic_*`)**: Thermo-optic phase shifters, Schur S-matrix, adjoint VJP optimization, and multi-photon Fock states
//! 3. **Physical VLSI/PDK (`diff_photonic_pdk`, `layout_sim`)**: Foundry GDSII synthesis and DRC verification

pub mod bridge;
pub mod closed_loop_opt;
pub mod coupling;
pub mod multiphysics;
pub mod research_tracks;
pub mod rtl_runtime;
pub mod signal_registry;
pub mod signoff_suite;
pub mod trace;

pub use bridge::{CoSimStepOutput, ElectroPhotonicBridge, PhotonicSnapshot};
pub use closed_loop_opt::{
    parse_unitary_json, ClosedLoopConfig, ClosedLoopOptimizationReport, ClosedLoopVerifier,
    MultiModeClosedLoopConfig, MultiModeClosedLoopReport, TargetUnitaryPreset,
};
pub use coupling::{CouplingMode, TemporalCoupler};
pub use multiphysics::{
    PhysicalMultiphysicsConfig, PhysicalMultiphysicsEngine, PhysicalMultiphysicsReport,
};
pub use research_tracks::{
    Advanced3DicTransportReport, CryoSuperconductingReport, FfiDpiBridgeReport,
    FormalSmtSynthesisReport, LithoToUnitaryReport, NisqQemVibronicReport, ResearchEngine,
    ResearchSuiteReport, UltraProcSimReport, UvmPhotonicDacReport,
};
pub use rtl_runtime::RtlCoSimDriver;
pub use signal_registry::{
    ConversionModel, CrossDomainSignalRegistry, SignalBinding,
};
pub use signoff_suite::{
    CpoLinkSignoffSummary, FaultTolerantQecSummary, NeuromorphicOnnSummary, UnifiedSignoffEngine,
    UnifiedSignoffReport,
};
pub use trace::{CoSimTraceRecorder, CoSimTraceSample, Logic4Sample};
