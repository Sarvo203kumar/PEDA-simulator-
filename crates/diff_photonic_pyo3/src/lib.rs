//! Pure-Rust High-Performance C-ABI / Python Extension.
//!
//! Provides zero-copy foreign function interface (FFI) bindings for Python / NumPy,
//! allowing high-performance simulation of optical circuits, 2D waveguide mode solving,
//! Clements QPU unitary synthesis, multi-photon Boson Sampling, and foundry PDK layout.

#![allow(unsafe_op_in_unsafe_fn)]

use diff_photonic_circuit::KerrCavityODE;
use diff_photonic_core::{Complex, MatrixC64};
use diff_photonic_pdk::{PdkDrcEngine, PdkLvsEngine, PhotonicPdk, QpuMeshLayoutSynthesizer};
use diff_photonic_quantum::boson_sampling::BosonSampler;
use diff_photonic_quantum::clements::{ClementsMesh, MziCell};
use diff_photonic_quantum::fock_state::FockStateVector;
use diff_photonic_quantum::gaussian::GaussianState;
use diff_photonic_quantum::hafnian::GaussianBosonSampler;
use diff_photonic_quantum::sources::{SfwmRingSource, SpdcWaveguideSource};
use diff_photonic_quantum::wigner::WignerEvaluator;
use diff_photonic_solvers::{
    AdjointTopologyOptimizer, DesignRegionBox, EmeSolver, FdtdConfig, FdtdMonitorSpec,
    FdtdSolver2D, FdtdSourceSpec, ModeSolver2D, MonitorAxis, TopologyOptimizerConfig,
};
use std::os::raw::c_char;

/// Returns library version string.
#[no_mangle]
pub extern "C" fn diff_photonic_version() -> *const c_char {
    static VERSION: &[u8] = b"0.1.0\0";
    VERSION.as_ptr() as *const c_char
}

/// Helper: Reconstructs a MatrixC64 from flattened row-major real and imaginary arrays.
unsafe fn matrix_from_raw(m: usize, u_re: *const f64, u_im: *const f64) -> Option<MatrixC64> {
    if u_re.is_null() || u_im.is_null() || m == 0 {
        return None;
    }
    let mut mat = MatrixC64::zeros(m, m);
    for r in 0..m {
        for c in 0..m {
            let idx = r * m + c;
            let re = *u_re.add(idx);
            let im = *u_im.add(idx);
            mat.set(r, c, Complex::new(re, im));
        }
    }
    Some(mat)
}

/// 2D Finite-Difference Waveguide Mode Solver.
/// Writes effective_index, confinement factor, and group index into caller-provided pointers.
#[no_mangle]
pub unsafe extern "C" fn diff_photonic_mode_solver_2d(
    wavelength_m: f64,
    width_um: f64,
    height_um: f64,
    n_core: f64,
    n_clad: f64,
    _nx: usize,
    _ny: usize,
    out_neff: *mut f64,
    out_confinement: *mut f64,
    out_group_index: *mut f64,
) -> i32 {
    if out_neff.is_null() || out_confinement.is_null() || out_group_index.is_null() {
        return -1;
    }

    let solver = ModeSolver2D::new(
        wavelength_m,
        width_um * 1e-6,
        height_um * 1e-6,
        n_core,
        n_clad,
        n_clad,
    )
    .with_resolution(0.010e-6, 0.010e-6)
    .with_margins(0.5e-6, 0.5e-6);

    match solver.solve_fundamental_te() {
        Ok(mode) => {
            *out_neff = mode.effective_index;
            *out_confinement = mode.confinement_factor;
            *out_group_index = mode.group_index;
            0
        }
        Err(_) => -2,
    }
}

/// Clements Unitary Matrix Decomposition.
/// Decomposes an M x M target unitary into MZI cells and output diagonal phases.
#[no_mangle]
pub unsafe extern "C" fn diff_photonic_clements_decompose(
    m: usize,
    u_re: *const f64,
    u_im: *const f64,
    out_num_cells: *mut usize,
    out_cell_mode_a: *mut usize,
    out_cell_mode_b: *mut usize,
    out_cell_theta: *mut f64,
    out_cell_phi: *mut f64,
    out_diag_phases: *mut f64,
    out_initial_fidelity: *mut f64,
) -> i32 {
    if out_num_cells.is_null()
        || out_cell_mode_a.is_null()
        || out_cell_mode_b.is_null()
        || out_cell_theta.is_null()
        || out_cell_phi.is_null()
        || out_diag_phases.is_null()
        || out_initial_fidelity.is_null()
    {
        return -1;
    }

    let target = match matrix_from_raw(m, u_re, u_im) {
        Some(mat) => mat,
        None => return -2,
    };

    let mesh = match ClementsMesh::decompose(&target) {
        Ok(res) => res,
        Err(_) => return -3,
    };

    let num_cells = mesh.cells.len();
    *out_num_cells = num_cells;
    *out_initial_fidelity = mesh.evaluate_fidelity(&target);

    for (i, cell) in mesh.cells.iter().enumerate() {
        *out_cell_mode_a.add(i) = cell.mode_a;
        *out_cell_mode_b.add(i) = cell.mode_b;
        *out_cell_theta.add(i) = cell.theta_rad;
        *out_cell_phi.add(i) = cell.phi_rad;
    }

    for (i, &phase) in mesh.diagonal_phases.iter().enumerate() {
        *out_diag_phases.add(i) = phase;
    }

    0
}

/// Clements Mesh Hardware Imperfection Gradient Ascent Calibrator.
/// Adjusts cell phase angles to recover fidelity under arbitrary coupler split ratios.
#[no_mangle]
pub unsafe extern "C" fn diff_photonic_clements_calibrate(
    m: usize,
    u_re: *const f64,
    u_im: *const f64,
    num_cells: usize,
    cell_mode_a: *const usize,
    cell_mode_b: *const usize,
    cell_theta: *mut f64,
    cell_phi: *mut f64,
    cell_kappa1: *const f64,
    cell_kappa2: *const f64,
    diag_phases: *mut f64,
    iterations: usize,
    learning_rate: f64,
    out_calibrated_fidelity: *mut f64,
) -> i32 {
    if cell_mode_a.is_null()
        || cell_mode_b.is_null()
        || cell_theta.is_null()
        || cell_phi.is_null()
        || cell_kappa1.is_null()
        || cell_kappa2.is_null()
        || diag_phases.is_null()
        || out_calibrated_fidelity.is_null()
    {
        return -1;
    }

    let target = match matrix_from_raw(m, u_re, u_im) {
        Some(mat) => mat,
        None => return -2,
    };

    let mut cells = Vec::with_capacity(num_cells);
    for i in 0..num_cells {
        let ma = *cell_mode_a.add(i);
        let mb = *cell_mode_b.add(i);
        let th = *cell_theta.add(i);
        let ph = *cell_phi.add(i);
        let k1 = *cell_kappa1.add(i);
        let k2 = *cell_kappa2.add(i);
        cells.push(MziCell::new(ma, mb, th, ph).with_coupler_errors(k1, k2));
    }

    let mut d_phases = Vec::with_capacity(m);
    for i in 0..m {
        d_phases.push(*diag_phases.add(i));
    }

    let mut mesh = ClementsMesh {
        num_modes: m,
        cells,
        diagonal_phases: d_phases,
    };

    let cal_fid = mesh.calibrate_to_target(&target, iterations, learning_rate);
    *out_calibrated_fidelity = cal_fid;

    // Write back optimized parameters
    for (i, cell) in mesh.cells.iter().enumerate() {
        *cell_theta.add(i) = cell.theta_rad;
        *cell_phi.add(i) = cell.phi_rad;
    }
    for (i, &ph) in mesh.diagonal_phases.iter().enumerate() {
        *diag_phases.add(i) = ph;
    }

    0
}

/// Multi-Photon Boson Sampling Transition Probability Engine.
/// Computes exact submatrix permanents via Ryser's algorithm with Gray codes.
#[no_mangle]
pub unsafe extern "C" fn diff_photonic_boson_sampling(
    m: usize,
    u_re: *const f64,
    u_im: *const f64,
    input_fock: *const usize,
    output_fock: *const usize,
    distinguishability: f64,
    out_quantum_prob: *mut f64,
    out_classical_prob: *mut f64,
    out_actual_prob: *mut f64,
) -> i32 {
    if input_fock.is_null()
        || output_fock.is_null()
        || out_quantum_prob.is_null()
        || out_classical_prob.is_null()
        || out_actual_prob.is_null()
    {
        return -1;
    }

    let u = match matrix_from_raw(m, u_re, u_im) {
        Some(mat) => mat,
        None => return -2,
    };

    let mut in_fock = Vec::with_capacity(m);
    let mut out_fock = Vec::with_capacity(m);
    for i in 0..m {
        in_fock.push(*input_fock.add(i));
        out_fock.push(*output_fock.add(i));
    }

    let sampler = BosonSampler::new(m).with_distinguishability(distinguishability);
    let actual_prob = match sampler.transition_probability(&u, &in_fock, &out_fock) {
        Ok(p) => p,
        Err(_) => return -3,
    };

    let p_q = BosonSampler::new(m)
        .transition_probability(&u, &in_fock, &out_fock)
        .unwrap_or(0.0);

    let p_c = BosonSampler::new(m)
        .with_distinguishability(1.0)
        .transition_probability(&u, &in_fock, &out_fock)
        .unwrap_or(0.0);

    *out_quantum_prob = p_q;
    *out_classical_prob = p_c;
    *out_actual_prob = actual_prob;

    0
}

/// Foundry PDK Physical Layout Synthesizer, GDSII Mask Generation, DRC & Optical LVS.
/// foundry_id: 0 = SiEpicUbc, 1 = AimPhotonics, 2 = GfFotonix.
#[no_mangle]
pub unsafe extern "C" fn diff_photonic_pdk_synthesize(
    foundry_id: i32,
    m: usize,
    u_re: *const f64,
    u_im: *const f64,
    out_gds_size: *mut usize,
    out_drc_clean: *mut i32,
    out_drc_violations: *mut usize,
    out_lvs_clean: *mut i32,
) -> i32 {
    if out_gds_size.is_null()
        || out_drc_clean.is_null()
        || out_drc_violations.is_null()
        || out_lvs_clean.is_null()
    {
        return -1;
    }

    let target = match matrix_from_raw(m, u_re, u_im) {
        Some(mat) => mat,
        None => return -2,
    };

    let mesh = match ClementsMesh::decompose(&target) {
        Ok(res) => res,
        Err(_) => return -3,
    };

    let pdk = match foundry_id {
        0 => PhotonicPdk::siepic_ubc(),
        1 => PhotonicPdk::aim_photonics(),
        2 => PhotonicPdk::gf_fotonix(),
        _ => PhotonicPdk::siepic_ubc(),
    };

    let synth = QpuMeshLayoutSynthesizer::new(pdk.clone());
    let (mut gds, placed_cells, ext_pins) = synth.synthesize(&mesh, "CLEMENTS_QPU_NATIVE");

    let drc_engine = PdkDrcEngine::new(&pdk);
    let drc_report = drc_engine.verify_drc(&placed_cells);

    let schematic = mesh.to_circuit_netlist("clements_schematic");
    let lvs_engine = PdkLvsEngine::new();
    let lvs_res = lvs_engine.verify_lvs("clements_extracted", &placed_cells, &ext_pins, &schematic);

    let gds_bytes = gds.finalize();

    *out_gds_size = gds_bytes.len();
    *out_drc_clean = if drc_report.is_clean { 1 } else { 0 };
    *out_drc_violations = drc_report.violations.len();
    *out_lvs_clean = if lvs_res.is_ok() { 1 } else { 0 };

    0
}

/// Foster RC Thermal Network Exact Exponential State Transition.
#[no_mangle]
pub unsafe extern "C" fn diff_photonic_thermal_foster_step(
    num_stages: usize,
    r_k: *const f64,
    c_k: *const f64,
    delta_t_k: *mut f64,
    power_watts: f64,
    dt_seconds: f64,
    out_total_temp_rise: *mut f64,
) -> i32 {
    if r_k.is_null() || c_k.is_null() || delta_t_k.is_null() || out_total_temp_rise.is_null() {
        return -1;
    }

    let mut tot_rise = 0.0;
    for i in 0..num_stages {
        let r = *r_k.add(i);
        let c = *c_k.add(i);
        let tau = r * c;
        let old_dt = *delta_t_k.add(i);
        let steady = r * power_watts;

        // Exact exponential transition: ΔT(t+dt) = R*P + (ΔT(t) - R*P)*exp(-dt/tau)
        let decay = (-dt_seconds / tau.max(1e-12)).exp();
        let new_dt = steady + (old_dt - steady) * decay;

        *delta_t_k.add(i) = new_dt;
        tot_rise += new_dt;
    }

    *out_total_temp_rise = tot_rise;
    0
}

// =========================================================================
// Phase 5 C-ABI: Nonlinear Quantum Sources & Continuous-Variable Gaussian Optics
// =========================================================================

/// Computes Micro-Ring Spontaneous Four-Wave Mixing (SFWM) Joint Spectral Amplitude (JSA).
#[no_mangle]
pub unsafe extern "C" fn diff_photonic_sfwm_ring_jsa(
    radius_m: f64,
    pump_wavelength_m: f64,
    q_factor: f64,
    pulse_duration_s: f64,
    num_points: usize,
    span_linewidths: f64,
    out_omega_s: *mut f64,
    out_omega_i: *mut f64,
    out_jsi: *mut f64,
    out_purity: *mut f64,
    out_schmidt_k: *mut f64,
) -> i32 {
    if num_points == 0 || out_purity.is_null() || out_schmidt_k.is_null() {
        return -1;
    }
    let source = SfwmRingSource::new(radius_m, pump_wavelength_m)
        .with_q_factor(q_factor)
        .with_pulse_duration(pulse_duration_s);
    let jsa = source.compute_jsa(num_points, span_linewidths);
    *out_purity = jsa.spectral_purity;
    *out_schmidt_k = jsa.schmidt_number_k;

    if !out_omega_s.is_null() {
        for (i, &w) in jsa.omega_s.iter().enumerate() {
            *out_omega_s.add(i) = w;
        }
    }
    if !out_omega_i.is_null() {
        for (i, &w) in jsa.omega_i.iter().enumerate() {
            *out_omega_i.add(i) = w;
        }
    }
    if !out_jsi.is_null() {
        let jsi = jsa.joint_spectral_intensity();
        for r in 0..num_points {
            for c in 0..num_points {
                *out_jsi.add(r * num_points + c) = jsi[r][c];
            }
        }
    }
    0
}

/// Creates a vacuum multi-mode Gaussian state in canonical phase space.
#[no_mangle]
pub unsafe extern "C" fn diff_photonic_gaussian_state_create(num_modes: usize) -> *mut GaussianState {
    let state = Box::new(GaussianState::vacuum(num_modes));
    Box::into_raw(state)
}

/// Frees an allocated Gaussian state.
#[no_mangle]
pub unsafe extern "C" fn diff_photonic_gaussian_state_free(state_ptr: *mut GaussianState) {
    if !state_ptr.is_null() {
        drop(Box::from_raw(state_ptr));
    }
}

/// Applies single-mode squeezing S(r, \theta) to mode.
#[no_mangle]
pub unsafe extern "C" fn diff_photonic_gaussian_state_squeeze(
    state_ptr: *mut GaussianState,
    mode: usize,
    r: f64,
    theta: f64,
) -> i32 {
    if state_ptr.is_null() {
        return -1;
    }
    let state = &mut *state_ptr;
    if mode >= state.num_modes {
        return -2;
    }
    state.apply_squeezing(mode, r, theta);
    0
}

/// Applies two-mode squeezing S_2(r, \theta) between mode_a and mode_b.
#[no_mangle]
pub unsafe extern "C" fn diff_photonic_gaussian_state_two_mode_squeeze(
    state_ptr: *mut GaussianState,
    mode_a: usize,
    mode_b: usize,
    r: f64,
    theta: f64,
) -> i32 {
    if state_ptr.is_null() {
        return -1;
    }
    let state = &mut *state_ptr;
    if mode_a >= state.num_modes || mode_b >= state.num_modes || mode_a == mode_b {
        return -2;
    }
    state.apply_two_mode_squeezing(mode_a, mode_b, r, theta);
    0
}

/// Applies linear optical loss with power transmission eta \in [0, 1].
#[no_mangle]
pub unsafe extern "C" fn diff_photonic_gaussian_state_loss(
    state_ptr: *mut GaussianState,
    mode: usize,
    eta: f64,
) -> i32 {
    if state_ptr.is_null() {
        return -1;
    }
    let state = &mut *state_ptr;
    if mode >= state.num_modes {
        return -2;
    }
    state.apply_loss(mode, eta);
    0
}

/// Applies passive M x M unitary matrix to Gaussian state modes.
#[no_mangle]
pub unsafe extern "C" fn diff_photonic_gaussian_state_passive_unitary(
    state_ptr: *mut GaussianState,
    m: usize,
    u_re: *const f64,
    u_im: *const f64,
) -> i32 {
    if state_ptr.is_null() || u_re.is_null() || u_im.is_null() {
        return -1;
    }
    let state = &mut *state_ptr;
    if m != state.num_modes {
        return -2;
    }
    let mat = match matrix_from_raw(m, u_re, u_im) {
        Some(mat) => mat,
        None => return -3,
    };
    match state.apply_passive_unitary(&mat) {
        Ok(_) => 0,
        Err(_) => -4,
    }
}

/// Retrieves covariance matrix (2M x 2M) and displacement vector (2M).
#[no_mangle]
pub unsafe extern "C" fn diff_photonic_gaussian_state_get_cov(
    state_ptr: *const GaussianState,
    out_cov: *mut f64,
    out_d: *mut f64,
) -> i32 {
    if state_ptr.is_null() {
        return -1;
    }
    let state = &*state_ptr;
    let dim = 2 * state.num_modes;
    if !out_cov.is_null() {
        for r in 0..dim {
            for c in 0..dim {
                *out_cov.add(r * dim + c) = state.cov[r][c];
            }
        }
    }
    if !out_d.is_null() {
        for i in 0..dim {
            *out_d.add(i) = state.d[i];
        }
    }
    0
}

/// Computes Gaussian Boson Sampling joint photon number probability P(n_0, ..., n_{M-1}) via Hafnian.
#[no_mangle]
pub unsafe extern "C" fn diff_photonic_gbs_hafnian_prob(
    state_ptr: *const GaussianState,
    fock_counts: *const usize,
    out_prob: *mut f64,
) -> i32 {
    if state_ptr.is_null() || fock_counts.is_null() || out_prob.is_null() {
        return -1;
    }
    let state = &*state_ptr;
    let m = state.num_modes;
    let mut fock = Vec::with_capacity(m);
    for i in 0..m {
        fock.push(*fock_counts.add(i));
    }
    *out_prob = GaussianBosonSampler::probability(state, &fock);
    0
}

/// Computes Gaussian Boson Sampling threshold click pattern probability P(c_0, ..., c_{M-1}).
#[no_mangle]
pub unsafe extern "C" fn diff_photonic_gbs_threshold_prob(
    state_ptr: *const GaussianState,
    clicks: *const u8,
    out_prob: *mut f64,
) -> i32 {
    if state_ptr.is_null() || clicks.is_null() || out_prob.is_null() {
        return -1;
    }
    let state = &*state_ptr;
    let m = state.num_modes;
    let mut click_vec = Vec::with_capacity(m);
    for i in 0..m {
        click_vec.push(*clicks.add(i) != 0);
    }
    *out_prob = GaussianBosonSampler::threshold_probability(state, &click_vec);
    0
}

/// Evaluates Wigner function grid for pure Fock state |n>.
#[no_mangle]
pub unsafe extern "C" fn diff_photonic_wigner_fock(
    n: usize,
    x_min: f64,
    x_max: f64,
    p_min: f64,
    p_max: f64,
    num_points: usize,
    out_grid: *mut f64,
    out_min: *mut f64,
    out_max: *mut f64,
    out_negativity: *mut f64,
) -> i32 {
    if num_points == 0 {
        return -1;
    }
    let grid = WignerEvaluator::evaluate_fock_state(n, x_min, x_max, p_min, p_max, num_points);
    if !out_min.is_null() {
        *out_min = grid.min_value;
    }
    if !out_max.is_null() {
        *out_max = grid.max_value;
    }
    if !out_negativity.is_null() {
        *out_negativity = grid.negativity_volume;
    }
    if !out_grid.is_null() {
        for r in 0..num_points {
            for c in 0..num_points {
                *out_grid.add(r * num_points + c) = grid.values[r][c];
            }
        }
    }
    0
}

/// Evaluates Wigner function grid for a Gaussian state mode.
#[no_mangle]
pub unsafe extern "C" fn diff_photonic_wigner_gaussian(
    state_ptr: *const GaussianState,
    mode: usize,
    x_min: f64,
    x_max: f64,
    p_min: f64,
    p_max: f64,
    num_points: usize,
    out_grid: *mut f64,
    out_min: *mut f64,
    out_max: *mut f64,
    out_negativity: *mut f64,
) -> i32 {
    if state_ptr.is_null() || num_points == 0 {
        return -1;
    }
    let state = &*state_ptr;
    if mode >= state.num_modes {
        return -2;
    }
    let grid = WignerEvaluator::evaluate_gaussian_mode(state, mode, x_min, x_max, p_min, p_max, num_points);
    if !out_min.is_null() {
        *out_min = grid.min_value;
    }
    if !out_max.is_null() {
        *out_max = grid.max_value;
    }
    if !out_negativity.is_null() {
        *out_negativity = grid.negativity_volume;
    }
    if !out_grid.is_null() {
        for r in 0..num_points {
            for c in 0..num_points {
                *out_grid.add(r * num_points + c) = grid.values[r][c];
            }
        }
    }
    0
}

// =========================================================================
// Phase 6 C-ABI: EME, 2D FDTD, Adjoint Inverse Design, Displaced GBS & SPDC
// =========================================================================

/// Displaces a Gaussian state mode by coherent amplitude alpha = alpha_re + i * alpha_im.
#[no_mangle]
pub unsafe extern "C" fn diff_photonic_gaussian_state_displace(
    state_ptr: *mut GaussianState,
    mode: usize,
    alpha_re: f64,
    alpha_im: f64,
) -> i32 {
    if state_ptr.is_null() {
        return -1;
    }
    let state = &mut *state_ptr;
    if mode >= state.num_modes {
        return -2;
    }
    state.displace(mode, Complex::new(alpha_re, alpha_im));
    0
}

/// Rotates a Gaussian state mode by phase angle phi in O(M) time.
#[no_mangle]
pub unsafe extern "C" fn diff_photonic_gaussian_state_rotate(
    state_ptr: *mut GaussianState,
    mode: usize,
    phi: f64,
) -> i32 {
    if state_ptr.is_null() {
        return -1;
    }
    let state = &mut *state_ptr;
    if mode >= state.num_modes {
        return -2;
    }
    state.apply_rotation(mode, phi);
    0
}

/// Applies a two-mode Beamsplitter BS(theta, phi) to a Gaussian state in O(M) time.
#[no_mangle]
pub unsafe extern "C" fn diff_photonic_gaussian_state_beamsplitter(
    state_ptr: *mut GaussianState,
    mode_a: usize,
    mode_b: usize,
    theta: f64,
    phi: f64,
) -> i32 {
    if state_ptr.is_null() {
        return -1;
    }
    let state = &mut *state_ptr;
    if mode_a >= state.num_modes || mode_b >= state.num_modes || mode_a == mode_b {
        return -2;
    }
    state.apply_beamsplitter(mode_a, mode_b, theta, phi);
    0
}

/// Sets a Gaussian state mode to a thermal state with mean photon number `nbar`.
#[no_mangle]
pub unsafe extern "C" fn diff_photonic_gaussian_state_thermal(
    state_ptr: *mut GaussianState,
    mode: usize,
    nbar: f64,
) -> i32 {
    if state_ptr.is_null() {
        return -1;
    }
    let state = &mut *state_ptr;
    if mode >= state.num_modes {
        return -2;
    }
    state.apply_thermal(mode, nbar);
    0
}

/// Computes Gaussian state purity via Cholesky logdet.
#[no_mangle]
pub unsafe extern "C" fn diff_photonic_gaussian_state_purity(
    state_ptr: *const GaussianState,
    out_purity: *mut f64,
) -> i32 {
    if state_ptr.is_null() || out_purity.is_null() {
        return -1;
    }
    let state = &*state_ptr;
    *out_purity = state.purity();
    0
}

/// Creates a truncated Fock-space statevector |n_0, ..., n_{M-1}>.
#[no_mangle]
pub unsafe extern "C" fn diff_photonic_fock_state_create(
    n_modes: usize,
    cutoff: usize,
    init_fock: *const usize,
    hbar: f64,
) -> *mut FockStateVector {
    if init_fock.is_null() || n_modes == 0 || cutoff == 0 {
        return std::ptr::null_mut();
    }
    let slice = std::slice::from_raw_parts(init_fock, n_modes);
    match FockStateVector::from_fock(n_modes, cutoff, slice, hbar) {
        Ok(st) => Box::into_raw(Box::new(st)),
        Err(_) => std::ptr::null_mut(),
    }
}

/// Frees an allocated Fock statevector.
#[no_mangle]
pub unsafe extern "C" fn diff_photonic_fock_state_free(state_ptr: *mut FockStateVector) {
    if !state_ptr.is_null() {
        drop(Box::from_raw(state_ptr));
    }
}

/// Applies a CV Fock gate op_id:
/// 1=Displacement(r,phi), 2=Rotation(phi), 3=Squeezing(r,phi), 4=Kerr(kappa),
/// 5=CubicPhase(gamma), 6=Beamsplitter(theta,phi), 7=CrossKerr(kappa).
#[no_mangle]
pub unsafe extern "C" fn diff_photonic_fock_state_apply_op(
    state_ptr: *mut FockStateVector,
    op_id: u32,
    mode0: usize,
    mode1: usize,
    param0: f64,
    param1: f64,
) -> i32 {
    if state_ptr.is_null() {
        return -1;
    }
    let st = &mut *state_ptr;
    let res = match op_id {
        1 => st.apply_displacement(mode0, param0, param1),
        2 => st.apply_rotation(mode0, param0),
        3 => st.apply_squeezing(mode0, param0, param1),
        4 => st.apply_kerr(mode0, param0),
        5 => st.apply_cubic_phase(mode0, param0),
        6 => st.apply_beamsplitter(mode0, mode1, param0, param1),
        7 => st.apply_cross_kerr(mode0, mode1, param0),
        _ => return -2,
    };
    if res.is_ok() { 0 } else { -3 }
}

/// Measures a CV Fock observable meas_id:
/// 1=fock_prob(target_ptr[0..target_len]), 2=mean_photon(mode=target_len),
/// 3=expval_X(mode=target_len), 4=norm().
#[no_mangle]
pub unsafe extern "C" fn diff_photonic_fock_state_measure(
    state_ptr: *const FockStateVector,
    meas_id: u32,
    target_ptr: *const usize,
    target_len: usize,
    out_val: *mut f64,
) -> i32 {
    if state_ptr.is_null() || out_val.is_null() {
        return -1;
    }
    let st = &*state_ptr;
    let val = match meas_id {
        1 => {
            if target_ptr.is_null() {
                return -2;
            }
            let slice = std::slice::from_raw_parts(target_ptr, target_len);
            match st.fock_prob(slice) {
                Ok(v) => v,
                Err(_) => return -3,
            }
        }
        2 => match st.mean_photon(target_len) {
            Ok(v) => v,
            Err(_) => return -3,
        },
        3 => match st.expval_x(target_len) {
            Ok(v) => v,
            Err(_) => return -3,
        },
        4 => st.norm(),
        _ => return -2,
    };
    *out_val = val;
    0
}

/// Computes chi(2) PPLN SPDC Waveguide Joint Spectral Intensity & Schmidt purity.
#[no_mangle]
pub unsafe extern "C" fn diff_photonic_spdc_ppln_jsa(
    length_m: f64,
    pump_wavelength_m: f64,
    pulse_duration_s: f64,
    num_points: usize,
    bandwidth_rad_s: f64,
    out_poling_period_m: *mut f64,
    out_jsi: *mut f64,
    out_purity: *mut f64,
    out_schmidt_k: *mut f64,
) -> i32 {
    if num_points == 0 || out_purity.is_null() || out_schmidt_k.is_null() {
        return -1;
    }
    let source = SpdcWaveguideSource::ppln_default(length_m, pump_wavelength_m)
        .with_pulse_duration(pulse_duration_s);
    if !out_poling_period_m.is_null() {
        *out_poling_period_m = source.poling_period_m;
    }
    let jsa = source.compute_jsa(num_points, bandwidth_rad_s);
    *out_purity = jsa.spectral_purity;
    *out_schmidt_k = jsa.schmidt_number_k;
    if !out_jsi.is_null() {
        let jsi = jsa.joint_spectral_intensity();
        for r in 0..num_points {
            for c in 0..num_points {
                *out_jsi.add(r * num_points + c) = jsi[r][c];
            }
        }
    }
    0
}

/// Runs Eigenmode Expansion (EME) + Redheffer Star Product taper simulation.
#[no_mangle]
pub unsafe extern "C" fn diff_photonic_eme_taper(
    wavelength_m: f64,
    total_length_m: f64,
    width_start_m: f64,
    width_end_m: f64,
    n_core: f64,
    n_clad: f64,
    num_slices: usize,
    num_modes: usize,
    out_trans: *mut f64,
    out_refl: *mut f64,
    out_phase: *mut f64,
    out_unitarity_err: *mut f64,
) -> i32 {
    if out_trans.is_null() || out_refl.is_null() || out_phase.is_null() || out_unitarity_err.is_null() {
        return -1;
    }
    let eme = EmeSolver::new(wavelength_m, 3.0e-6, 56, num_modes.max(2));
    let segs = EmeSolver::build_taper_segments(
        total_length_m,
        width_start_m,
        width_end_m,
        n_core,
        n_clad,
        num_slices.max(1),
    );
    match eme.solve(&segs) {
        Ok(res) => {
            *out_trans = res.fundamental_transmission;
            *out_refl = res.fundamental_reflection;
            *out_phase = res.fundamental_phase_rad;
            *out_unitarity_err = res.propagating_unitarity_error;
            0
        }
        Err(_) => -2,
    }
}

/// Runs 2D TMz Yee-Grid FDTD simulation on a straight slab waveguide.
#[no_mangle]
pub unsafe extern "C" fn diff_photonic_fdtd_straight_wg(
    nx: usize,
    ny: usize,
    dx_m: f64,
    num_steps: usize,
    wavelength_m: f64,
    core_width_m: f64,
    n_core: f64,
    n_clad: f64,
    out_dt_s: *mut f64,
    out_max_abs: *mut f64,
    out_guided_flux: *mut f64,
) -> i32 {
    if nx < 32 || ny < 32 || out_dt_s.is_null() || out_max_abs.is_null() || out_guided_flux.is_null() {
        return -1;
    }
    let eps = FdtdSolver2D::build_straight_waveguide_eps(nx, ny, dx_m, core_width_m, n_core, n_clad);
    let mut cfg = FdtdConfig::new(nx, ny, dx_m, wavelength_m, num_steps);
    cfg.pml_cells = 14.min(nx / 4).min(ny / 4);
    let src = FdtdSourceSpec {
        x_idx: cfg.pml_cells + 4,
        y_center_idx: ny / 2,
        half_width_cells: 4.0,
        wavelength_m,
        pulse_width_fs: 3.0,
        delay_fs: 9.0,
        amplitude: 1.0,
        custom_profile: vec![],
        point_weights: vec![],
        is_current_source: false,
    };
    let mon = FdtdMonitorSpec {
        name: "out".into(),
        axis: MonitorAxis::VerticalX,
        pos_idx: nx - cfg.pml_cells - 6,
        span_start: cfg.pml_cells,
        span_end: ny - cfg.pml_cells,
    };
    match FdtdSolver2D::run(&cfg, &eps, &[src], &[mon]) {
        Ok(res) => {
            *out_dt_s = res.dt_s;
            *out_max_abs = res.max_field_abs;
            *out_guided_flux = res.monitor_flux[0].1;
            0
        }
        Err(_) => -2,
    }
}

/// Runs Adjoint Electromagnetic Topology Optimization for a compact 90-degree silicon bend.
#[no_mangle]
pub unsafe extern "C" fn diff_photonic_inverse_design_bend(
    wavelength_m: f64,
    max_iters: usize,
    learning_rate: f64,
    out_init_trans: *mut f64,
    out_final_trans: *mut f64,
    out_init_obj: *mut f64,
    out_final_obj: *mut f64,
    out_binary_frac: *mut f64,
    out_poly_count: *mut usize,
) -> i32 {
    if out_init_trans.is_null()
        || out_final_trans.is_null()
        || out_init_obj.is_null()
        || out_final_obj.is_null()
        || out_binary_frac.is_null()
        || out_poly_count.is_null()
    {
        return -1;
    }
    let cfg = TopologyOptimizerConfig {
        nx: 72,
        ny: 72,
        dx_m: 0.040e-6,
        pml_cells: 16,
        num_steps: 440,
        wavelength_m,
        n_core: 2.80,
        n_clad: 1.444,
        design_box: DesignRegionBox {
            x_start: 25,
            x_end: 47,
            y_start: 25,
            y_end: 47,
        },
        filter_radius_cells: 1.8,
        beta_start: 1.0,
        beta_end: 8.0,
        max_iters: max_iters.clamp(1, 100),
        learning_rate,
    };
    match AdjointTopologyOptimizer::optimize_90deg_bend(&cfg) {
        Ok(res) => {
            *out_init_trans = res.initial_transmission;
            *out_final_trans = res.final_transmission;
            *out_init_obj = res.initial_objective;
            *out_final_obj = res.final_objective;
            *out_binary_frac = res.binary_fraction;
            *out_poly_count = res.polygons_um.len();
            0
        }
        Err(_) => -2,
    }
}

/// Evaluates Conformal Mapping EME comparison of Circular vs Euler (Clothoid) 90-degree bend.
#[no_mangle]
pub unsafe extern "C" fn diff_photonic_euler_bend_compare(
    wavelength_m: f64,
    eff_radius_um: f64,
    core_width_m: f64,
    n_core: f64,
    n_clad: f64,
    num_bend_slices: usize,
    num_modes: usize,
    out_circ_trans: *mut f64,
    out_euler_trans: *mut f64,
    out_circ_loss_db: *mut f64,
    out_euler_loss_db: *mut f64,
    out_circ_crosstalk: *mut f64,
    out_euler_crosstalk: *mut f64,
) -> i32 {
    if out_circ_trans.is_null()
        || out_euler_trans.is_null()
        || out_circ_loss_db.is_null()
        || out_euler_loss_db.is_null()
        || out_circ_crosstalk.is_null()
        || out_euler_crosstalk.is_null()
    {
        return -1;
    }
    let eme = EmeSolver::new(wavelength_m, 3.0e-6, 56, num_modes.max(4));
    match eme.compare_circular_vs_euler_bend(
        eff_radius_um,
        core_width_m,
        n_core,
        n_clad,
        num_bend_slices.max(6),
    ) {
        Ok(cmp) => {
            *out_circ_trans = cmp.circular_transmission;
            *out_euler_trans = cmp.euler_transmission;
            *out_circ_loss_db = cmp.circular_loss_db;
            *out_euler_loss_db = cmp.euler_loss_db;
            *out_circ_crosstalk = cmp.circular_higher_order_crosstalk;
            *out_euler_crosstalk = cmp.euler_higher_order_crosstalk;
            0
        }
        Err(_) => -2,
    }
}

/// Evaluates exact lossy PNRD-heralded TMSV non-Gaussian Wigner distribution on a square grid.
#[no_mangle]
pub unsafe extern "C" fn diff_photonic_heralded_wigner(
    r_squeeze: f64,
    eta_signal: f64,
    eta_idler: f64,
    herald_photons: usize,
    n_cutoff: usize,
    x_min: f64,
    x_max: f64,
    p_min: f64,
    p_max: f64,
    num_points: usize,
    out_grid: *mut f64,
    out_origin_val: *mut f64,
    out_negativity_vol: *mut f64,
    out_herald_prob: *mut f64,
) -> i32 {
    if num_points < 2
        || out_grid.is_null()
        || out_origin_val.is_null()
        || out_negativity_vol.is_null()
        || out_herald_prob.is_null()
    {
        return -1;
    }
    let res = WignerEvaluator::heralded_tmsv_wigner(
        r_squeeze,
        eta_signal,
        eta_idler,
        herald_photons,
        n_cutoff,
        x_min,
        x_max,
        p_min,
        p_max,
        num_points,
    );
    for r in 0..num_points {
        for c in 0..num_points {
            *out_grid.add(r * num_points + c) = res.grid.values[r][c];
        }
    }
    *out_origin_val = res.origin_value;
    *out_negativity_vol = res.negativity_volume;
    *out_herald_prob = res.heralding_probability;
    0
}

/// Evaluates chi(3) Kerr nonlinear cavity optical bistability hysteresis loop via SVEA RK4 sweep.
/// Output arrays `out_powers` and `out_energies` must have length `2 * num_steps_per_direction`.
#[no_mangle]
pub unsafe extern "C" fn diff_photonic_kerr_bistability(
    gamma_tot: f64,
    gamma_in: f64,
    detuning: f64,
    g_kerr: f64,
    p_min: f64,
    p_max: f64,
    num_steps_per_direction: usize,
    dt: f64,
    settle_steps: usize,
    out_powers: *mut f64,
    out_energies: *mut f64,
    out_lower_mid: *mut f64,
    out_upper_mid: *mut f64,
    out_max_res: *mut f64,
) -> i32 {
    if num_steps_per_direction < 4
        || out_powers.is_null()
        || out_energies.is_null()
        || out_lower_mid.is_null()
        || out_upper_mid.is_null()
        || out_max_res.is_null()
    {
        return -1;
    }
    let kerr = KerrCavityODE::new(gamma_tot, gamma_in, detuning, g_kerr);
    let res = kerr.evaluate_bistability_hysteresis(
        p_min,
        p_max,
        num_steps_per_direction,
        dt,
        settle_steps.max(10),
    );
    for (i, (&p, &u)) in res.input_powers.iter().zip(res.intracavity_energies.iter()).enumerate() {
        *out_powers.add(i) = p;
        *out_energies.add(i) = u;
    }
    *out_lower_mid = res.lower_branch_energy_at_mid;
    *out_upper_mid = res.upper_branch_energy_at_mid;
    *out_max_res = res.max_steady_residual;
    0
}

/// Runs Multi-Wavelength Lithography-Robust Adjoint EM Topology Optimization of a 1x2 Silicon Splitter.
#[no_mangle]
pub unsafe extern "C" fn diff_photonic_robust_splitter(
    wavelength_m: f64,
    extra_wls_ptr: *const f64,
    num_extra_wls: usize,
    max_iters: usize,
    learning_rate: f64,
    out_nom_trans: *mut f64,
    out_ero_trans: *mut f64,
    out_dil_trans: *mut f64,
    out_worst_trans: *mut f64,
    out_imbalance_pct: *mut f64,
    out_binary_frac: *mut f64,
    out_poly_count: *mut usize,
) -> i32 {
    if out_nom_trans.is_null()
        || out_ero_trans.is_null()
        || out_dil_trans.is_null()
        || out_worst_trans.is_null()
        || out_imbalance_pct.is_null()
        || out_binary_frac.is_null()
        || out_poly_count.is_null()
    {
        return -1;
    }
    let extra_wls = if num_extra_wls > 0 && !extra_wls_ptr.is_null() {
        std::slice::from_raw_parts(extra_wls_ptr, num_extra_wls).to_vec()
    } else {
        vec![]
    };
    let cfg = TopologyOptimizerConfig {
        nx: 72,
        ny: 72,
        dx_m: 0.040e-6,
        pml_cells: 16,
        num_steps: 440,
        wavelength_m,
        n_core: 2.80,
        n_clad: 1.444,
        design_box: DesignRegionBox {
            x_start: 24,
            x_end: 46,
            y_start: 20,
            y_end: 52,
        },
        filter_radius_cells: 1.8,
        beta_start: 1.0,
        beta_end: 8.0,
        max_iters: max_iters.clamp(1, 100),
        learning_rate,
    };
    match AdjointTopologyOptimizer::optimize_robust_1x2_splitter(&cfg, &extra_wls) {
        Ok(res) => {
            *out_nom_trans = res.nominal_total_transmission;
            *out_ero_trans = res.eroded_total_transmission;
            *out_dil_trans = res.dilated_total_transmission;
            *out_worst_trans = res.worst_corner_transmission;
            *out_imbalance_pct = res.channel_imbalance_pct;
            *out_binary_frac = res.binary_fraction;
            *out_poly_count = res.polygons_um.len();
            0
        }
        Err(_) => -2,
    }
}
/// to analog voltages, thermo-optic phase angles, 2-mode MZI transmission, and SNSPD click probability.
#[no_mangle]
pub unsafe extern "C" fn photon_eda_bridge_eval_dac_to_photonic(
    dac0_aval: u64,
    dac0_bval: u64,
    dac1_aval: u64,
    dac1_bval: u64,
    wavelength_m: f64,
    out_voltage0: *mut f64,
    out_phase0: *mut f64,
    out_bar_transmission: *mut f64,
    out_cross_transmission: *mut f64,
    out_det0_click_prob: *mut f64,
    out_is_unknown_x: *mut i32,
) -> i32 {
    use electro_photonic_bridge::{
        ConversionModel, CouplingMode, CrossDomainSignalRegistry, ElectroPhotonicBridge,
    };
    use sim_core::logic4::Logic4Val;
    use std::collections::HashMap;

    let mut reg = CrossDomainSignalRegistry::new();
    let model = ConversionModel::ThermoOpticDac {
        dac_bits: 16,
        v_ref: 5.0,
        resistance_ohm: 100.0,
        p_pi_watts: 0.020,
    };
    reg.bind_hdl_to_photonic("dac_driver_top.heater_dac_0", 0, model.clone());
    reg.bind_hdl_to_photonic("dac_driver_top.heater_dac_1", 1, model);
    reg.bind_photonic_to_hdl(0, "dac_driver_top.det_out_0");

    let mut bridge = ElectroPhotonicBridge::new(reg, CouplingMode::EventDriven, 2);
    let mut hdl_regs = HashMap::new();
    hdl_regs.insert(
        "dac_driver_top.heater_dac_0".to_string(),
        Logic4Val::new(dac0_aval, dac0_bval),
    );
    hdl_regs.insert(
        "dac_driver_top.heater_dac_1".to_string(),
        Logic4Val::new(dac1_aval, dac1_bval),
    );

    let out = match bridge.step_co_sim(0, &hdl_regs, wavelength_m, &[1, 0], 0.5, false) {
        Some(o) => o,
        None => return -1,
    };

    if !out_voltage0.is_null() {
        *out_voltage0 = out.snapshot.heater_voltages_v.first().copied().unwrap_or(0.0);
    }
    if !out_phase0.is_null() {
        *out_phase0 = out.snapshot.phase_angles_rad.first().copied().unwrap_or(0.0);
    }
    if !out_bar_transmission.is_null() {
        *out_bar_transmission = out.snapshot.transmission_matrix.get(0, 0).norm_sqr();
    }
    if !out_cross_transmission.is_null() {
        *out_cross_transmission = out.snapshot.transmission_matrix.get(1, 0).norm_sqr();
    }
    if !out_det0_click_prob.is_null() {
        *out_det0_click_prob = out
            .snapshot
            .detector_click_probs
            .first()
            .copied()
            .unwrap_or(0.0);
    }
    if !out_is_unknown_x.is_null() {
        *out_is_unknown_x = if out.snapshot.is_unknown_x { 1 } else { 0 };
    }
    0
}

/// Runs the Closed-Loop Differentiable VJP Optimization -> DAC Quantization ->
/// HDL Verification -> PDK DRC/GDSII pipeline in native Rust.
#[no_mangle]
pub unsafe extern "C" fn photon_eda_closed_loop_optimize(
    target_bar_transmission: f64,
    wavelength_m: f64,
    out_initial_bar: *mut f64,
    out_verified_bar: *mut f64,
    out_dac_code0: *mut u16,
    out_drc_clean: *mut i32,
    out_passed: *mut i32,
) -> i32 {
    use electro_photonic_bridge::{ClosedLoopConfig, ClosedLoopVerifier};

    let cfg = ClosedLoopConfig {
        target_bar_transmission,
        wavelength_m,
        ..ClosedLoopConfig::default()
    };
    let rep = match ClosedLoopVerifier::run_mzi_closed_loop(&cfg) {
        Ok(r) => r,
        Err(_) => return -1,
    };

    if !out_initial_bar.is_null() {
        *out_initial_bar = rep.initial_bar_transmission;
    }
    if !out_verified_bar.is_null() {
        *out_verified_bar = rep.verified_hdl_bar_transmission;
    }
    if !out_dac_code0.is_null() {
        *out_dac_code0 = rep.dac_codes.first().copied().unwrap_or(0);
    }
    if !out_drc_clean.is_null() {
        *out_drc_clean = if rep.drc_report.is_clean { 1 } else { 0 };
    }
    if !out_passed.is_null() {
        *out_passed = if rep.closed_loop_passed { 1 } else { 0 };
    }
    0
}

/// Validates a `photon_eda.toml` or `.json` manifest path from Python.
/// Returns 0 if valid, negative error code otherwise.
#[no_mangle]
pub unsafe extern "C" fn photon_eda_validate_manifest(path_utf8: *const c_char) -> i32 {
    use photon_eda_project::PhotonEdaProject;
    use std::ffi::CStr;

    if path_utf8.is_null() {
        return -1;
    }
    let cstr = CStr::from_ptr(path_utf8);
    let path_str = match cstr.to_str() {
        Ok(s) => s,
        Err(_) => return -2,
    };
    match PhotonEdaProject::from_file(path_str) {
        Ok(_) => 0,
        Err(_) => -3,
    }
}

/// Phase 2 Multi-Mode Closed-Loop QPU Verifier over C-ABI.
/// Runs Clements calibration under coupler mismatch + C^-1 thermal crosstalk cancellation +
/// Foster settling calculation + SV elaboration + SVA verification + PDK DRC/GDSII.
#[no_mangle]
pub unsafe extern "C" fn photon_eda_closed_loop_qpu_verify(
    preset_id: i32,
    coupler_kappa_error: f64,
    thermal_crosstalk_coeff: f64,
    out_uncalibrated_fidelity: *mut f64,
    out_verified_hdl_fidelity: *mut f64,
    out_num_heaters: *mut usize,
    out_total_power_mw: *mut f64,
    out_settling_cycles: *mut u32,
    out_sva_passed: *mut u64,
    out_drc_clean: *mut i32,
    out_passed: *mut i32,
) -> i32 {
    use electro_photonic_bridge::{
        ClosedLoopVerifier, MultiModeClosedLoopConfig, TargetUnitaryPreset,
    };

    let preset = match preset_id {
        1 => TargetUnitaryPreset::Hadamard4,
        2 => TargetUnitaryPreset::BellCnot4,
        3 => TargetUnitaryPreset::Qft8,
        4 => TargetUnitaryPreset::Hadamard8,
        5 => TargetUnitaryPreset::Qft16,
        _ => TargetUnitaryPreset::Qft4,
    };
    let cfg = MultiModeClosedLoopConfig {
        preset,
        coupler_kappa_error,
        thermal_crosstalk_coeff,
        ..MultiModeClosedLoopConfig::default()
    };

    let rep = match ClosedLoopVerifier::run_multimode_closed_loop(&cfg) {
        Ok(r) => r,
        Err(_) => return -1,
    };

    if !out_uncalibrated_fidelity.is_null() {
        *out_uncalibrated_fidelity = rep.uncalibrated_fidelity;
    }
    if !out_verified_hdl_fidelity.is_null() {
        *out_verified_hdl_fidelity = rep.verified_hdl_fidelity;
    }
    if !out_num_heaters.is_null() {
        *out_num_heaters = rep.num_heaters;
    }
    if !out_total_power_mw.is_null() {
        *out_total_power_mw = rep.total_heater_power_mw;
    }
    if !out_settling_cycles.is_null() {
        *out_settling_cycles = rep.hdl_settling_cycles;
    }
    if !out_sva_passed.is_null() {
        *out_sva_passed = rep.sva_assertions_passed;
    }
    if !out_drc_clean.is_null() {
        *out_drc_clean = if rep.drc_report.is_clean { 1 } else { 0 };
    }
    if !out_passed.is_null() {
        *out_passed = if rep.closed_loop_passed { 1 } else { 0 };
    }
    0
}

/// Phase 5 Extended Multi-Mode QPU & Full Multiphysics Verifier (arbitrary N-mode JSON + presets,
/// corner fidelity sweep, 2D Thermal + PDN IR-Drop + PEX + LVS + DRC).
#[no_mangle]
pub unsafe extern "C" fn photon_eda_closed_loop_qpu_multiphysics(
    preset_or_json_utf8: *const c_char,
    coupler_kappa_error: f64,
    thermal_crosstalk_coeff: f64,
    out_num_modes: *mut usize,
    out_num_heaters: *mut usize,
    out_uncalibrated_fidelity: *mut f64,
    out_verified_hdl_fidelity: *mut f64,
    out_worst_corner_fidelity: *mut f64,
    out_peak_temp_c: *mut f64,
    out_max_ir_drop_mv: *mut f64,
    out_pex_elmore_ps: *mut f64,
    out_lvs_matched: *mut i32,
    out_drc_clean: *mut i32,
    out_passed: *mut i32,
) -> i32 {
    use electro_photonic_bridge::{
        ClosedLoopVerifier, MultiModeClosedLoopConfig, TargetUnitaryPreset,
    };
    use std::ffi::CStr;

    let arg = if preset_or_json_utf8.is_null() {
        "qft4"
    } else {
        match CStr::from_ptr(preset_or_json_utf8).to_str() {
            Ok(s) => s.trim(),
            Err(_) => return -2,
        }
    };

    let (preset, custom_unitary_json) = if arg.starts_with('{') || arg.starts_with('[') {
        (TargetUnitaryPreset::Qft4, Some(arg.to_string()))
    } else {
        (
            TargetUnitaryPreset::from_str_loose(arg).unwrap_or(TargetUnitaryPreset::Qft4),
            None,
        )
    };

    let cfg = MultiModeClosedLoopConfig {
        preset,
        coupler_kappa_error,
        thermal_crosstalk_coeff,
        custom_unitary_json,
        ..MultiModeClosedLoopConfig::default()
    };

    let rep = match ClosedLoopVerifier::run_multimode_closed_loop(&cfg) {
        Ok(r) => r,
        Err(_) => return -1,
    };

    if !out_num_modes.is_null() {
        *out_num_modes = rep.num_modes;
    }
    if !out_num_heaters.is_null() {
        *out_num_heaters = rep.num_heaters;
    }
    if !out_uncalibrated_fidelity.is_null() {
        *out_uncalibrated_fidelity = rep.uncalibrated_fidelity;
    }
    if !out_verified_hdl_fidelity.is_null() {
        *out_verified_hdl_fidelity = rep.verified_hdl_fidelity;
    }
    if !out_worst_corner_fidelity.is_null() {
        *out_worst_corner_fidelity = rep.worst_corner_fidelity;
    }
    if let Some(ref mp) = rep.multiphysics_report {
        if !out_peak_temp_c.is_null() {
            *out_peak_temp_c = mp.peak_temp_c;
        }
        if !out_max_ir_drop_mv.is_null() {
            *out_max_ir_drop_mv = mp.max_ir_drop_mv;
        }
        if !out_pex_elmore_ps.is_null() {
            *out_pex_elmore_ps = mp.pex_elmore_delay_ps;
        }
        if !out_lvs_matched.is_null() {
            *out_lvs_matched = if mp.lvs_matched { 1 } else { 0 };
        }
    }
    if !out_drc_clean.is_null() {
        *out_drc_clean = if rep.drc_report.is_clean { 1 } else { 0 };
    }
    if !out_passed.is_null() {
        *out_passed = if rep.closed_loop_passed { 1 } else { 0 };
    }
    0
}

/// Phase 5 Live Elaborated RTL -> ElectroPhotonicBridge Co-Simulation Trace Export (CSV over C-ABI).
#[no_mangle]
pub unsafe extern "C" fn photon_eda_run_rtl_trace_csv(
    manifest_utf8: *const c_char,
    cycles: usize,
    out_csv_buf: *mut c_char,
    out_csv_cap: usize,
    out_written: *mut usize,
) -> i32 {
    use electro_photonic_bridge::{CoSimTraceRecorder, ElectroPhotonicBridge, RtlCoSimDriver};
    use frontend::{CompilationOptions, SlangLoweringWorker, SourceFile};
    use photon_eda_project::PhotonEdaProject;
    use scheduler::{DeltaManager, StratifiedScheduler};
    use std::ffi::CStr;
    use std::path::Path;

    if manifest_utf8.is_null() || out_csv_buf.is_null() || out_csv_cap == 0 {
        return -1;
    }
    let path_str = match CStr::from_ptr(manifest_utf8).to_str() {
        Ok(s) => s,
        Err(_) => return -2,
    };
    let proj = match PhotonEdaProject::from_file(path_str) {
        Ok(p) => p,
        Err(_) => return -3,
    };
    let mut bridge = match ElectroPhotonicBridge::from_project(&proj) {
        Ok(b) => b,
        Err(_) => return -4,
    };

    let base_dir = Path::new(path_str).parent().unwrap_or_else(|| Path::new("."));
    let sources: Vec<SourceFile> = proj
        .hdl
        .sources
        .iter()
        .map(|s| SourceFile {
            path: base_dir.join(s),
            is_include: false,
        })
        .collect();
    if sources.is_empty() {
        return -5;
    }

    let mut worker = SlangLoweringWorker::new();
    let opts = CompilationOptions {
        top_module: proj.hdl.top_module.clone(),
        timescale: proj.hdl.timescale.clone(),
        defines: Vec::new(),
    };
    let (_, design) = match worker.compile_design_and_reclaim(&sources, &opts) {
        Ok(r) => r,
        Err(_) => return -6,
    };

    let mut drv = RtlCoSimDriver::from_design(design);
    let mut sched = StratifiedScheduler::new(DeltaManager::new(
        proj.hdl.max_active,
        proj.hdl.max_delta as u64,
    ));
    let mut recorder = CoSimTraceRecorder::new(512);
    let wl_m = proj.photonic.target_wavelength_nm * 1e-9;
    let mut input_fock = vec![0usize; bridge.num_modes.max(2)];
    input_fock[0] = 1;
    if input_fock.len() > 1 {
        input_fock[1] = 1;
    }

    for _ in 0..cycles.max(1) {
        let _ = drv.step_cycle(&mut sched, &mut bridge, &mut recorder, wl_m, &input_fock, 0.5);
    }

    let csv = recorder.to_csv();
    let bytes = csv.as_bytes();
    let copy_len = bytes.len().min(out_csv_cap - 1);
    std::ptr::copy_nonoverlapping(bytes.as_ptr(), out_csv_buf as *mut u8, copy_len);
    *out_csv_buf.add(copy_len) = 0;
    if !out_written.is_null() {
        *out_written = copy_len;
    }
    0
}

/// Phase 6 Unified Platform Signoff (QPU + Multiphysics + QEC + CPO + Neuromorphic + UCIS Gates G1-G8).
#[no_mangle]
pub unsafe extern "C" fn photon_eda_run_full_signoff(
    preset_id: i32,
    out_tapeout_approved: *mut i32,
    out_toggle_cov_pct: *mut f64,
    out_qec_mwpm_ok: *mut i32,
    out_qec_logical_err: *mut f64,
    out_cpo_ucie_tbps: *mut f64,
    out_cpo_dwdm_margin_db: *mut f64,
    out_cpo_locked: *mut i32,
    out_onn_loss_reduced: *mut i32,
    out_overall_passed: *mut i32,
) -> i32 {
    use electro_photonic_bridge::{TargetUnitaryPreset, UnifiedSignoffEngine};

    let preset = match preset_id {
        1 => TargetUnitaryPreset::Hadamard4,
        2 => TargetUnitaryPreset::BellCnot4,
        3 => TargetUnitaryPreset::Qft8,
        _ => TargetUnitaryPreset::Qft4,
    };

    let rep = match UnifiedSignoffEngine::run_full_signoff(preset, None) {
        Ok(r) => r,
        Err(_) => return -1,
    };

    if !out_tapeout_approved.is_null() {
        *out_tapeout_approved = if rep.pre_silicon_signoff.tapeout_approved { 1 } else { 0 };
    }
    if !out_toggle_cov_pct.is_null() {
        *out_toggle_cov_pct = rep.ucis_toggle_coverage_pct;
    }
    if !out_qec_mwpm_ok.is_null() {
        *out_qec_mwpm_ok = if rep.qec.mwpm_success { 1 } else { 0 };
    }
    if !out_qec_logical_err.is_null() {
        *out_qec_logical_err = rep.qec.logical_error_rate;
    }
    if !out_cpo_ucie_tbps.is_null() {
        *out_cpo_ucie_tbps = rep.cpo.ucie_bandwidth_tbps;
    }
    if !out_cpo_dwdm_margin_db.is_null() {
        *out_cpo_dwdm_margin_db = rep.cpo.dwdm_margin_db;
    }
    if !out_cpo_locked.is_null() {
        *out_cpo_locked = if rep.cpo.cpo_locked { 1 } else { 0 };
    }
    if !out_onn_loss_reduced.is_null() {
        *out_onn_loss_reduced = if rep.neuromorphic.loss_reduced { 1 } else { 0 };
    }
    if !out_overall_passed.is_null() {
        *out_overall_passed = if rep.overall_signoff_passed { 1 } else { 0 };
    }
    0
}

/// Phase 7 Research Bundle (Tracks R1-R4) over C-ABI.
#[no_mangle]
pub unsafe extern "C" fn photon_eda_run_research_suite(
    out_r1_cryo_ok: *mut i32,
    out_r1_speedup_pct: *mut f64,
    out_r1_eo_bar_t: *mut f64,
    out_r2_smt_ok: *mut i32,
    out_r2_peak_temp_c: *mut f64,
    out_r3_ilt_ok: *mut i32,
    out_r3_manhattan_fid: *mut f64,
    out_r3_ilt_fid: *mut f64,
    out_r4_qem_ok: *mut i32,
    out_r4_zne_reduction: *mut f64,
    out_r4_mle_purity: *mut f64,
    out_all_passed: *mut i32,
) -> i32 {
    use electro_photonic_bridge::ResearchEngine;

    let rep = match ResearchEngine::run_all_research_tracks() {
        Ok(r) => r,
        Err(_) => return -1,
    };

    if !out_r1_cryo_ok.is_null() {
        *out_r1_cryo_ok = if rep.r1_cryo.satisfies_cryo_spec { 1 } else { 0 };
    }
    if !out_r1_speedup_pct.is_null() {
        *out_r1_speedup_pct = rep.r1_cryo.speedup_vs_300k_pct;
    }
    if !out_r1_eo_bar_t.is_null() {
        *out_r1_eo_bar_t = rep.r1_cryo.cryo_eo_bar_transmission;
    }
    if !out_r2_smt_ok.is_null() {
        *out_r2_smt_ok = if rep.r2_formal_smt.formal_safety_passed { 1 } else { 0 };
    }
    if !out_r2_peak_temp_c.is_null() {
        *out_r2_peak_temp_c = rep.r2_formal_smt.physical_peak_temp_c;
    }
    if !out_r3_ilt_ok.is_null() {
        *out_r3_ilt_ok = if rep.r3_litho_unitary.fidelity_recovered { 1 } else { 0 };
    }
    if !out_r3_manhattan_fid.is_null() {
        *out_r3_manhattan_fid = rep.r3_litho_unitary.manhattan_unitary_fidelity;
    }
    if !out_r3_ilt_fid.is_null() {
        *out_r3_ilt_fid = rep.r3_litho_unitary.curvilinear_unitary_fidelity;
    }
    if !out_r4_qem_ok.is_null() {
        *out_r4_qem_ok = if rep.r4_qem_vibronic.qem_passed { 1 } else { 0 };
    }
    if !out_r4_zne_reduction.is_null() {
        *out_r4_zne_reduction = rep.r4_qem_vibronic.zne_error_reduction_factor;
    }
    if !out_r4_mle_purity.is_null() {
        *out_r4_mle_purity = rep.r4_qem_vibronic.tomography_mle_purity;
    }
    if !out_all_passed.is_null() {
        *out_all_passed = if rep.all_tracks_passed { 1 } else { 0 };
    }
    0
}

/// Phase 7 Track R5 Exact MZI Adjoint Forward + VJP Gradient (`dT_bar / dP_heater`) over C-ABI.
/// Powers `@jax.custom_vjp` in `python/photon_eda` backed by `CompiledCircuit::backward_vjp`.
#[no_mangle]
pub unsafe extern "C" fn photon_eda_mzi_vjp_step(
    heater_power_w: f64,
    wavelength_m: f64,
    p_pi_watts: f64,
    out_bar_transmission: *mut f64,
    out_grad_dbar_dp: *mut f64,
) -> i32 {
    use diff_photonic_circuit::{CircuitNetlist, CompiledCircuit, ComponentInstance};
    use diff_photonic_core::{Complex, MatrixC64};
    use diff_photonic_models::{CompactModel, DirectionalCouplerModel, ThermoOpticPhaseShifter};
    use std::collections::HashMap;

    let dc1 = DirectionalCouplerModel::splitter_50_50("dc1", 50e-6);
    let dc2 = DirectionalCouplerModel::splitter_50_50("dc2", 50e-6);
    let ps0 = ThermoOpticPhaseShifter::new("ps0", p_pi_watts).with_power(heater_power_w);
    let ps1 = ThermoOpticPhaseShifter::new("ps1", p_pi_watts).with_power(0.0);

    let mut netlist = CircuitNetlist::new("mzi_vjp_step");
    let _ = netlist.add_component(ComponentInstance::new("dc1", "DirectionalCoupler", dc1.port_names()));
    let _ = netlist.add_component(ComponentInstance::new("ps0", "ThermoOpticPhaseShifter", ps0.port_names()));
    let _ = netlist.add_component(ComponentInstance::new("ps1", "ThermoOpticPhaseShifter", ps1.port_names()));
    let _ = netlist.add_component(ComponentInstance::new("dc2", "DirectionalCoupler", dc2.port_names()));
    let _ = netlist.connect("dc1.out0", "ps0.in");
    let _ = netlist.connect("dc1.out1", "ps1.in");
    let _ = netlist.connect("ps0.out", "dc2.in0");
    let _ = netlist.connect("ps1.out", "dc2.in1");
    let _ = netlist.expose_port("in0", "dc1.in0");
    let _ = netlist.expose_port("in1", "dc1.in1");
    let _ = netlist.expose_port("out0", "dc2.out0");
    let _ = netlist.expose_port("out1", "dc2.out1");

    let mut port_map = HashMap::new();
    port_map.insert("dc1".into(), dc1.port_names());
    port_map.insert("ps0".into(), ps0.port_names());
    port_map.insert("ps1".into(), ps1.port_names());
    port_map.insert("dc2".into(), dc2.port_names());

    let compiled = match CompiledCircuit::compile(&netlist, &port_map) {
        Ok(c) => c,
        Err(_) => return -1,
    };

    let mut s_map = HashMap::new();
    let s_dc1 = match dc1.evaluate_s(wavelength_m) {
        Ok(r) => r.matrix,
        Err(_) => return -2,
    };
    let s_ps0 = match ps0.evaluate_s(wavelength_m) {
        Ok(r) => r.matrix,
        Err(_) => return -2,
    };
    let s_ps1 = match ps1.evaluate_s(wavelength_m) {
        Ok(r) => r.matrix,
        Err(_) => return -2,
    };
    let s_dc2 = match dc2.evaluate_s(wavelength_m) {
        Ok(r) => r.matrix,
        Err(_) => return -2,
    };
    s_map.insert("dc1".into(), s_dc1);
    s_map.insert("ps0".into(), s_ps0);
    s_map.insert("ps1".into(), s_ps1);
    s_map.insert("dc2".into(), s_dc2);

    let fwd = match compiled.forward_with_state(&s_map) {
        Ok(f) => f,
        Err(_) => return -3,
    };
    let s_bar = fwd.s_circuit.get(2, 0);
    let t_bar = s_bar.norm_sqr();

    // T_bar = |S_20|^2 => dT_bar/dp = 2 * Re(conj(S_20) * dS_20/dp)
    let mut loss_grad_s = MatrixC64::zeros(4, 4);
    loss_grad_s.set(2, 0, s_bar * Complex::real(2.0));

    let mut jacs = HashMap::new();
    if let Ok(j0) = ps0.evaluate_jacobian(wavelength_m) {
        jacs.insert("ps0".into(), j0);
    }
    if let Ok(j1) = ps1.evaluate_jacobian(wavelength_m) {
        jacs.insert("ps1".into(), j1);
    }

    let grads = match compiled.backward_vjp(&fwd, &loss_grad_s, &jacs) {
        Ok(g) => g,
        Err(_) => return -4,
    };
    let grad_p0 = grads.get("ps0.heater_power").copied().unwrap_or(0.0);

    if !out_bar_transmission.is_null() {
        *out_bar_transmission = t_bar;
    }
    if !out_grad_dbar_dp.is_null() {
        *out_grad_dbar_dp = grad_p0;
    }
    0
}

/// Phase 8 Extended Research Bundle (`R1`–`R7` including UVM 1.2 + 3D-IC Microfluidic/Bonding/SSTA/NEGF).
#[no_mangle]
pub unsafe extern "C" fn photon_eda_run_research_v2(
    out_r6_uvm_ok: *mut i32,
    out_r6_sb_passes: *mut usize,
    out_r7_3dic_ok: *mut i32,
    out_r7_junction_temp_c: *mut f64,
    out_r7_ssta_yield_pct: *mut f64,
    out_r7_negf_ion_ioff: *mut f64,
    out_all_passed: *mut i32,
) -> i32 {
    use electro_photonic_bridge::ResearchEngine;

    let rep = match ResearchEngine::run_all_research_tracks() {
        Ok(r) => r,
        Err(_) => return -1,
    };
    if let Some(ref r6) = rep.r6_uvm {
        if !out_r6_uvm_ok.is_null() {
            *out_r6_uvm_ok = if r6.uvm_passed { 1 } else { 0 };
        }
        if !out_r6_sb_passes.is_null() {
            *out_r6_sb_passes = r6.scoreboard_passes;
        }
    }
    if let Some(ref r7) = rep.r7_3dic {
        if !out_r7_3dic_ok.is_null() {
            *out_r7_3dic_ok = if r7.track_passed { 1 } else { 0 };
        }
        if !out_r7_junction_temp_c.is_null() {
            *out_r7_junction_temp_c = r7.microfluidic_peak_junction_temp_c;
        }
        if !out_r7_ssta_yield_pct.is_null() {
            *out_r7_ssta_yield_pct = r7.ssta_timing_yield_pct;
        }
        if !out_r7_negf_ion_ioff.is_null() {
            *out_r7_negf_ion_ioff = r7.negf_ion_ioff_ratio;
        }
    }
    if !out_all_passed.is_null() {
        *out_all_passed = if rep.all_tracks_passed { 1 } else { 0 };
    }
    0
}

/// Phase 8 Dual-Heater MZI Exact Adjoint Forward + 2-Parameter VJP (`dT_bar/dP0`, `dT_bar/dP1`).
#[no_mangle]
pub unsafe extern "C" fn photon_eda_mzi_dual_vjp_step(
    heater_p0_w: f64,
    heater_p1_w: f64,
    wavelength_m: f64,
    p_pi_watts: f64,
    out_bar_transmission: *mut f64,
    out_cross_transmission: *mut f64,
    out_grad_dp0: *mut f64,
    out_grad_dp1: *mut f64,
) -> i32 {
    use diff_photonic_circuit::{CircuitNetlist, CompiledCircuit, ComponentInstance};
    use diff_photonic_core::{Complex, MatrixC64};
    use diff_photonic_models::{CompactModel, DirectionalCouplerModel, ThermoOpticPhaseShifter};
    use std::collections::HashMap;

    let dc1 = DirectionalCouplerModel::splitter_50_50("dc1", 50e-6);
    let dc2 = DirectionalCouplerModel::splitter_50_50("dc2", 50e-6);
    let ps0 = ThermoOpticPhaseShifter::new("ps0", p_pi_watts).with_power(heater_p0_w);
    let ps1 = ThermoOpticPhaseShifter::new("ps1", p_pi_watts).with_power(heater_p1_w);

    let mut netlist = CircuitNetlist::new("mzi_dual_vjp");
    let _ = netlist.add_component(ComponentInstance::new("dc1", "DirectionalCoupler", dc1.port_names()));
    let _ = netlist.add_component(ComponentInstance::new("ps0", "ThermoOpticPhaseShifter", ps0.port_names()));
    let _ = netlist.add_component(ComponentInstance::new("ps1", "ThermoOpticPhaseShifter", ps1.port_names()));
    let _ = netlist.add_component(ComponentInstance::new("dc2", "DirectionalCoupler", dc2.port_names()));
    let _ = netlist.connect("dc1.out0", "ps0.in");
    let _ = netlist.connect("dc1.out1", "ps1.in");
    let _ = netlist.connect("ps0.out", "dc2.in0");
    let _ = netlist.connect("ps1.out", "dc2.in1");
    let _ = netlist.expose_port("in0", "dc1.in0");
    let _ = netlist.expose_port("in1", "dc1.in1");
    let _ = netlist.expose_port("out0", "dc2.out0");
    let _ = netlist.expose_port("out1", "dc2.out1");

    let mut port_map = HashMap::new();
    port_map.insert("dc1".into(), dc1.port_names());
    port_map.insert("ps0".into(), ps0.port_names());
    port_map.insert("ps1".into(), ps1.port_names());
    port_map.insert("dc2".into(), dc2.port_names());

    let compiled = match CompiledCircuit::compile(&netlist, &port_map) {
        Ok(c) => c,
        Err(_) => return -1,
    };

    let mut s_map = HashMap::new();
    let s_dc1 = match dc1.evaluate_s(wavelength_m) {
        Ok(r) => r.matrix,
        Err(_) => return -2,
    };
    let s_ps0 = match ps0.evaluate_s(wavelength_m) {
        Ok(r) => r.matrix,
        Err(_) => return -2,
    };
    let s_ps1 = match ps1.evaluate_s(wavelength_m) {
        Ok(r) => r.matrix,
        Err(_) => return -2,
    };
    let s_dc2 = match dc2.evaluate_s(wavelength_m) {
        Ok(r) => r.matrix,
        Err(_) => return -2,
    };
    s_map.insert("dc1".into(), s_dc1);
    s_map.insert("ps0".into(), s_ps0);
    s_map.insert("ps1".into(), s_ps1);
    s_map.insert("dc2".into(), s_dc2);

    let fwd = match compiled.forward_with_state(&s_map) {
        Ok(f) => f,
        Err(_) => return -3,
    };
    let s_bar = fwd.s_circuit.get(2, 0);
    let s_cross = fwd.s_circuit.get(3, 0);
    let t_bar = s_bar.norm_sqr();
    let t_cross = s_cross.norm_sqr();

    let mut loss_grad_s = MatrixC64::zeros(4, 4);
    loss_grad_s.set(2, 0, s_bar * Complex::real(2.0));

    let mut jacs = HashMap::new();
    if let Ok(j0) = ps0.evaluate_jacobian(wavelength_m) {
        jacs.insert("ps0".into(), j0);
    }
    if let Ok(j1) = ps1.evaluate_jacobian(wavelength_m) {
        jacs.insert("ps1".into(), j1);
    }

    let grads = match compiled.backward_vjp(&fwd, &loss_grad_s, &jacs) {
        Ok(g) => g,
        Err(_) => return -4,
    };
    if !out_bar_transmission.is_null() {
        *out_bar_transmission = t_bar;
    }
    if !out_cross_transmission.is_null() {
        *out_cross_transmission = t_cross;
    }
    if !out_grad_dp0.is_null() {
        *out_grad_dp0 = grads.get("ps0.heater_power").copied().unwrap_or(0.0);
    }
    if !out_grad_dp1.is_null() {
        *out_grad_dp1 = grads.get("ps1.heater_power").copied().unwrap_or(0.0);
    }
    0
}

/// Phase 9 IEEE 1800 DPI-C `svLogicVecVal` + Panic Firewall Boundary Verification over C-ABI.
#[no_mangle]
pub unsafe extern "C" fn photon_eda_verify_ffi_dpi(
    out_calibrated_bar_t: *mut f64,
    out_x_detected: *mut i32,
    out_firewall_clean: *mut i32,
    out_passed: *mut i32,
) -> i32 {
    use electro_photonic_bridge::ResearchEngine;

    let rep = match ResearchEngine::evaluate_ffi_dpi_r8() {
        Ok(r) => r,
        Err(_) => return -1,
    };
    if !out_calibrated_bar_t.is_null() {
        *out_calibrated_bar_t = rep.calibrated_bar_transmission;
    }
    if !out_x_detected.is_null() {
        *out_x_detected = if rep.x_injection_detected { 1 } else { 0 };
    }
    if !out_firewall_clean.is_null() {
        *out_firewall_clean = if rep.panic_firewall_clean { 1 } else { 0 };
    }
    if !out_passed.is_null() {
        *out_passed = if rep.ffi_dpi_passed { 1 } else { 0 };
    }
    0
}

/// Phase 10 Ultra Procedural Software Simulator & Rayon PDES Benchmark over C-ABI.
#[no_mangle]
pub unsafe extern "C" fn photon_eda_run_ultra_benchmark(
    out_soa_mops: *mut f64,
    out_soa_speedup: *mut f64,
    out_pdes_speedup: *mut f64,
    out_wheel_mevents_per_sec: *mut f64,
    out_procedural_events_per_sec: *mut f64,
    out_ucis_line_pct: *mut f64,
    out_passed: *mut i32,
) -> i32 {
    use electro_photonic_bridge::ResearchEngine;

    let rep = match ResearchEngine::evaluate_ultra_sim_r9() {
        Ok(r) => r,
        Err(_) => return -1,
    };
    let bench = ultra_sim::UltraBenchmarkSuite::run(true);
    if !out_soa_mops.is_null() {
        *out_soa_mops = bench.soa_parallel_and_mops;
    }
    if !out_soa_speedup.is_null() {
        *out_soa_speedup = bench.soa_speedup_x;
    }
    if !out_pdes_speedup.is_null() {
        *out_pdes_speedup = bench.pdes_speedup_x;
    }
    if !out_wheel_mevents_per_sec.is_null() {
        *out_wheel_mevents_per_sec = bench.slotted_wheel_mevents_per_sec;
    }
    if !out_procedural_events_per_sec.is_null() {
        *out_procedural_events_per_sec = bench.procedural_events_per_sec;
    }
    if !out_ucis_line_pct.is_null() {
        *out_ucis_line_pct = rep.ucis_line_pct;
    }
    if !out_passed.is_null() {
        *out_passed = if rep.procedural_passed { 1 } else { 0 };
    }
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_c_abi_mode_solver() {
        let mut neff = 0.0;
        let mut conf = 0.0;
        let mut ng = 0.0;
        let code = unsafe {
            diff_photonic_mode_solver_2d(
                1.55e-6,
                0.45,
                0.22,
                3.476,
                1.444,
                50,
                40,
                &mut neff,
                &mut conf,
                &mut ng,
            )
        };
        println!("DEBUG neff = {}, conf = {}, ng = {}", neff, conf, ng);
        assert_eq!(code, 0);
        assert!(neff > 2.0 && neff < 3.5);
        assert!(conf > 0.50);
    }

    #[test]
    fn test_c_abi_clements_and_boson() {
        // Construct 4x4 QFT
        let mut re = [0.0; 16];
        let mut im = [0.0; 16];
        for j in 0..4 {
            for k in 0..4 {
                let p = (j * k) % 4;
                let idx = j * 4 + k;
                match p {
                    0 => re[idx] = 0.5,
                    1 => im[idx] = 0.5,
                    2 => re[idx] = -0.5,
                    3 => im[idx] = -0.5,
                    _ => unreachable!(),
                }
            }
        }

        let mut num_cells = 0;
        let mut mode_a = [0usize; 6];
        let mut mode_b = [0usize; 6];
        let mut theta = [0.0; 6];
        let mut phi = [0.0; 6];
        let mut diag = [0.0; 4];
        let mut fid = 0.0;

        let code = unsafe {
            diff_photonic_clements_decompose(
                4,
                re.as_ptr(),
                im.as_ptr(),
                &mut num_cells,
                mode_a.as_mut_ptr(),
                mode_b.as_mut_ptr(),
                theta.as_mut_ptr(),
                phi.as_mut_ptr(),
                diag.as_mut_ptr(),
                &mut fid,
            )
        };
        assert_eq!(code, 0);
        assert_eq!(num_cells, 6);
        assert!(fid > 0.9999);

        // Boson sampling
        let in_fock = [1usize, 1, 0, 0];
        let out_fock = [2usize, 0, 0, 0];
        let mut p_q = 0.0;
        let mut p_c = 0.0;
        let mut p_act = 0.0;

        let bs_code = unsafe {
            diff_photonic_boson_sampling(
                4,
                re.as_ptr(),
                im.as_ptr(),
                in_fock.as_ptr(),
                out_fock.as_ptr(),
                0.0,
                &mut p_q,
                &mut p_c,
                &mut p_act,
            )
        };
        assert_eq!(bs_code, 0);
        assert!((p_q - 0.1250).abs() < 1e-4);
        assert!((p_c - 0.0625).abs() < 1e-4);
    }

    #[test]
    fn test_c_abi_phase5_gaussian_and_sources() {
        // 1. Ring SFWM JSA C-ABI
        let mut omega_s = [0.0; 16];
        let mut omega_i = [0.0; 16];
        let mut jsi = [0.0; 256];
        let mut purity = 0.0;
        let mut schmidt_k = 0.0;

        let code_jsa = unsafe {
            diff_photonic_sfwm_ring_jsa(
                10.0e-6,
                1550.0e-9,
                30_000.0,
                0.8e-12,
                16,
                4.0,
                omega_s.as_mut_ptr(),
                omega_i.as_mut_ptr(),
                jsi.as_mut_ptr(),
                &mut purity,
                &mut schmidt_k,
            )
        };
        assert_eq!(code_jsa, 0);
        assert!(purity > 0.80);
        assert!(schmidt_k >= 1.0);

        // 2. Gaussian State C-ABI
        let state_ptr = unsafe { diff_photonic_gaussian_state_create(2) };
        assert!(!state_ptr.is_null());

        let code_sq = unsafe { diff_photonic_gaussian_state_two_mode_squeeze(state_ptr, 0, 1, 0.65, 0.0) };
        assert_eq!(code_sq, 0);

        let mut prob_00 = 0.0;
        let fock_00 = [0usize, 0];
        let code_gbs0 = unsafe { diff_photonic_gbs_hafnian_prob(state_ptr, fock_00.as_ptr(), &mut prob_00) };
        assert_eq!(code_gbs0, 0);
        assert!((prob_00 - 0.67319).abs() < 1e-4);

        let mut prob_11 = 0.0;
        let fock_11 = [1usize, 1];
        let code_gbs1 = unsafe { diff_photonic_gbs_hafnian_prob(state_ptr, fock_11.as_ptr(), &mut prob_11) };
        assert_eq!(code_gbs1, 0);
        assert!((prob_11 - 0.22000).abs() < 1e-4);

        unsafe { diff_photonic_gaussian_state_free(state_ptr) };

        // 3. Wigner single-photon Fock state C-ABI
        let mut grid = [0.0; 25];
        let mut min_val = 0.0;
        let mut max_val = 0.0;
        let mut neg_vol = 0.0;
        let code_wig = unsafe {
            diff_photonic_wigner_fock(
                1,
                -2.0,
                2.0,
                -2.0,
                2.0,
                5,
                grid.as_mut_ptr(),
                &mut min_val,
                &mut max_val,
                &mut neg_vol,
            )
        };
        assert_eq!(code_wig, 0);
        assert!(min_val < 0.0);
        assert!(neg_vol > 0.0);
    }

    #[test]
    fn test_c_abi_phase6_eme_fdtd_inverse_and_spdc() {
        // 1. Displaced Coherent State Loop Hafnian via C-ABI
        let state_ptr = unsafe { diff_photonic_gaussian_state_create(1) };
        assert!(!state_ptr.is_null());
        assert_eq!(
            unsafe { diff_photonic_gaussian_state_displace(state_ptr, 0, 0.70, 0.40) },
            0
        );
        let mut p1 = 0.0;
        let f1 = [1usize];
        assert_eq!(unsafe { diff_photonic_gbs_hafnian_prob(state_ptr, f1.as_ptr(), &mut p1) }, 0);
        let mean_n: f64 = 0.70 * 0.70 + 0.40 * 0.40;
        let p1_exact = (-mean_n).exp() * mean_n;
        assert!((p1 - p1_exact).abs() < 1e-10);
        unsafe { diff_photonic_gaussian_state_free(state_ptr) };

        // 2. SPDC PPLN C-ABI
        let mut poling = 0.0;
        let mut jsi = [0.0; 256];
        let mut purity = 0.0;
        let mut k = 0.0;
        assert_eq!(
            unsafe {
                diff_photonic_spdc_ppln_jsa(
                    10e-3,
                    775e-9,
                    1.2e-12,
                    16,
                    8.0e12,
                    &mut poling,
                    jsi.as_mut_ptr(),
                    &mut purity,
                    &mut k,
                )
            },
            0
        );
        assert!(poling > 1e-6 && purity > 0.0 && purity <= 1.0);

        // 3. EME Taper C-ABI
        let mut trans = 0.0;
        let mut refl = 0.0;
        let mut phase = 0.0;
        let mut uerr = 0.0;
        assert_eq!(
            unsafe {
                diff_photonic_eme_taper(
                    1.55e-6, 15.0e-6, 0.45e-6, 1.10e-6, 2.80, 1.444, 10, 12,
                    &mut trans, &mut refl, &mut phase, &mut uerr,
                )
            },
            0
        );
        assert!(trans > 0.95 && uerr < 1e-10);

        // 4. FDTD Straight Waveguide C-ABI
        let mut dt_s = 0.0;
        let mut max_abs = 0.0;
        let mut flux = 0.0;
        assert_eq!(
            unsafe {
                diff_photonic_fdtd_straight_wg(
                    64, 56, 0.035e-6, 300, 1.55e-6, 0.45e-6, 2.80, 1.444,
                    &mut dt_s, &mut max_abs, &mut flux,
                )
            },
            0
        );
        assert!(dt_s > 0.0 && max_abs > 0.0 && flux > 0.0);
    }

    #[test]
    fn test_c_abi_phase7_workflows() {
        // 1. Conformal Euler vs Circular Bend Compare
        let (mut ct, mut et, mut cl, mut el, mut cx, mut ex) = (0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
        assert_eq!(
            unsafe {
                diff_photonic_euler_bend_compare(
                    1.55e-6, 2.2, 0.45e-6, 2.80, 1.444, 24, 10,
                    &mut ct, &mut et, &mut cl, &mut el, &mut cx, &mut ex,
                )
            },
            0
        );
        assert!(et > ct && el < cl);

        // 2. Lossy Heralded TMSV Wigner C-ABI
        let mut grid = [0.0f64; 31 * 31];
        let (mut w0, mut neg, mut ph) = (0.0, 0.0, 0.0);
        assert_eq!(
            unsafe {
                diff_photonic_heralded_wigner(
                    0.20, 0.90, 0.90, 1, 14, -3.5, 3.5, -3.5, 3.5, 31,
                    grid.as_mut_ptr(), &mut w0, &mut neg, &mut ph,
                )
            },
            0
        );
        assert!(w0 < -0.15 && neg > 0.1 && ph > 0.0);

        // 3. Kerr Bistability Hysteresis C-ABI
        let mut pw = [0.0f64; 82];
        let mut en = [0.0f64; 82];
        let (mut l_mid, mut u_mid, mut max_r) = (0.0, 0.0, 0.0);
        assert_eq!(
            unsafe {
                diff_photonic_kerr_bistability(
                    1.0, 0.5, 2.5, 1.0, 0.0, 7.0, 41, 0.05, 1500,
                    pw.as_mut_ptr(), en.as_mut_ptr(), &mut l_mid, &mut u_mid, &mut max_r,
                )
            },
            0
        );
        assert!(u_mid > l_mid + 0.5 && max_r < 5e-4);

        // 4. Multi-wavelength Lithography-Robust 1x2 Splitter C-ABI (fast smoke check)
        let extra = [1.53e-6, 1.57e-6];
        let (mut nt, mut ert, mut dt, mut wt, mut imb, mut bf) = (0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
        let mut pcnt = 0usize;
        assert_eq!(
            unsafe {
                diff_photonic_robust_splitter(
                    1.55e-6, extra.as_ptr(), extra.len(), 2, 0.14,
                    &mut nt, &mut ert, &mut dt, &mut wt, &mut imb, &mut bf, &mut pcnt,
                )
            },
            0
        );
        assert!(nt > 0.0 && wt >= 0.0 && pcnt > 0);
    }
}
