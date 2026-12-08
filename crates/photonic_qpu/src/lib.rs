//! Native Rust Photonic Quantum Computing Simulator (photonic_qpu).
//! A discrete-variable and continuous-variable linear optical quantum processing unit (QPU) simulator,
//! quantum gate library, hardware calibration compiler, silicon photonic DRC checker,
//! FPGA TDC coincidence correlator, and GDSII mask synthesizer.

pub mod complex;
pub mod fock;
pub mod matrix;
pub mod gates;
pub mod circuit;
pub mod simulator;
pub mod hardware;
pub mod gds;
pub mod interactive;

// Phase 2 Modules
pub mod drc;
pub mod continuous_variable;
pub mod tdc;

// Phase 3 Modules
pub mod gbs;
pub mod mbqc;
pub mod noise;

// Phase 4 Modules
pub mod qec;
pub mod vqe;
pub mod feedforward;

// Phase 5 Modules
pub mod clements;
pub mod qkd;
pub mod cavity_qed;

// Phase 6 Modules
pub mod rhg_lattice;
pub mod qnn;
pub mod thermal_decoupling;

// Phase 7 Modules
pub mod gkp;
pub mod tomography;
pub mod qrng;

// Phase 8 Modules
pub mod bqc;
pub mod solovay_kitaev;
pub mod snspd;

// Phase 9 Modules
pub mod multi_chip_interconnect;
pub mod qaoa;
pub mod foundry_process_pdk;

// Phase 10 Modules
pub mod lattice_surgery;
pub mod qpe;
pub mod eom_traveling_wave;

// Phase 11 Modules
pub mod time_bin_multiplexer;
pub mod gbs_vibronic;
pub mod wdm_frequency_comb;

// Phase 12 Modules
pub mod magic_state_distillation;
pub mod quantum_walk;
pub mod cryo_cmos_driver;

// Phase 13 Modules
pub mod quantum_memory;
pub mod quantum_repeater;
pub mod qudit;

// Phase 14 Modules
pub mod qml_kernel;
pub mod variational_classifier;
pub mod quantum_generative;

// Phase 15 Modules
pub mod quantum_error_mitigation;
pub mod entanglement_witness;
pub mod wavefront_shaping;

// Phase 16 Modules
pub mod topological_anyons;
pub mod optomechanics;
pub mod streaming_telemetry;

pub use complex::Complex;
pub use fock::FockState;
pub use matrix::UnitaryMatrix;
pub use gates::PhotonicGate;
pub use circuit::PhotonicCircuit;
pub use simulator::QuantumSimulator;
pub use hardware::HardwareCompiler;
pub use gds::compile_circuit_to_gds;
pub use drc::{PhotonicDrcEngine, DrcReport};
pub use continuous_variable::GaussianState;
pub use tdc::{HardwareTdcEmulator, CorrelationHistogram};

// Phase 3 Exports
pub use gbs::{HafnianEngine, GaussianBosonSampler};
pub use mbqc::{ClusterStateGraph, OpticalFusionEngine, Type2FusionResult};
pub use noise::DensityMatrix;

// Phase 4 Exports
pub use qec::{DualRailQubit, ErasureSyndrome, PhotonicErasureCode};
pub use vqe::{MolecularHamiltonian, PhotonicVqeEngine, VqeResult};
pub use feedforward::{OpticalDelayLine, ElectronicControlBudget, ActiveFeedForwardEngine, FeedForwardTimingReport};

// Phase 5 Exports
pub use clements::{ClementsMesh, MziMeshElement};
pub use qkd::{QkdBasis, QkdReport, QkdSimulator};
pub use cavity_qed::{CavityQedEngine, CavityQedParameters, CavityQedReport};

// Phase 6 Exports
pub use rhg_lattice::{RhgLattice, RhgCoord, FaceOrientation, QubitState};
pub use qnn::{PhotonicNeuralNetwork, PhotonicLinearLayer, PhotonicActivation, QnnHardwareMetrics};
pub use thermal_decoupling::{ThermalCrossTalkModel, ThermalPidController};

// Phase 7 Exports
pub use gkp::{GkpState, GkpBasisState, GkpCorrectionResult};
pub use tomography::{DensityMatrix2x2, TomographyCounts, TomographyEngine};
pub use qrng::{QrngEngine, NistTestReport};

// Phase 8 Exports
pub use bqc::{BqcEngine, BlindQubitPreparation, BqcVerificationReport};
pub use solovay_kitaev::{SolovayKitaevCompiler, SkGate, SkSequence};
pub use snspd::{SnspdEngine, SnspdParameters, SnspdPulseReport, SnspdClickEvent};

// Phase 9 Exports
pub use multi_chip_interconnect::{CouplerType, OpticalFiberLink, InterconnectLossBudget, MultiChipInterconnect, DistributedEntanglementResult, TeleportationResult};
pub use qaoa::{Graph, PhotonicQaoaAnsatz, QaoaStepInfo, QaoaOptimizationTrace};
pub use foundry_process_pdk::{PdkWaveguideConfig, PvtCorner, DirectionalCouplerPdkModel, PhotonicFoundrySimulator, WaferYieldReport, DieSimulationResult};

// Phase 10 Exports
pub use lattice_surgery::{BoundaryType, LogicalQubitState, PlanarCodePatch, LatticeSurgeryParityResult, LatticeSurgeryCoordinator, LogicalCnotReport};
pub use qpe::{QpeEngine, QpeResult};
pub use eom_traveling_wave::{TflnModulatorConfig, InFlightPhaseResult, EomPhysicsReport};

// Phase 11 Exports
pub use time_bin_multiplexer::{FiberDelaySpool, TemporalPhotonPulse, DemuxSynchronizedArrival, TimeBinDemultiplexer};
pub use gbs_vibronic::{MolecularVibrationalProfile, VibronicTransitionPeak, VibronicSpectrumReport, DenseSubgraphResult, GbsVibronicEngine};
pub use wdm_frequency_comb::{MicroRingConfig, WdmChannel, WdmFilterBank};

// Phase 12 Exports
pub use magic_state_distillation::{MagicState, DistillationResult, MagicGateTeleportationResult, MagicStateDistillationFactory};
pub use quantum_walk::{QuantumRandomWalk1D, SshTopologicalLattice};
pub use cryo_cmos_driver::{CryoTransistorModel, CryoCmosAsicConfig, CryoThermalBudgetReport};

// Phase 13 Exports
pub use quantum_memory::{QuantumMemoryMaterial, MemoryCycleReport, QuantumMemoryEngine};
pub use quantum_repeater::{RepeaterNodeConfig, QuantumRepeaterReport, QuantumRepeaterEngine};
pub use qudit::{QuditState, QuditEngine, QuditEntanglementReport};

// Phase 14 Exports
pub use qml_kernel::{LabeledSample, PhotonicFeatureMap, PhotonicQsvm, QsvmClassificationReport};
pub use variational_classifier::{ReuploadingLayer, PhotonicVqc, VqcTrainingReport};
pub use quantum_generative::{PhotonicQcbm, QcbmGenerativeReport};

// Phase 15 Exports
pub use quantum_error_mitigation::{ExtrapolationMethod, NoiseSamplePoint, ZneMitigationReport, QuantumErrorMitigationEngine};
pub use entanglement_witness::{WitnessTargetState, WitnessMeasurementReport, EntanglementWitnessEngine};
pub use wavefront_shaping::{ScatteringMedium, WavefrontShapingReport};

// Phase 16 Exports
pub use topological_anyons::{TopologicalPhase, KitaevChainReport, FibonacciBraidingReport, TopologicalAnyonEngine};
pub use optomechanics::{OptomechanicalTransducerConfig, TransductionReport, OptomechanicalEngine};
pub use streaming_telemetry::{TelemetryEvent, TelemetryStreamReport, TelemetryRingBuffer, StreamingTelemetryEngine};
