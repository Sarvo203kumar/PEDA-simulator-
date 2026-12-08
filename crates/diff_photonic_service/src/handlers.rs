//! Request Handlers for Photonic EDA REST API.

use crate::http::{HttpRequest, HttpResponse};
use crate::schemas::*;
use diff_photonic_circuit::{CircuitNetlist, CompiledCircuit, ComponentInstance, KerrCavityODE};
use diff_photonic_core::{Complex, MatrixC64, PhotonicError, Result};
use diff_photonic_models::{
    AllPassRingModel, CarrierDispersionPhaseShifter, CompactModel, DirectionalCouplerModel,
    MziModel, ThermoOpticPhaseShifter, WaveguideModel,
};
use diff_photonic_pdk::{PdkDrcEngine, PdkLvsEngine, PhotonicPdk, QpuMeshLayoutSynthesizer};
use diff_photonic_quantum::boson_sampling::BosonSampler;
use diff_photonic_quantum::clements::ClementsMesh;
use diff_photonic_quantum::gaussian::GaussianState;
use diff_photonic_quantum::hafnian::GaussianBosonSampler;
use diff_photonic_quantum::sources::{SfwmRingSource, SpdcWaveguideSource};
use diff_photonic_quantum::wigner::WignerEvaluator;
use diff_photonic_quantum::HongOuMandelEngine;
use diff_photonic_solvers::{
    AdjointTopologyOptimizer, DesignRegionBox, EmeSolver, FdtdConfig, FdtdMonitorSpec,
    FdtdSolver2D, FdtdSourceSpec, ModeSolver2D, MonitorAxis, TopologyOptimizerConfig,
};
use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};

static SERVER_START_TIME: AtomicU64 = AtomicU64::new(0);

pub fn init_server_time() {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    SERVER_START_TIME.store(now, Ordering::SeqCst);
}

/// GET /api/v1/health
pub fn handle_health(_req: &HttpRequest) -> HttpResponse {
    let start = SERVER_START_TIME.load(Ordering::SeqCst);
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    let uptime = now.saturating_sub(start);

    let resp = HealthResponse {
        status: "healthy".into(),
        service_name: "diff-photonic-service".into(),
        version: "0.1.0".into(),
        uptime_seconds: uptime,
        active_workers: 4,
    };
    HttpResponse::ok_json(&resp)
}

/// Helper: Instantiate compact model and get its port names.
fn build_model_and_ports(spec: &ComponentSpec) -> Result<(Box<dyn CompactModel>, Vec<String>)> {
    match spec.model_type.as_str() {
        "Waveguide" => {
            let length = spec.parameters.get("length_m").copied().unwrap_or(100.0e-6);
            let loss = spec
                .parameters
                .get("loss_db_per_cm")
                .copied()
                .unwrap_or(1.5);
            let wg = WaveguideModel::new(&spec.id, length).with_loss(loss);
            let ports = wg.port_names();
            Ok((Box::new(wg), ports))
        }
        "DirectionalCoupler" => {
            let split = spec
                .parameters
                .get("split_ratio")
                .copied()
                .unwrap_or(0.5);
            let loss = spec
                .parameters
                .get("insertion_loss_db")
                .copied()
                .unwrap_or(0.1);
            let lc = spec
                .parameters
                .get("coupling_length_m")
                .copied()
                .unwrap_or(50.0e-6);
            let l = lc * (2.0 / std::f64::consts::PI) * split.clamp(0.0, 1.0).sqrt().asin();
            let dc = DirectionalCouplerModel::new(&spec.id, l, lc).with_loss(loss);
            let ports = dc.port_names();
            Ok((Box::new(dc), ports))
        }
        "Ring" | "AllPassRing" => {
            let radius = spec
                .parameters
                .get("radius_m")
                .copied()
                .unwrap_or(10.0e-6);
            let k2 = spec
                .parameters
                .get("power_coupling")
                .copied()
                .unwrap_or(0.1);
            let loss = spec
                .parameters
                .get("loss_db_per_cm")
                .copied()
                .unwrap_or(1.5);
            let ring = AllPassRingModel::new(&spec.id, radius, k2).with_loss(loss);
            let ports = ring.port_names();
            Ok((Box::new(ring), ports))
        }
        "MZI" | "MachZehnder" => {
            let delta_l = spec
                .parameters
                .get("delta_length_m")
                .copied()
                .unwrap_or(50.0e-6);
            let mzi = MziModel::new(&spec.id, delta_l);
            let ports = mzi.port_names();
            Ok((Box::new(mzi), ports))
        }
        "ThermoOpticPhaseShifter" => {
            let p_pi = spec
                .parameters
                .get("p_pi_watts")
                .copied()
                .unwrap_or(0.020);
            let p = spec.parameters.get("power_watts").copied().unwrap_or(0.0);
            let ps = ThermoOpticPhaseShifter::new(&spec.id, p_pi).with_power(p);
            let ports = ps.port_names();
            Ok((Box::new(ps), ports))
        }
        "CarrierDispersionPhaseShifter" => {
            let length = spec.parameters.get("length_m").copied().unwrap_or(500.0e-6);
            let dne = spec.parameters.get("delta_ne_cm3").copied().unwrap_or(0.0);
            let dnh = spec.parameters.get("delta_nh_cm3").copied().unwrap_or(0.0);
            let ps = CarrierDispersionPhaseShifter::new(&spec.id, length).with_carriers(dne, dnh);
            let ports = ps.port_names();
            Ok((Box::new(ps), ports))
        }
        other => Err(PhotonicError::InvalidParameter {
            name: "model_type".into(),
            reason: format!("Unsupported component model_type: '{other}'"),
        }),
    }
}

/// POST /api/v1/circuits/compile
pub fn handle_compile(req: &HttpRequest) -> HttpResponse {
    let compile_req: CompileRequest = match serde_json::from_str(&req.body) {
        Ok(data) => data,
        Err(e) => return HttpResponse::bad_request(&format!("Invalid JSON body: {e}")),
    };

    let mut netlist = CircuitNetlist::new(&compile_req.circuit_name);
    let mut component_ports = HashMap::new();

    for comp in &compile_req.components {
        let (_model, ports) = match build_model_and_ports(comp) {
            Ok(res) => res,
            Err(e) => return HttpResponse::bad_request(&format!("Component error: {e}")),
        };
        let instance = ComponentInstance::new(&comp.id, &comp.model_type, ports.clone());
        if let Err(e) = netlist.add_component(instance) {
            return HttpResponse::bad_request(&format!("Failed to add component '{}': {e}", comp.id));
        }
        component_ports.insert(comp.id.clone(), ports);
    }

    for conn in &compile_req.connections {
        if let Err(e) = netlist.connect(&conn.from, &conn.to) {
            return HttpResponse::bad_request(&format!("Failed to connect '{}' to '{}': {e}", conn.from, conn.to));
        }
    }

    for (i, ext_pin) in compile_req.external_ports.iter().enumerate() {
        let pin_name = format!("pin_{i}");
        if let Err(e) = netlist.expose_port(&pin_name, ext_pin) {
            return HttpResponse::bad_request(&format!("Failed to expose port '{}': {e}", ext_pin));
        }
    }

    let compiled = match CompiledCircuit::compile(&netlist, &component_ports) {
        Ok(c) => c,
        Err(e) => return HttpResponse::internal_error(&format!("Circuit compilation failed: {e}")),
    };

    let resp = CompileResponse {
        success: true,
        circuit_name: compile_req.circuit_name,
        num_components: compile_req.components.len(),
        num_internal_connections: compile_req.connections.len(),
        external_ports: compiled.external_names.clone(),
        s_matrix_dim: compiled.external_names.len(),
    };

    HttpResponse::ok_json(&resp)
}

/// POST /api/v1/simulate/wavelength_sweep
pub fn handle_wavelength_sweep(req: &HttpRequest) -> HttpResponse {
    let sweep_req: SweepRequest = match serde_json::from_str(&req.body) {
        Ok(data) => data,
        Err(e) => return HttpResponse::bad_request(&format!("Invalid JSON body: {e}")),
    };

    let mut netlist = CircuitNetlist::new(&sweep_req.circuit.circuit_name);
    let mut models: Vec<Box<dyn CompactModel>> = Vec::new();
    let mut component_ports = HashMap::new();

    for comp in &sweep_req.circuit.components {
        let (model, ports) = match build_model_and_ports(comp) {
            Ok(res) => res,
            Err(e) => return HttpResponse::bad_request(&format!("Component error: {e}")),
        };
        let instance = ComponentInstance::new(&comp.id, &comp.model_type, ports.clone());
        if let Err(e) = netlist.add_component(instance) {
            return HttpResponse::bad_request(&format!("Add component error: {e}"));
        }
        component_ports.insert(comp.id.clone(), ports);
        models.push(model);
    }

    for conn in &sweep_req.circuit.connections {
        if let Err(e) = netlist.connect(&conn.from, &conn.to) {
            return HttpResponse::bad_request(&format!("Connection error: {e}"));
        }
    }

    for (i, ext_pin) in sweep_req.circuit.external_ports.iter().enumerate() {
        let pin_name = format!("pin_{i}");
        if let Err(e) = netlist.expose_port(&pin_name, ext_pin) {
            return HttpResponse::bad_request(&format!("Expose port error: {e}"));
        }
    }

    let compiled = match CompiledCircuit::compile(&netlist, &component_ports) {
        Ok(c) => c,
        Err(e) => return HttpResponse::internal_error(&format!("Compile error: {e}")),
    };

    let n_pts = sweep_req.num_points.max(2);
    let l_start = sweep_req.wavelength_start_m;
    let l_stop = sweep_req.wavelength_stop_m;
    let d_l = (l_stop - l_start) / (n_pts - 1) as f64;

    let wavelengths: Vec<f64> = (0..n_pts).map(|i| l_start + i as f64 * d_l).collect();
    let num_ext = compiled.external_names.len();

    let mut transmission_map: HashMap<String, Vec<f64>> = HashMap::new();
    let mut phase_map: HashMap<String, Vec<f64>> = HashMap::new();
    let mut loss_map: HashMap<String, Vec<f64>> = HashMap::new();

    for &wl in &wavelengths {
        let mut comp_s_map = HashMap::new();
        for (i, comp) in sweep_req.circuit.components.iter().enumerate() {
            let s_mat = match models[i].evaluate_s(wl) {
                Ok(s) => s.matrix,
                Err(e) => return HttpResponse::internal_error(&format!("Model eval error: {e}")),
            };
            comp_s_map.insert(comp.id.clone(), s_mat);
        }

        let s_circuit = match compiled.solve(&comp_s_map, wl) {
            Ok(s) => s,
            Err(e) => return HttpResponse::internal_error(&format!("Schur solve error: {e}")),
        };

        for r in 0..num_ext {
            for c in 0..num_ext {
                let key = format!("{}->{}", compiled.external_names[c], compiled.external_names[r]);
                let s_val = s_circuit.matrix.get(r, c);
                let power = s_val.norm_sqr();
                let phase = s_val.im.atan2(s_val.re);
                let loss_db = if power > 1e-15 { -10.0 * power.log10() } else { 150.0 };

                transmission_map.entry(key.clone()).or_default().push(power);
                phase_map.entry(key.clone()).or_default().push(phase);
                loss_map.entry(key).or_default().push(loss_db);
            }
        }
    }

    let resp = SweepResponse {
        circuit_name: sweep_req.circuit.circuit_name,
        wavelengths_m: wavelengths,
        external_ports: compiled.external_names,
        transmission_power: transmission_map,
        phase_radians: phase_map,
        loss_db: loss_map,
    };

    HttpResponse::ok_json(&resp)
}

/// POST /api/v1/simulate/monte_carlo
pub fn handle_monte_carlo(req: &HttpRequest) -> HttpResponse {
    let mc_req: MonteCarloRequest = match serde_json::from_str(&req.body) {
        Ok(data) => data,
        Err(e) => return HttpResponse::bad_request(&format!("Invalid JSON body: {e}")),
    };

    let n_trials = mc_req.num_trials.max(1);
    let mut values_per_port_pair: HashMap<String, Vec<f64>> = HashMap::new();

    // Deterministic pseudo-random Gaussian sequence
    let mut seed = 123456789u64;
    let mut next_rand = || -> f64 {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        let u = ((seed >> 32) as u32 as f64) / 4294967296.0;
        u.clamp(1e-12, 1.0 - 1e-12)
    };

    for _trial in 0..n_trials {
        let u1 = next_rand();
        let u2 = next_rand();
        let g1 = (-2.0 * u1.ln()).sqrt() * (2.0 * std::f64::consts::PI * u2).cos();

        // Perturb circuit parameters for this trial
        let mut perturbed_circuit = mc_req.circuit.clone();
        for comp in &mut perturbed_circuit.components {
            if let Some(l) = comp.parameters.get_mut("length_m") {
                *l += g1 * mc_req.length_std_dev_m;
            }
            if let Some(dl) = comp.parameters.get_mut("delta_length_m") {
                *dl += g1 * mc_req.length_std_dev_m;
            }
        }

        // Build netlist
        let mut netlist = CircuitNetlist::new(&perturbed_circuit.circuit_name);
        let mut models = Vec::new();
        let mut component_ports = HashMap::new();

        for comp in &perturbed_circuit.components {
            let (model, ports) = match build_model_and_ports(comp) {
                Ok(res) => res,
                Err(e) => return HttpResponse::bad_request(&format!("Component error: {e}")),
            };
            let instance = ComponentInstance::new(&comp.id, &comp.model_type, ports.clone());
            let _ = netlist.add_component(instance);
            component_ports.insert(comp.id.clone(), ports);
            models.push(model);
        }

        for conn in &perturbed_circuit.connections {
            let _ = netlist.connect(&conn.from, &conn.to);
        }

        for (i, ext_pin) in perturbed_circuit.external_ports.iter().enumerate() {
            let pin_name = format!("pin_{i}");
            let _ = netlist.expose_port(&pin_name, ext_pin);
        }

        let compiled = match CompiledCircuit::compile(&netlist, &component_ports) {
            Ok(c) => c,
            Err(e) => return HttpResponse::internal_error(&format!("Compilation error: {e}")),
        };

        let mut comp_s_map = HashMap::new();
        for (i, comp) in perturbed_circuit.components.iter().enumerate() {
            if let Ok(s) = models[i].evaluate_s(mc_req.wavelength_m) {
                comp_s_map.insert(comp.id.clone(), s.matrix);
            }
        }

        if let Ok(s_circuit) = compiled.solve(&comp_s_map, mc_req.wavelength_m) {
            let num_ext = compiled.external_names.len();
            for r in 0..num_ext {
                for c in 0..num_ext {
                    let key = format!("{}->{}", compiled.external_names[c], compiled.external_names[r]);
                    let power = s_circuit.matrix.get(r, c).norm_sqr();
                    values_per_port_pair.entry(key).or_default().push(power);
                }
            }
        }
    }

    let mut mean_map = HashMap::new();
    let mut std_map = HashMap::new();
    let mut p5_map = HashMap::new();
    let mut p95_map = HashMap::new();

    for (key, mut vals) in values_per_port_pair {
        let count = vals.len() as f64;
        let mean = vals.iter().sum::<f64>() / count;
        let var = vals.iter().map(|&v| (v - mean).powi(2)).sum::<f64>() / count;
        let std_dev = var.sqrt();

        vals.sort_by(|a, b| a.partial_cmp(b).unwrap());
        let idx_5 = ((vals.len() as f64 * 0.05).round() as usize).min(vals.len() - 1);
        let idx_95 = ((vals.len() as f64 * 0.95).round() as usize).min(vals.len() - 1);

        mean_map.insert(key.clone(), mean);
        std_map.insert(key.clone(), std_dev);
        p5_map.insert(key.clone(), vals[idx_5]);
        p95_map.insert(key, vals[idx_95]);
    }

    let resp = MonteCarloResponse {
        circuit_name: mc_req.circuit.circuit_name,
        num_trials: n_trials,
        mean_transmission: mean_map,
        std_dev_transmission: std_map,
        percentile_5th: p5_map,
        percentile_95th: p95_map,
    };

    HttpResponse::ok_json(&resp)
}

/// POST /api/v1/solvers/mode
pub fn handle_mode_solver(req: &HttpRequest) -> HttpResponse {
    let mode_req: ModeSolverRequest = match serde_json::from_str(&req.body) {
        Ok(data) => data,
        Err(e) => return HttpResponse::bad_request(&format!("Invalid JSON: {e}")),
    };

    let solver = ModeSolver2D::new(
        mode_req.wavelength_m,
        mode_req.width_um * 1e-6,
        mode_req.height_um * 1e-6,
        mode_req.n_core,
        mode_req.n_clad,
        mode_req.n_clad,
    );

    let mode = match solver.solve_fundamental_te() {
        Ok(p) => p,
        Err(e) => return HttpResponse::internal_error(&format!("Mode solver failed: {e}")),
    };

    let k0 = 2.0 * std::f64::consts::PI / mode_req.wavelength_m;
    let beta = k0 * mode.effective_index;

    let resp = ModeSolverResponse {
        n_eff: mode.effective_index,
        confinement_factor: mode.confinement_factor,
        group_index: mode.group_index,
        propagation_constant_beta: beta,
    };

    HttpResponse::ok_json(&resp)
}

/// POST /api/v1/quantum/hom
pub fn handle_hom(req: &HttpRequest) -> HttpResponse {
    let hom_req: HomRequest = match serde_json::from_str(&req.body) {
        Ok(data) => data,
        Err(e) => return HttpResponse::bad_request(&format!("Invalid JSON: {e}")),
    };

    let eta = hom_req.split_ratio.clamp(0.0, 1.0);
    let t = (1.0 - eta).sqrt();
    let r = eta.sqrt();
    let mut u = MatrixC64::zeros(2, 2);
    u.set(0, 0, Complex::new(t, 0.0));
    u.set(0, 1, Complex::new(0.0, r));
    u.set(1, 0, Complex::new(0.0, r));
    u.set(1, 1, Complex::new(t, 0.0));

    let tau_ps = hom_req.coherence_time_seconds * 1e12;
    let max_ps = hom_req.max_delay_seconds * 1e12;
    let n_pts = hom_req.num_delay_points.max(3);

    let dip = HongOuMandelEngine::simulate_dip(
        &u,
        tau_ps,
        hom_req.distinguishability,
        (-max_ps, max_ps),
        n_pts,
    );

    let delays_seconds: Vec<f64> = dip.delays_ps.iter().map(|&ps| ps * 1e-12).collect();

    let p_min = dip.p_coinc_zero_delay;
    let p_max = dip.p_coinc_infinite_delay;

    let resp = HomResponse {
        delays_seconds,
        coincidence_probabilities: dip.coincidence_curve,
        hom_visibility: dip.visibility,
        p_min,
        p_max,
    };

    HttpResponse::ok_json(&resp)
}

/// POST /api/v1/simulate/electro_optic
pub fn handle_electro_optic(req: &HttpRequest) -> HttpResponse {
    let eo_req: ElectroOpticRequest = match serde_json::from_str(&req.body) {
        Ok(data) => data,
        Err(e) => return HttpResponse::bad_request(&format!("Invalid JSON: {e}")),
    };

    let mzm = diff_photonic_electro_opt::ElectroOpticMziModulator::new(eo_req.active_length_m)
        .with_dc_heater_power(eo_req.heater_power_watts);

    let n = eo_req.time_span_seconds.len();
    let a_in = eo_req.optical_input_power_watts.max(0.0).sqrt();
    let opt_in = vec![diff_photonic_electro_opt::OptPotential::new(a_in, 0.0); n];

    let result = mzm.simulate_transient(
        &eo_req.time_span_seconds,
        &eo_req.voltage_waveform_volts,
        eo_req.wavelength_m,
        &opt_in,
    );

    let resp = ElectroOpticResponse {
        time_seconds: result.time_seconds,
        voltage_volts: result.voltage_volts,
        optical_power_bar_watts: result.optical_power_bar_watts,
        optical_power_cross_watts: result.optical_power_cross_watts,
        extinction_ratio_db: result.extinction_ratio_db,
    };

    HttpResponse::ok_json(&resp)
}

/// Helper: Reconstruct a complex matrix from real and imaginary 2D vectors.
fn matrix_from_re_im(re: &[Vec<f64>], im: &[Vec<f64>]) -> Result<MatrixC64> {
    let rows = re.len();
    if rows == 0 {
        return Err(PhotonicError::InvalidParameter {
            name: "matrix".into(),
            reason: "Empty matrix rows".into(),
        });
    }
    let cols = re[0].len();
    if im.len() != rows {
        return Err(PhotonicError::DimensionMismatch {
            expected: rows,
            found: im.len(),
        });
    }
    let mut mat = MatrixC64::zeros(rows, cols);
    for r in 0..rows {
        if re[r].len() != cols || im[r].len() != cols {
            return Err(PhotonicError::DimensionMismatch {
                expected: cols,
                found: re[r].len(),
            });
        }
        for c in 0..cols {
            mat.set(r, c, Complex::new(re[r][c], im[r][c]));
        }
    }
    Ok(mat)
}

/// POST /api/v1/quantum/clements/decompose
pub fn handle_clements_decompose(req: &HttpRequest) -> HttpResponse {
    let decomp_req: ClementsDecomposeRequest = match serde_json::from_str(&req.body) {
        Ok(data) => data,
        Err(e) => return HttpResponse::bad_request(&format!("Invalid JSON: {e}")),
    };

    let target = match matrix_from_re_im(&decomp_req.matrix_re, &decomp_req.matrix_im) {
        Ok(m) => m,
        Err(e) => return HttpResponse::bad_request(&format!("Invalid matrix dimensions: {e}")),
    };

    let mesh = match ClementsMesh::decompose(&target) {
        Ok(m) => m,
        Err(e) => return HttpResponse::bad_request(&format!("Decomposition failed: {e}")),
    };

    let fidelity = mesh.evaluate_fidelity(&target);
    let cells: Vec<MziCellDto> = mesh
        .cells
        .iter()
        .map(|c| MziCellDto {
            mode_a: c.mode_a,
            mode_b: c.mode_b,
            theta_rad: c.theta_rad,
            phi_rad: c.phi_rad,
        })
        .collect();

    let resp = ClementsDecomposeResponse {
        num_modes: mesh.num_modes,
        num_cells: mesh.num_cells(),
        initial_fidelity: fidelity,
        cells,
        diagonal_phases: mesh.diagonal_phases,
    };

    HttpResponse::ok_json(&resp)
}

/// POST /api/v1/quantum/boson_sampling
pub fn handle_boson_sampling(req: &HttpRequest) -> HttpResponse {
    let bs_req: BosonSamplingRequest = match serde_json::from_str(&req.body) {
        Ok(data) => data,
        Err(e) => return HttpResponse::bad_request(&format!("Invalid JSON: {e}")),
    };

    let u = match matrix_from_re_im(&bs_req.matrix_re, &bs_req.matrix_im) {
        Ok(m) => m,
        Err(e) => return HttpResponse::bad_request(&format!("Invalid matrix dimensions: {e}")),
    };

    let sampler = BosonSampler::new(u.rows).with_distinguishability(bs_req.distinguishability);
    let actual_prob = match sampler.transition_probability(&u, &bs_req.input_fock, &bs_req.output_fock) {
        Ok(p) => p,
        Err(e) => return HttpResponse::bad_request(&format!("Sampling calculation failed: {e}")),
    };

    let p_quantum = BosonSampler::new(u.rows)
        .transition_probability(&u, &bs_req.input_fock, &bs_req.output_fock)
        .unwrap_or(0.0);

    let p_classical = BosonSampler::new(u.rows)
        .with_distinguishability(1.0)
        .transition_probability(&u, &bs_req.input_fock, &bs_req.output_fock)
        .unwrap_or(0.0);

    let enhancement = if p_classical > 1e-15 {
        p_quantum / p_classical
    } else if p_quantum > 1e-15 {
        f64::INFINITY
    } else {
        1.0
    };

    let resp = BosonSamplingResponse {
        quantum_probability: p_quantum,
        classical_probability: p_classical,
        actual_probability: actual_prob,
        quantum_bunching_enhancement: enhancement,
    };

    HttpResponse::ok_json(&resp)
}

/// POST /api/v1/pdk/synthesize
pub fn handle_pdk_synthesize(req: &HttpRequest) -> HttpResponse {
    let pdk_req: PdkSynthesizeRequest = match serde_json::from_str(&req.body) {
        Ok(data) => data,
        Err(e) => return HttpResponse::bad_request(&format!("Invalid JSON: {e}")),
    };

    let pdk = match pdk_req.foundry.to_lowercase().as_str() {
        "siepic" | "siepicubc" | "ubc" => PhotonicPdk::siepic_ubc(),
        "aim" | "aimphotonics" => PhotonicPdk::aim_photonics(),
        "gf" | "gffotonix" | "globalfoundries" => PhotonicPdk::gf_fotonix(),
        _ => PhotonicPdk::siepic_ubc(),
    };

    let target = match matrix_from_re_im(&pdk_req.matrix_re, &pdk_req.matrix_im) {
        Ok(m) => m,
        Err(e) => return HttpResponse::bad_request(&format!("Invalid matrix dimensions: {e}")),
    };

    let mesh = match ClementsMesh::decompose(&target) {
        Ok(m) => m,
        Err(e) => return HttpResponse::bad_request(&format!("Decomposition failed: {e}")),
    };

    let synth = QpuMeshLayoutSynthesizer::new(pdk.clone());
    let (mut gds, placed_cells, ext_pins) = synth.synthesize(&mesh, "CLEMENTS_QPU_MESH");

    let drc_engine = PdkDrcEngine::new(&pdk);
    let drc_report = drc_engine.verify_drc(&placed_cells);

    let schematic_netlist = mesh.to_circuit_netlist("clements_schematic");
    let lvs_engine = PdkLvsEngine::new();
    let lvs_res = lvs_engine.verify_lvs("clements_extracted", &placed_cells, &ext_pins, &schematic_netlist);

    let gds_bytes = gds.finalize();

    let resp = PdkSynthesizeResponse {
        foundry: format!("{:?}", pdk.foundry),
        num_cells: placed_cells.len(),
        gds_num_bytes: gds_bytes.len(),
        drc_clean: drc_report.is_clean,
        drc_violations: drc_report.violations.len(),
        lvs_clean: lvs_res.is_ok(),
    };

    HttpResponse::ok_json(&resp)
}

/// POST /api/v1/quantum/sources/sfwm_ring
pub fn handle_sfwm_ring(req: &HttpRequest) -> HttpResponse {
    let sfwm_req: SfwmRingRequest = match serde_json::from_str(&req.body) {
        Ok(data) => data,
        Err(e) => return HttpResponse::bad_request(&format!("Invalid JSON: {e}")),
    };

    let source = SfwmRingSource::new(sfwm_req.radius_m, sfwm_req.pump_wavelength_m)
        .with_q_factor(sfwm_req.q_factor)
        .with_pulse_duration(sfwm_req.pulse_duration_s);

    let jsa = source.compute_jsa(sfwm_req.num_points, sfwm_req.span_linewidths);
    let jsi = jsa.joint_spectral_intensity();

    let resp = SfwmRingResponse {
        success: true,
        spectral_purity: jsa.spectral_purity,
        schmidt_number_k: jsa.schmidt_number_k,
        omega_s: jsa.omega_s,
        omega_i: jsa.omega_i,
        jsi,
    };
    HttpResponse::ok_json(&resp)
}

/// POST /api/v1/quantum/gaussian/gbs
pub fn handle_gbs(req: &HttpRequest) -> HttpResponse {
    let gbs_req: GbsRequest = match serde_json::from_str(&req.body) {
        Ok(data) => data,
        Err(e) => return HttpResponse::bad_request(&format!("Invalid JSON: {e}")),
    };

    let mut state = GaussianState::vacuum(gbs_req.num_modes);
    for sq in &gbs_req.single_squeezing {
        if sq.mode < state.num_modes {
            state.apply_squeezing(sq.mode, sq.r, sq.theta);
        }
    }
    for tms in &gbs_req.two_mode_squeezing {
        if tms.mode_a < state.num_modes && tms.mode_b < state.num_modes && tms.mode_a != tms.mode_b {
            state.apply_two_mode_squeezing(tms.mode_a, tms.mode_b, tms.r, tms.theta);
        }
    }
    for (mode, &(re, im)) in gbs_req.displacements.iter().enumerate() {
        if mode < state.num_modes {
            state.displace(mode, Complex::new(re, im));
        }
    }

    let p_haf = if !gbs_req.fock_counts.is_empty() && gbs_req.fock_counts.len() == state.num_modes {
        GaussianBosonSampler::probability(&state, &gbs_req.fock_counts)
    } else {
        0.0
    };

    let p_thresh = if !gbs_req.clicks.is_empty() && gbs_req.clicks.len() == state.num_modes {
        GaussianBosonSampler::threshold_probability(&state, &gbs_req.clicks)
    } else {
        0.0
    };

    let resp = GbsResponse {
        success: true,
        hafnian_probability: p_haf,
        threshold_probability: p_thresh,
        covariance_matrix: state.cov,
    };
    HttpResponse::ok_json(&resp)
}

/// POST /api/v1/quantum/wigner
pub fn handle_wigner(req: &HttpRequest) -> HttpResponse {
    let w_req: WignerRequest = match serde_json::from_str(&req.body) {
        Ok(data) => data,
        Err(e) => return HttpResponse::bad_request(&format!("Invalid JSON: {e}")),
    };

    let grid = match w_req.state_type.to_lowercase().as_str() {
        "fock" => WignerEvaluator::evaluate_fock_state(
            w_req.fock_n,
            w_req.x_min,
            w_req.x_max,
            w_req.p_min,
            w_req.p_max,
            w_req.num_points,
        ),
        "cat" => WignerEvaluator::evaluate_cat_state(
            w_req.cat_alpha,
            w_req.cat_sign,
            w_req.x_min,
            w_req.x_max,
            w_req.p_min,
            w_req.p_max,
            w_req.num_points,
        ),
        _ => WignerEvaluator::evaluate_gaussian_mode(
            &GaussianState::vacuum(1),
            0,
            w_req.x_min,
            w_req.x_max,
            w_req.p_min,
            w_req.p_max,
            w_req.num_points,
        ),
    };

    let resp = WignerResponse {
        success: true,
        min_value: grid.min_value,
        max_value: grid.max_value,
        negativity_volume: grid.negativity_volume,
        x: grid.x,
        p: grid.p,
        values: grid.values,
    };
    HttpResponse::ok_json(&resp)
}

/// POST /api/v1/photon-eda/bridge-eval
pub fn handle_photon_eda_bridge_eval(req: &HttpRequest) -> HttpResponse {
    use electro_photonic_bridge::{
        ConversionModel, CouplingMode, CrossDomainSignalRegistry, ElectroPhotonicBridge,
    };
    use sim_core::logic4::Logic4Val;

    #[derive(serde::Deserialize)]
    #[serde(default)]
    struct BridgeEvalReq {
        dac0_aval: u64,
        dac0_bval: u64,
        dac1_aval: u64,
        dac1_bval: u64,
        wavelength_m: f64,
    }
    impl Default for BridgeEvalReq {
        fn default() -> Self {
            Self {
                dac0_aval: 18_536,
                dac0_bval: 0,
                dac1_aval: 0,
                dac1_bval: 0,
                wavelength_m: 1.55e-6,
            }
        }
    }

    let parsed: BridgeEvalReq = if req.body.trim().is_empty() {
        BridgeEvalReq::default()
    } else {
        serde_json::from_str(&req.body).unwrap_or_default()
    };

    let mut reg = CrossDomainSignalRegistry::new();
    let conv = ConversionModel::ThermoOpticDac {
        dac_bits: 16,
        v_ref: 5.0,
        resistance_ohm: 100.0,
        p_pi_watts: 0.020,
    };
    reg.bind_hdl_to_photonic("rest.heater_dac_0", 0, conv.clone());
    reg.bind_hdl_to_photonic("rest.heater_dac_1", 1, conv);
    reg.bind_photonic_to_hdl(0, "rest.det_out_0");
    let mut bridge = ElectroPhotonicBridge::new(reg, CouplingMode::EventDriven, 2);

    let mut regs = HashMap::new();
    regs.insert(
        "rest.heater_dac_0".into(),
        Logic4Val::new(parsed.dac0_aval, parsed.dac0_bval),
    );
    regs.insert(
        "rest.heater_dac_1".into(),
        Logic4Val::new(parsed.dac1_aval, parsed.dac1_bval),
    );
    let out = match bridge.step_co_sim(1_000_000, &regs, parsed.wavelength_m, &[1, 0], 0.5, true) {
        Some(o) => o,
        None => return HttpResponse::internal_error("Co-simulation bridge returned None"),
    };
    let bar_t = out.snapshot.transmission_matrix.get(0, 0).norm_sqr();
    let cross_t = out.snapshot.transmission_matrix.get(1, 0).norm_sqr();
    HttpResponse::ok_json(&serde_json::json!({
        "success": true,
        "bar_transmission": bar_t,
        "cross_transmission": cross_t,
        "is_unknown_x": out.snapshot.is_unknown_x,
        "phase_angles_rad": out.snapshot.phase_angles_rad,
    }))
}

/// POST /api/v1/photon-eda/signoff
pub fn handle_photon_eda_signoff(req: &HttpRequest) -> HttpResponse {
    use electro_photonic_bridge::{TargetUnitaryPreset, UnifiedSignoffEngine};

    #[derive(serde::Deserialize, Default)]
    #[serde(default)]
    struct SignoffReq {
        preset: String,
    }
    let parsed: SignoffReq = if req.body.trim().is_empty() {
        SignoffReq::default()
    } else {
        serde_json::from_str(&req.body).unwrap_or_default()
    };
    let preset = TargetUnitaryPreset::from_str_loose(&parsed.preset)
        .unwrap_or(TargetUnitaryPreset::Qft4);
    match UnifiedSignoffEngine::run_full_signoff(preset, None) {
        Ok(rep) => HttpResponse::ok_json(&serde_json::json!({
            "success": true,
            "overall_signoff_passed": rep.overall_signoff_passed,
            "tapeout_approved": rep.pre_silicon_signoff.tapeout_approved,
            "gates_count": rep.pre_silicon_signoff.gates.len(),
            "ucis_toggle_coverage_pct": rep.ucis_toggle_coverage_pct,
            "qpu_hdl_fidelity": rep.qpu_report.verified_hdl_fidelity,
            "qec_mwpm_success": rep.qec.mwpm_success,
            "cpo_locked": rep.cpo.cpo_locked,
            "onn_loss_reduced": rep.neuromorphic.loss_reduced,
        })),
        Err(e) => HttpResponse::internal_error(&e),
    }
}

/// POST /api/v1/photon-eda/research
pub fn handle_photon_eda_research(_req: &HttpRequest) -> HttpResponse {
    use electro_photonic_bridge::ResearchEngine;

    match ResearchEngine::run_all_research_tracks() {
        Ok(rep) => HttpResponse::ok_json(&rep),
        Err(e) => HttpResponse::internal_error(&e),
    }
}

/// POST /api/v1/photon-eda/ultra
pub fn handle_photon_eda_ultra(req: &HttpRequest) -> HttpResponse {
    use ultra_sim::UltraEvidenceSuite;

    #[derive(serde::Deserialize, Default)]
    #[serde(default)]
    struct UltraReq {
        out_dir: String,
        quick_bench: bool,
    }
    let parsed: UltraReq = if req.body.trim().is_empty() {
        UltraReq::default()
    } else {
        serde_json::from_str(&req.body).unwrap_or_default()
    };
    let dir = if parsed.out_dir.is_empty() {
        std::env::temp_dir()
            .join("photon_eda_rest_ultra")
            .to_string_lossy()
            .into_owned()
    } else {
        parsed.out_dir
    };
    match UltraEvidenceSuite::run_and_emit(&dir, parsed.quick_bench) {
        Ok(rep) => HttpResponse::ok_json(&rep),
        Err(e) => HttpResponse::internal_error(&e),
    }
}

/// POST /api/v1/solvers/eme
pub fn handle_eme(req: &HttpRequest) -> HttpResponse {
    let eme_req: EmeRequest = match serde_json::from_str(&req.body) {
        Ok(data) => data,
        Err(e) => return HttpResponse::bad_request(&format!("Invalid JSON: {e}")),
    };
    let eme = EmeSolver::new(eme_req.wavelength_m, 3.0e-6, 56, eme_req.num_modes.max(2));
    let segs = EmeSolver::build_taper_segments(
        eme_req.total_length_m,
        eme_req.width_start_m,
        eme_req.width_end_m,
        eme_req.n_core,
        eme_req.n_clad,
        eme_req.num_slices.max(1),
    );
    match eme.solve(&segs) {
        Ok(res) => HttpResponse::ok_json(&EmeResponse {
            success: true,
            fundamental_transmission: res.fundamental_transmission,
            fundamental_reflection: res.fundamental_reflection,
            fundamental_phase_rad: res.fundamental_phase_rad,
            propagating_unitarity_error: res.propagating_unitarity_error,
        }),
        Err(e) => HttpResponse::internal_error(&format!("{e}")),
    }
}

/// POST /api/v1/solvers/fdtd
pub fn handle_fdtd(req: &HttpRequest) -> HttpResponse {
    let fdtd_req: FdtdRequest = match serde_json::from_str(&req.body) {
        Ok(data) => data,
        Err(e) => return HttpResponse::bad_request(&format!("Invalid JSON: {e}")),
    };
    let nx = fdtd_req.nx.max(48);
    let ny = fdtd_req.ny.max(48);
    let eps = FdtdSolver2D::build_straight_waveguide_eps(
        nx,
        ny,
        fdtd_req.dx_m,
        fdtd_req.core_width_m,
        fdtd_req.n_core,
        fdtd_req.n_clad,
    );
    let mut cfg = FdtdConfig::new(nx, ny, fdtd_req.dx_m, fdtd_req.wavelength_m, fdtd_req.num_steps);
    cfg.pml_cells = 14.min(nx / 4).min(ny / 4);
    let src = FdtdSourceSpec {
        x_idx: cfg.pml_cells + 4,
        y_center_idx: ny / 2,
        half_width_cells: 4.0,
        wavelength_m: fdtd_req.wavelength_m,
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
        Ok(res) => HttpResponse::ok_json(&FdtdResponse {
            success: true,
            dt_s: res.dt_s,
            max_field_abs: res.max_field_abs,
            guided_flux: res.monitor_flux[0].1,
        }),
        Err(e) => HttpResponse::internal_error(&format!("{e}")),
    }
}

/// POST /api/v1/solvers/inverse_design
pub fn handle_inverse_design(req: &HttpRequest) -> HttpResponse {
    let inv_req: InverseDesignRequest = match serde_json::from_str(&req.body) {
        Ok(data) => data,
        Err(e) => return HttpResponse::bad_request(&format!("Invalid JSON: {e}")),
    };
    let cfg = TopologyOptimizerConfig {
        nx: 72,
        ny: 72,
        dx_m: 0.040e-6,
        pml_cells: 16,
        num_steps: 440,
        wavelength_m: inv_req.wavelength_m,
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
        max_iters: inv_req.max_iters.clamp(1, 100),
        learning_rate: inv_req.learning_rate,
    };
    match AdjointTopologyOptimizer::optimize_90deg_bend(&cfg) {
        Ok(res) => HttpResponse::ok_json(&InverseDesignResponse {
            success: true,
            initial_transmission: res.initial_transmission,
            final_transmission: res.final_transmission,
            initial_objective: res.initial_objective,
            final_objective: res.final_objective,
            binary_fraction: res.binary_fraction,
            polygon_count: res.polygons_um.len(),
        }),
        Err(e) => HttpResponse::internal_error(&format!("{e}")),
    }
}

/// POST /api/v1/quantum/sources/spdc
pub fn handle_spdc(req: &HttpRequest) -> HttpResponse {
    let spdc_req: SpdcRequest = match serde_json::from_str(&req.body) {
        Ok(data) => data,
        Err(e) => return HttpResponse::bad_request(&format!("Invalid JSON: {e}")),
    };
    let source = SpdcWaveguideSource::ppln_default(spdc_req.length_m, spdc_req.pump_wavelength_m)
        .with_pulse_duration(spdc_req.pulse_duration_s);
    let jsa = source.compute_jsa(spdc_req.num_points.max(4), spdc_req.bandwidth_rad_s);
    let jsi = jsa.joint_spectral_intensity();
    HttpResponse::ok_json(&SpdcResponse {
        success: true,
        spectral_purity: jsa.spectral_purity,
        schmidt_number_k: jsa.schmidt_number_k,
        poling_period_m: source.poling_period_m,
        jsi,
    })
}

/// POST /api/v1/solvers/bend_compare
pub fn handle_bend_compare(req: &HttpRequest) -> HttpResponse {
    let b_req: BendCompareRequest = match serde_json::from_str(&req.body) {
        Ok(data) => data,
        Err(e) => return HttpResponse::bad_request(&format!("Invalid JSON: {e}")),
    };
    let eme = EmeSolver::new(b_req.wavelength_m, 3.0e-6, 56, b_req.num_modes.max(4));
    match eme.compare_circular_vs_euler_bend(
        b_req.eff_radius_um,
        b_req.core_width_m,
        b_req.n_core,
        b_req.n_clad,
        b_req.num_bend_slices.max(6),
    ) {
        Ok(cmp) => HttpResponse::ok_json(&BendCompareResponse {
            success: true,
            effective_radius_um: cmp.effective_radius_um,
            circular_transmission: cmp.circular_transmission,
            euler_transmission: cmp.euler_transmission,
            circular_loss_db: cmp.circular_loss_db,
            euler_loss_db: cmp.euler_loss_db,
            circular_higher_order_crosstalk: cmp.circular_higher_order_crosstalk,
            euler_higher_order_crosstalk: cmp.euler_higher_order_crosstalk,
        }),
        Err(e) => HttpResponse::internal_error(&format!("{e}")),
    }
}

/// POST /api/v1/solvers/robust_splitter
pub fn handle_robust_splitter(req: &HttpRequest) -> HttpResponse {
    let r_req: RobustSplitterRequest = match serde_json::from_str(&req.body) {
        Ok(data) => data,
        Err(e) => return HttpResponse::bad_request(&format!("Invalid JSON: {e}")),
    };
    let cfg = TopologyOptimizerConfig {
        nx: 72,
        ny: 72,
        dx_m: 0.040e-6,
        pml_cells: 16,
        num_steps: 440,
        wavelength_m: r_req.wavelength_m,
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
        max_iters: r_req.max_iters.clamp(1, 100),
        learning_rate: r_req.learning_rate,
    };
    match AdjointTopologyOptimizer::optimize_robust_1x2_splitter(&cfg, &r_req.extra_wavelengths_m) {
        Ok(res) => HttpResponse::ok_json(&RobustSplitterResponse {
            success: true,
            wavelengths_m: res.wavelengths_m,
            nominal_total_transmission: res.nominal_total_transmission,
            eroded_total_transmission: res.eroded_total_transmission,
            dilated_total_transmission: res.dilated_total_transmission,
            worst_corner_transmission: res.worst_corner_transmission,
            channel_imbalance_pct: res.channel_imbalance_pct,
            binary_fraction: res.binary_fraction,
            polygon_count: res.polygons_um.len(),
        }),
        Err(e) => HttpResponse::internal_error(&format!("{e}")),
    }
}

/// POST /api/v1/quantum/heralded_wigner
pub fn handle_heralded_wigner(req: &HttpRequest) -> HttpResponse {
    let w_req: HeraldedWignerRequest = match serde_json::from_str(&req.body) {
        Ok(data) => data,
        Err(e) => return HttpResponse::bad_request(&format!("Invalid JSON: {e}")),
    };
    let res = WignerEvaluator::heralded_tmsv_wigner(
        w_req.r_squeeze,
        w_req.eta_signal,
        w_req.eta_idler,
        w_req.herald_photons,
        w_req.n_cutoff,
        w_req.x_min,
        w_req.x_max,
        w_req.p_min,
        w_req.p_max,
        w_req.num_points.max(5),
    );
    HttpResponse::ok_json(&HeraldedWignerResponse {
        success: true,
        heralding_probability: res.heralding_probability,
        origin_value: res.origin_value,
        negativity_volume: res.negativity_volume,
        signal_fock_distribution: res.signal_fock_distribution,
        grid: res.grid.values,
    })
}

/// POST /api/v1/simulate/kerr_bistability
pub fn handle_kerr_bistability(req: &HttpRequest) -> HttpResponse {
    let k_req: KerrBistabilityRequest = match serde_json::from_str(&req.body) {
        Ok(data) => data,
        Err(e) => return HttpResponse::bad_request(&format!("Invalid JSON: {e}")),
    };
    let kerr = KerrCavityODE::new(
        k_req.gamma_tot_rad_s,
        k_req.gamma_in_rad_s,
        k_req.detuning_rad_s,
        k_req.g_kerr_rad_s,
    );
    let res = kerr.evaluate_bistability_hysteresis(
        k_req.p_min,
        k_req.p_max,
        k_req.num_steps_per_direction.max(4),
        k_req.dt,
        k_req.settle_steps_per_point.max(10),
    );
    HttpResponse::ok_json(&KerrBistabilityResponse {
        success: true,
        input_powers: res.input_powers,
        intracavity_energies: res.intracavity_energies,
        lower_branch_energy_at_mid: res.lower_branch_energy_at_mid,
        upper_branch_energy_at_mid: res.upper_branch_energy_at_mid,
        max_steady_residual: res.max_steady_residual,
    })
}
