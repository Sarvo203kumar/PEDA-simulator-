//! # diff_photonic_electro_opt
//!
//! Electro-Optic Co-Simulation Engine:
//! - Verilog-A nature disciplines (optical `opt_re`, `opt_im`, electrical `voltage`, `current`, thermal `temperature`, `heat_flux`).
//! - Soref-Bennett free-carrier plasma dispersion and electro-absorption with physical domain clamping and analytical sensitivities.
//! - Dynamic multi-stage Foster and Cauer thermal RC networks with RK4 time-domain ODE integration.
//! - Multi-heater 2D spatial thermal cross-talk matrix calculation and inverse crosstalk synthesis.
//! - Transient electro-optic Mach-Zehnder modulator (MZM) co-simulation.

pub mod co_sim;
pub mod crosstalk;
pub mod disciplines;
pub mod pid_control;
pub mod soref_bennett;
pub mod thermal_network;

pub use co_sim::{ElectroOpticMziModulator, TransientSimulationResult};
pub use crosstalk::{Position2D, ThermalCrosstalkEngine, ThermalHeaterChannel};
pub use disciplines::{
    ElectricalFlow, ElectricalPotential, ElectricalTerminal, MultiPhysicsTerminal, OptFlow,
    OptPotential, OpticalTerminal, ThermalFlow, ThermalPotential, ThermalTerminal,
};
pub use pid_control::{
    ClosedLoopSimulationResult, StabilizedPhaseShifter, ThermalPidConfig, ThermalPidController,
};
pub use soref_bennett::{
    PlasmaPerturbation, PlasmaSensitivities, PnJunctionDepletionModel, SorefBennettModel,
    SorefBennettParams, WavelengthBand,
};
pub use thermal_network::{CauerThermalNetwork, FosterThermalNetwork, ThermalRcStage};
