//! # diff_photonic_solvers
//!
//! Numerical device solvers for photonic components:
//! 2D semi-vectorial finite-difference mode solver with Fallahkhair cell-interface jump weighting,
//! Eigenmode Expansion (EME), and wgpu FDTD compute engine.

pub mod eme;
pub mod fdtd;
pub mod inverse_design;
pub mod mode_solver;

pub use eme::{BendEmeComparison, EmeResult, EmeSegment, EmeSolver, SlabModalBasis};
pub use fdtd::{FdtdConfig, FdtdMonitorSpec, FdtdResult, FdtdSolver2D, FdtdSourceSpec, MonitorAxis};
pub use inverse_design::{
    AdjointTopologyOptimizer, DesignRegionBox, RobustSplitterResult, TopologyOptimizationResult,
    TopologyOptimizerConfig,
};
pub use mode_solver::{Mode2D, ModeSolver2D};
