//! JSON Request & Response Schemas for Photonic EDA REST API.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Server health and status metrics.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct HealthResponse {
    pub status: String,
    pub service_name: String,
    pub version: String,
    pub uptime_seconds: u64,
    pub active_workers: usize,
}

/// Individual component specification in a circuit netlist.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ComponentSpec {
    pub id: String,
    pub model_type: String, // "Waveguide", "DirectionalCoupler", "Ring", "MZI", "ThermoOpticPhaseShifter"
    pub parameters: HashMap<String, f64>,
}

/// Optical connection between two component ports.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ConnectionSpec {
    pub from: String, // e.g. "dc1.out0"
    pub to: String,   // e.g. "wg1.in"
}

/// Circuit netlist compile request.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CompileRequest {
    pub circuit_name: String,
    pub components: Vec<ComponentSpec>,
    pub connections: Vec<ConnectionSpec>,
    pub external_ports: Vec<String>, // e.g. ["dc1.in0", "dc1.in1", "wg1.out", "wg2.out"]
}

/// Circuit compilation response.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CompileResponse {
    pub success: bool,
    pub circuit_name: String,
    pub num_components: usize,
    pub num_internal_connections: usize,
    pub external_ports: Vec<String>,
    pub s_matrix_dim: usize,
}

/// Wavelength spectral sweep request.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SweepRequest {
    pub circuit: CompileRequest,
    pub wavelength_start_m: f64,
    pub wavelength_stop_m: f64,
    pub num_points: usize,
}

/// Spectral transmission, phase, and loss curves.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SweepResponse {
    pub circuit_name: String,
    pub wavelengths_m: Vec<f64>,
    pub external_ports: Vec<String>,
    pub transmission_power: HashMap<String, Vec<f64>>, // Key: "port_i->port_j"
    pub phase_radians: HashMap<String, Vec<f64>>,
    pub loss_db: HashMap<String, Vec<f64>>,
}

/// Monte Carlo fabrication and thermal variation yield request.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct MonteCarloRequest {
    pub circuit: CompileRequest,
    pub wavelength_m: f64,
    pub num_trials: usize,
    pub length_std_dev_m: f64,
    pub temperature_std_dev_k: f64,
}

/// Statistical yield distributions from Monte Carlo sweep.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct MonteCarloResponse {
    pub circuit_name: String,
    pub num_trials: usize,
    pub mean_transmission: HashMap<String, f64>,
    pub std_dev_transmission: HashMap<String, f64>,
    pub percentile_5th: HashMap<String, f64>,
    pub percentile_95th: HashMap<String, f64>,
}

/// 2D Finite-Difference Mode Solver request.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ModeSolverRequest {
    pub wavelength_m: f64,
    pub width_um: f64,
    pub height_um: f64,
    pub n_core: f64,
    pub n_clad: f64,
    pub nx: usize,
    pub ny: usize,
}

/// Evaluated optical waveguide mode results.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ModeSolverResponse {
    pub n_eff: f64,
    pub confinement_factor: f64,
    pub group_index: f64,
    pub propagation_constant_beta: f64,
}

/// Hong-Ou-Mandel quantum two-photon interference request.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct HomRequest {
    pub split_ratio: f64,
    pub coherence_time_seconds: f64,
    pub distinguishability: f64,
    pub num_delay_points: usize,
    pub max_delay_seconds: f64,
}

/// Hong-Ou-Mandel coincidence dip and visibility metrics.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct HomResponse {
    pub delays_seconds: Vec<f64>,
    pub coincidence_probabilities: Vec<f64>,
    pub hom_visibility: f64,
    pub p_min: f64,
    pub p_max: f64,
}

/// Electro-optic MZM modulation request.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ElectroOpticRequest {
    pub active_length_m: f64,
    pub wavelength_m: f64,
    pub heater_power_watts: f64,
    pub time_span_seconds: Vec<f64>,
    pub voltage_waveform_volts: Vec<f64>,
    pub optical_input_power_watts: f64,
}

/// Electro-optic MZM modulation response.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ElectroOpticResponse {
    pub time_seconds: Vec<f64>,
    pub voltage_volts: Vec<f64>,
    pub optical_power_bar_watts: Vec<f64>,
    pub optical_power_cross_watts: Vec<f64>,
    pub extinction_ratio_db: f64,
}

/// DTO for a single MZI cell in a Clements mesh.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct MziCellDto {
    pub mode_a: usize,
    pub mode_b: usize,
    pub theta_rad: f64,
    pub phi_rad: f64,
}

/// Request to decompose a unitary matrix into a Clements optical mesh.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ClementsDecomposeRequest {
    pub matrix_re: Vec<Vec<f64>>,
    pub matrix_im: Vec<Vec<f64>>,
}

/// Response containing the synthesized Clements optical mesh.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ClementsDecomposeResponse {
    pub num_modes: usize,
    pub num_cells: usize,
    pub initial_fidelity: f64,
    pub cells: Vec<MziCellDto>,
    pub diagonal_phases: Vec<f64>,
}

/// Request for multi-photon Boson Sampling transition probability.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct BosonSamplingRequest {
    pub matrix_re: Vec<Vec<f64>>,
    pub matrix_im: Vec<Vec<f64>>,
    pub input_fock: Vec<usize>,
    pub output_fock: Vec<usize>,
    pub distinguishability: f64,
}

/// Response with Boson Sampling transition probabilities.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct BosonSamplingResponse {
    pub quantum_probability: f64,
    pub classical_probability: f64,
    pub actual_probability: f64,
    pub quantum_bunching_enhancement: f64,
}

/// Request to synthesize physical GDSII layout for a foundry PDK.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PdkSynthesizeRequest {
    pub foundry: String, // "SiEpicUbc", "AimPhotonics", "GfFotonix"
    pub matrix_re: Vec<Vec<f64>>,
    pub matrix_im: Vec<Vec<f64>>,
}

/// Response with GDSII synthesis and DRC/LVS verification report.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PdkSynthesizeResponse {
    pub foundry: String,
    pub num_cells: usize,
    pub gds_num_bytes: usize,
    pub drc_clean: bool,
    pub drc_violations: usize,
    pub lvs_clean: bool,
}

// =========================================================================
// Phase 5 Schemas: Nonlinear Quantum Sources & Continuous-Variable Gaussian Optics
// =========================================================================

/// SFWM Micro-Ring JSA Request & Response
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SfwmRingRequest {
    pub radius_m: f64,
    pub pump_wavelength_m: f64,
    pub q_factor: f64,
    pub pulse_duration_s: f64,
    pub num_points: usize,
    pub span_linewidths: f64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SfwmRingResponse {
    pub success: bool,
    pub spectral_purity: f64,
    pub schmidt_number_k: f64,
    pub omega_s: Vec<f64>,
    pub omega_i: Vec<f64>,
    pub jsi: Vec<Vec<f64>>,
}

/// Gaussian State & GBS Request & Response
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SqueezeOp {
    pub mode: usize,
    pub r: f64,
    pub theta: f64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct TwoModeSqueezeOp {
    pub mode_a: usize,
    pub mode_b: usize,
    pub r: f64,
    pub theta: f64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct GbsRequest {
    pub num_modes: usize,
    #[serde(default)]
    pub single_squeezing: Vec<SqueezeOp>,
    #[serde(default)]
    pub two_mode_squeezing: Vec<TwoModeSqueezeOp>,
    /// Optional complex displacements `(alpha_re, alpha_im)` per mode for Loop Hafnian GBS.
    #[serde(default)]
    pub displacements: Vec<(f64, f64)>,
    #[serde(default)]
    pub fock_counts: Vec<usize>,
    #[serde(default)]
    pub clicks: Vec<bool>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct GbsResponse {
    pub success: bool,
    pub hafnian_probability: f64,
    pub threshold_probability: f64,
    pub covariance_matrix: Vec<Vec<f64>>,
}

/// Wigner Function Request & Response
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct WignerRequest {
    pub state_type: String, // "fock", "cat", "vacuum"
    #[serde(default)]
    pub fock_n: usize,
    #[serde(default)]
    pub cat_alpha: f64,
    #[serde(default)]
    pub cat_sign: f64,
    pub x_min: f64,
    pub x_max: f64,
    pub p_min: f64,
    pub p_max: f64,
    pub num_points: usize,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct WignerResponse {
    pub success: bool,
    pub min_value: f64,
    pub max_value: f64,
    pub negativity_volume: f64,
    pub x: Vec<f64>,
    pub p: Vec<f64>,
    pub values: Vec<Vec<f64>>,
}

// =========================================================================
// Phase 6 Schemas: EME, FDTD, Adjoint Inverse Design, and QPM SPDC
// =========================================================================

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct EmeRequest {
    pub wavelength_m: f64,
    pub total_length_m: f64,
    pub width_start_m: f64,
    pub width_end_m: f64,
    pub n_core: f64,
    pub n_clad: f64,
    pub num_slices: usize,
    pub num_modes: usize,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct EmeResponse {
    pub success: bool,
    pub fundamental_transmission: f64,
    pub fundamental_reflection: f64,
    pub fundamental_phase_rad: f64,
    pub propagating_unitarity_error: f64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct FdtdRequest {
    pub nx: usize,
    pub ny: usize,
    pub dx_m: f64,
    pub num_steps: usize,
    pub wavelength_m: f64,
    pub core_width_m: f64,
    pub n_core: f64,
    pub n_clad: f64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct FdtdResponse {
    pub success: bool,
    pub dt_s: f64,
    pub max_field_abs: f64,
    pub guided_flux: f64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct InverseDesignRequest {
    pub wavelength_m: f64,
    pub max_iters: usize,
    pub learning_rate: f64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct InverseDesignResponse {
    pub success: bool,
    pub initial_transmission: f64,
    pub final_transmission: f64,
    pub initial_objective: f64,
    pub final_objective: f64,
    pub binary_fraction: f64,
    pub polygon_count: usize,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SpdcRequest {
    pub length_m: f64,
    pub pump_wavelength_m: f64,
    pub pulse_duration_s: f64,
    pub num_points: usize,
    pub bandwidth_rad_s: f64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SpdcResponse {
    pub success: bool,
    pub spectral_purity: f64,
    pub schmidt_number_k: f64,
    pub poling_period_m: f64,
    pub jsi: Vec<Vec<f64>>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct BendCompareRequest {
    pub wavelength_m: f64,
    pub eff_radius_um: f64,
    pub core_width_m: f64,
    pub n_core: f64,
    pub n_clad: f64,
    pub num_bend_slices: usize,
    pub num_modes: usize,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct BendCompareResponse {
    pub success: bool,
    pub effective_radius_um: f64,
    pub circular_transmission: f64,
    pub euler_transmission: f64,
    pub circular_loss_db: f64,
    pub euler_loss_db: f64,
    pub circular_higher_order_crosstalk: f64,
    pub euler_higher_order_crosstalk: f64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RobustSplitterRequest {
    pub wavelength_m: f64,
    pub extra_wavelengths_m: Vec<f64>,
    pub max_iters: usize,
    pub learning_rate: f64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RobustSplitterResponse {
    pub success: bool,
    pub wavelengths_m: Vec<f64>,
    pub nominal_total_transmission: f64,
    pub eroded_total_transmission: f64,
    pub dilated_total_transmission: f64,
    pub worst_corner_transmission: f64,
    pub channel_imbalance_pct: f64,
    pub binary_fraction: f64,
    pub polygon_count: usize,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct HeraldedWignerRequest {
    pub r_squeeze: f64,
    pub eta_signal: f64,
    pub eta_idler: f64,
    pub herald_photons: usize,
    pub n_cutoff: usize,
    pub x_min: f64,
    pub x_max: f64,
    pub p_min: f64,
    pub p_max: f64,
    pub num_points: usize,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct HeraldedWignerResponse {
    pub success: bool,
    pub heralding_probability: f64,
    pub origin_value: f64,
    pub negativity_volume: f64,
    pub signal_fock_distribution: Vec<f64>,
    pub grid: Vec<Vec<f64>>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct KerrBistabilityRequest {
    pub gamma_tot_rad_s: f64,
    pub gamma_in_rad_s: f64,
    pub detuning_rad_s: f64,
    pub g_kerr_rad_s: f64,
    pub p_min: f64,
    pub p_max: f64,
    pub num_steps_per_direction: usize,
    pub dt: f64,
    pub settle_steps_per_point: usize,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct KerrBistabilityResponse {
    pub success: bool,
    pub input_powers: Vec<f64>,
    pub intracavity_energies: Vec<f64>,
    pub lower_branch_energy_at_mid: f64,
    pub upper_branch_energy_at_mid: f64,
    pub max_steady_residual: f64,
}
