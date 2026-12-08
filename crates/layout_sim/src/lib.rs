//! # layout_sim: Native Rust KLayout Geometric Engine Reconstruction & Multiphysics EDA Layout Simulator
//!
//! Reconstructed directly from REA binary triage of KLayout (`klayout_db.dll`, `klayout_tl.dll`)
//! and audited via EGM (Evidence-Guided Methodology) Swarm Review.
//!
//! ## Subsystems:
//! 1. `geometry`: Exact integer Database Units (DBU) arithmetic, `Point`, `Box2D`, `Polygon`, `Transform`.
//! 2. `database`: Scaled hierarchical layout database (`Layout`, `Cell`, `ShapeStore`, `BoxContainer`, `PolygonContainer`, `Instance`, `ArrayInstance`).
//! 3. `spatial`: High-performance flat contiguous packed bounding-box spatial index.
//! 4. `io`: Binary GDSII & SEMI P39 OASIS Stream Readers & Writers (`GdsReader`, `GdsWriter`, `OasisReader`, `OasisWriter`).
//! 5. `region`: Planar polygon sets and boolean operations (Scanline Boolean Engine: AND, OR, NOT, XOR).
//! 6. `pex`: 3D Parasitic Extraction (Wire resistance, area capacitance, fringe capacitance, Elmore delay).
//! 7. `l2n`: Layout-to-Netlist (MOSFET gate recognition, channel W/L extraction, SPICE netlist generation).
//! 8. `drc`: Design Rule Checking (Min Width, Min Spacing, Layer Enclosure).
//! 9. `sdf`: IEEE 1497 Standard Delay Format (SDF) Back-Annotation for QuestaSim GLS timing closure.
//! 10. `lvs`: Layout Versus Schematic (LVS) formal graph isomorphism and discrepancy verification.
//! 11. `opc`: Optical Proximity Correction (OPC/ILT) with corner serifs, hammerheads, and EPE minimization.
//! 12. `packaging_3d`: 3D-IC Multi-Die Packaging, TSV electrical/thermal parasitics, and interposer stack modeling.
//! 13. `dpi`: QuestaSim SystemVerilog DPI-C live cycle-accurate runtime co-simulation bridge.
//! 14. `simulator`: Multiphysics 3-Pillar Building Simulator & Dynamic Solvers:
//!    - **Semiconductor Process & Litho Emulation**: Separable 1D Gaussian optical aerial image, resist development, anisotropic etching & deposition.
//!    - **Thermal & Stress Simulation**: Windowed metal density, harmonic mean interface conductance, Dirichlet heatsink BC, accelerated Red-Black SOR heat solver, biaxial thermal stress.
//!    - **Transient Electro-Thermal Solver**: Time-dependent heat diffusion coupled with cycle-accurate switching toggle profiles.
//!    - **Power Grid IR-Drop & EM**: Full-chip resistive mesh power network solver, rail voltage sag, and electromigration current density.
//!    - **Macro & Floorplan Architecture**: Macro placement, multi-pin scaled HPWL, Rent's rule interconnect estimator, direction-aware routing congestion density maps.

pub mod geometry;
pub mod database;
pub mod spatial;
pub mod io;
pub mod region;
pub mod pex;
pub mod l2n;
pub mod drc;
pub mod sdf;
pub mod lvs;
pub mod opc;
pub mod packaging_3d;
pub mod dpi;
pub mod fill;
pub mod cts;
pub mod antenna;
pub mod cpo;
pub mod gaafet;
pub mod ucie;
pub mod aging;
pub mod em_coupling;
pub mod bspdn;
pub mod cryo;
pub mod ssta;
pub mod piezo;
pub mod cfet;
pub mod high_na_euv;
pub mod hybrid_bonding;
pub mod esd;
pub mod tmd_2d;
pub mod curvilinear_ilt;
pub mod microfluidic;
pub mod latchup;
pub mod fefet;
pub mod mram;
pub mod euv_pellicle;
pub mod superconducting;
pub mod negf_3d;
pub mod simulator;

pub use geometry::{Point, Box2D, Polygon, Orientation, Transform};
pub use database::{Layout, Cell, LayerInfo, ShapeStore, BoxContainer, PolygonContainer, Instance, ArrayInstance};
pub use spatial::PackedSpatialIndex;
pub use region::{Region, BooleanOp, ScanlineBooleanEngine};
pub use pex::{LayerTech, ExtractedWire, ExtractedNetParasitics, ParasiticExtractor};
pub use l2n::{MosfetType, ExtractedMosfet, ExtractedCircuit, LayoutToNetlistExtractor};
pub use drc::{DrcRule, DrcViolation, DrcReport, DrcEngine};
pub use sdf::{TimingTriple, SdfInterconnect, SdfWriter};
pub use lvs::{SchematicMosfet, SchematicCircuit, LvsDiscrepancy, LvsReport, LvsEngine};
pub use opc::{OpcConfig, OpcEvaluation, OpcEngine};
pub use packaging_3d::{TsvSpec, TsvParasitics, DieLayer3D, MultiDiePackage};
pub use dpi::{layout_dpi_init, layout_dpi_cycle_step, layout_dpi_get_thermal_hotspot, layout_dpi_shutdown};
pub use fill::{FillConfig, FillReport, DummyMetalFillEngine};
pub use io::{
    GdsReader, GdsWriter,
    OasisReader, OasisWriter,
    LefLibrary, LefParser, LefMacro, LefPin, LefPinDirection, LefPinUse, LefPort, LefLayer,
    DefDesign, DefParser, DefComponent, DefNet, DefPin, DefRouteSegment, DefOrientation, DefPlacementStatus,
};
pub use cts::{ClockSink, ClockTreeConfig, ClockTreeReport, ClockTreeEngine};
pub use antenna::{AntennaRule, AntennaViolation, AntennaReport, AntennaEngine};
pub use cpo::{PhotonicWaveguide, CpoMicroring, CpoReport, CpoEngine};
pub use gaafet::{NanosheetGeometry, GaafetDevice, GaafetReport, GaafetEngine};
pub use ucie::{UciePackageType, MicroBumpSpec, UcieChannelSpec, UcieReport, UcieEngine};
pub use aging::{AgingConfig, AgingReport, AgingEngine};
pub use em_coupling::{EmTrack, EmReport, EmCouplingEngine};
pub use bspdn::{NanoTsvSpec, BuriedPowerRailSpec, BspdnConfig, BspdnReport, BspdnEngine};
pub use cryo::{CryoRegime, CryoConfig, CryoReport, CryoEngine};
pub use ssta::{TimingGate, SstaConfig, SstaReport, SstaEngine};
pub use piezo::{StressState2D, ChannelType, ChannelOrientation, PiezoReport, PiezoEngine};
pub use cfet::{CfetStackOrder, CfetGeometry, CfetDevice, CfetReport, CfetEngine};
pub use high_na_euv::{HighNaEuvConfig, HighNaEuvReport, HighNaEuvEngine};
pub use hybrid_bonding::{HybridBondingSpec, HybridBondingReport, HybridBondingEngine};
pub use esd::{EsdEventModel, EsdClampSpec, EsdLayoutPath, EsdReport, EsdEngine};
pub use tmd_2d::{TmdMaterial, TmdDeviceSpec, TmdReport, TmdEngine};
pub use curvilinear_ilt::{CurvilinearIltConfig, CurvilinearVertex, CurvilinearIltReport, CurvilinearIltEngine};
pub use microfluidic::{MicrochannelGeometry, CoolantConditions, MicrofluidicReport, MicrofluidicEngine};
pub use latchup::{LatchupSpec, LatchupReport, LatchupEngine};
pub use fefet::{FefetMaterial, FefetSpec, FefetReport, FefetEngine};
pub use mram::{MramSpec, MramReport, MramEngine};
pub use euv_pellicle::{PellicleMaterial, EuvPellicleConfig, EuvPellicleReport, EuvPellicleEngine};
pub use superconducting::{SuperconductorMaterial, SuperconductingCpwConfig, SuperconductingCpwReport, SuperconductingEngine};
pub use negf_3d::{NegfDeviceKind, PhononScatteringModel, NegfConfig, NegfReport, NegfEngine};
pub use simulator::{
    Grid2D, LithoSimulator, ProcessEmulation,
    ThermalSimulator, ThermalMaterial,
    MacroBlock, Net, FloorplanSimulator,
    IrDropSimulator, IrDropResults,
    TransientThermalSimulator, TransientThermalResults,
};
