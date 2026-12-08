//! Electro-Photonic Co-Simulation Bridge
//!
//! Converts digital HDL `Logic4Val` DAC registers -> analog heater voltages ->
//! thermo-optic phase shifts (with optional thermal cross-talk decoupling) ->
//! photonic S-matrix & multi-photon Fock state probabilities ->
//! SNSPD detector clicks back into digital `Logic4Val` HDL signals.

use crate::coupling::{CouplingMode, TemporalCoupler};
use crate::signal_registry::{ConversionModel, CrossDomainSignalRegistry, SignalBinding};
use diff_photonic_circuit::{CircuitNetlist, CompiledCircuit, ComponentInstance};
use diff_photonic_core::MatrixC64;
use diff_photonic_models::{CompactModel, DirectionalCouplerModel, ThermoOpticPhaseShifter};
use diff_photonic_quantum::{BosonSampler, MziCell, SnspdDetector};
use photon_eda_project::PhotonEdaProject;
use serde::{Deserialize, Serialize};
use sim_core::logic4::Logic4Val;
use std::collections::{BTreeMap, HashMap};

/// Output snapshot from one photonic domain evaluation step.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PhotonicSnapshot {
    pub wavelength_m: f64,
    pub heater_voltages_v: Vec<f64>,
    pub phase_angles_rad: Vec<f64>,
    pub effective_phases_rad: Vec<f64>,
    pub transmission_matrix: MatrixC64,
    pub fock_probabilities: BTreeMap<Vec<usize>, f64>,
    pub detector_click_probs: Vec<f64>,
    pub is_unknown_x: bool,
}

/// Complete output of a synchronized co-simulation step.
#[derive(Debug, Clone)]
pub struct CoSimStepOutput {
    pub time_fs: u64,
    pub snapshot: PhotonicSnapshot,
    pub detector_digital_outputs: HashMap<String, Logic4Val>,
}

/// Core co-simulation bridge between HDL discrete-event simulation and photonic/quantum physics.
pub struct ElectroPhotonicBridge {
    pub registry: CrossDomainSignalRegistry,
    pub coupler: TemporalCoupler,
    pub num_modes: usize,
    pub num_heaters: usize,
    pub thermal_crosstalk_coeff: f64,
    pub apply_crosstalk_in_forward: bool,
    pub default_p_pi_watts: f64,
    pub default_resistance_ohm: f64,
    pub default_dac_bits: u8,
    pub default_v_ref: f64,
    pub detector: SnspdDetector,
    pub last_snapshot: Option<PhotonicSnapshot>,
    pub physical_thermal_drift_rad: Vec<f64>,
    pub apply_physical_thermal_drift: bool,
    current_voltages: Vec<f64>,
    current_phases: Vec<f64>,
}

impl ElectroPhotonicBridge {
    pub fn new(
        registry: CrossDomainSignalRegistry,
        coupling_mode: CouplingMode,
        num_modes: usize,
    ) -> Self {
        let num_heaters = registry.num_heaters().max(2);
        Self {
            registry,
            coupler: TemporalCoupler::new(coupling_mode),
            num_modes: num_modes.max(2),
            num_heaters,
            thermal_crosstalk_coeff: 0.0,
            apply_crosstalk_in_forward: false,
            default_p_pi_watts: 0.020,
            default_resistance_ohm: 100.0,
            default_dac_bits: 16,
            default_v_ref: 5.0,
            detector: SnspdDetector::new(0.95, 1e-6, 15.0),
            last_snapshot: None,
            physical_thermal_drift_rad: vec![0.0; num_heaters],
            apply_physical_thermal_drift: false,
            current_voltages: vec![0.0; num_heaters],
            current_phases: vec![0.0; num_heaters],
        }
    }

    pub fn from_project(proj: &PhotonEdaProject) -> Result<Self, String> {
        let registry = CrossDomainSignalRegistry::from_project(proj)?;
        let mode = CouplingMode::from_spec(proj.bridge.coupling_mode, proj.bridge.interval_fs);
        let num_heaters = registry.num_heaters().max(2);
        let mut bridge = Self::new(registry, mode, proj.photonic.num_modes);
        bridge.num_heaters = num_heaters;
        bridge.current_voltages = vec![0.0; num_heaters];
        bridge.current_phases = vec![0.0; num_heaters];
        bridge.thermal_crosstalk_coeff = proj.bridge.thermal_crosstalk_coeff;
        bridge.default_p_pi_watts = proj.photonic.heater_p_pi_w;
        bridge.default_resistance_ohm = proj.photonic.heater_resistance_ohm;
        bridge.default_dac_bits = proj.photonic.dac_bits;
        bridge.default_v_ref = proj.photonic.dac_vref_v;
        bridge.detector = SnspdDetector::new(
            proj.bridge.detector_efficiency,
            proj.bridge.detector_dark_prob,
            15.0,
        );
        Ok(bridge)
    }

    /// Resize bridge optical modes and bind `heater_dac_0..num_heaters` dynamically.
    pub fn resize_heater_bindings(&mut self, top_module: &str, num_modes: usize, num_heaters: usize) {
        self.num_modes = num_modes.max(2);
        self.num_heaters = num_heaters.max(2);
        self.current_voltages.resize(self.num_heaters, 0.0);
        self.current_phases.resize(self.num_heaters, 0.0);
        self.physical_thermal_drift_rad.resize(self.num_heaters, 0.0);
        let conv = ConversionModel::ThermoOpticDac {
            dac_bits: self.default_dac_bits,
            v_ref: self.default_v_ref,
            resistance_ohm: self.default_resistance_ohm,
            p_pi_watts: self.default_p_pi_watts,
        };
        for ch in 0..self.num_heaters {
            let primary = format!("{top_module}.heater_dac_{ch}");
            if !self.registry.bindings.contains_key(&primary) {
                self.registry.bind_hdl_to_photonic(&primary, ch, conv.clone());
            }
        }
    }

    /// Converts an N-bit 4-state HDL register `Logic4Val` into an analog DAC voltage.
    /// Propagates unknown (`X`) or high-Z (`Z`) bits strictly as `f64::NAN`.
    pub fn digital_to_analog(&self, reg: &Logic4Val, bits: u8, v_ref: f64) -> f64 {
        let bit_count = bits.clamp(1, 32);
        let mask = if bit_count == 64 {
            u64::MAX
        } else {
            (1u64 << bit_count) - 1
        };
        if (reg.bval & mask) != 0 {
            return f64::NAN;
        }
        let code = reg.aval & mask;
        let max_code = mask as f64;
        (code as f64 / max_code) * v_ref
    }

    /// Converts analog voltage to thermo-optic phase shift (radians):
    /// $P = V^2 / R$, $\Delta\phi = \pi \cdot (P / P_\pi)$. Preserves `NaN`.
    pub fn analog_to_phase(&self, voltage: f64, resistance_ohm: f64, p_pi_watts: f64) -> f64 {
        if voltage.is_nan() {
            return f64::NAN;
        }
        let power_w = (voltage * voltage) / resistance_ohm.max(1e-9);
        std::f64::consts::PI * (power_w / p_pi_watts.max(1e-12))
    }

    /// Converts a target optical phase shift (radians) to the nearest N-bit DAC code.
    pub fn phase_to_dac_code(
        &self,
        phase_rad: f64,
        bits: u8,
        v_ref: f64,
        resistance_ohm: f64,
        p_pi_watts: f64,
    ) -> u16 {
        let phi_norm = phase_rad.rem_euclid(2.0 * std::f64::consts::PI);
        let power_w = (phi_norm / std::f64::consts::PI) * p_pi_watts;
        let voltage = (power_w * resistance_ohm).sqrt();
        let bit_count = bits.clamp(1, 16);
        let max_code = ((1u64 << bit_count) - 1) as f64;
        ((voltage / v_ref) * max_code).round().clamp(0.0, max_code) as u16
    }

    /// Apply physical `layout_sim` thermal phase drift (radians per heater).
    pub fn set_physical_thermal_drift(&mut self, drift_rad: Vec<f64>, enable: bool) {
        self.physical_thermal_drift_rad = drift_rad;
        self.apply_physical_thermal_drift = enable;
    }

    /// Computes thermal cross-talk distorted phases: $\phi_{\text{actual}} = C \cdot \phi_{\text{drive}} + \Delta\phi_{\text{phys}}$.
    pub fn apply_thermal_crosstalk_forward(&self, phases: &[f64]) -> Vec<f64> {
        let n = phases.len();
        let mut out = if n <= 1 || self.thermal_crosstalk_coeff.abs() < 1e-12 || !self.apply_crosstalk_in_forward {
            phases.to_vec()
        } else {
            let c = self.thermal_crosstalk_coeff;
            let mut mixed = vec![0.0; n];
            for i in 0..n {
                let mut sum = phases[i];
                if i > 0 {
                    sum += c * phases[i - 1];
                }
                if i + 1 < n {
                    sum += c * phases[i + 1];
                }
                mixed[i] = sum;
            }
            mixed
        };
        if self.apply_physical_thermal_drift {
            for (i, v) in out.iter_mut().enumerate() {
                if let Some(&d) = self.physical_thermal_drift_rad.get(i) {
                    if d.is_finite() {
                        *v += d;
                    }
                }
            }
        }
        out
    }

    /// Inverts tridiagonal thermal cross-talk matrix $C$ using Gauss-Jordan elimination:
    /// $\phi_{\text{compensated}} = C^{-1} \cdot \phi_{\text{target}}$.
    pub fn apply_thermal_crosstalk_inverse(&self, target_phases: &[f64], coeff: f64) -> Vec<f64> {
        let n = target_phases.len();
        if n <= 1 || coeff.abs() < 1e-12 {
            return target_phases.to_vec();
        }
        let mut mat = vec![vec![0.0; n + 1]; n];
        for i in 0..n {
            mat[i][i] = 1.0;
            if i > 0 {
                mat[i][i - 1] = coeff;
            }
            if i + 1 < n {
                mat[i][i + 1] = coeff;
            }
            mat[i][n] = target_phases[i];
        }
        for col in 0..n {
            let mut pivot_row = col;
            let mut max_val = mat[col][col].abs();
            for r in (col + 1)..n {
                if mat[r][col].abs() > max_val {
                    max_val = mat[r][col].abs();
                    pivot_row = r;
                }
            }
            mat.swap(col, pivot_row);
            let diag = mat[col][col];
            if diag.abs() < 1e-15 {
                continue;
            }
            for c in col..=n {
                mat[col][c] /= diag;
            }
            for r in 0..n {
                if r != col {
                    let factor = mat[r][col];
                    if factor.abs() > 0.0 {
                        for c in col..=n {
                            mat[r][c] -= factor * mat[col][c];
                        }
                    }
                }
            }
        }
        (0..n).map(|i| mat[i][n]).collect()
    }

    /// Load HDL register values into heater voltages & phases according to the signal registry.
    pub fn apply_hdl_registers(&mut self, hdl_regs: &HashMap<String, Logic4Val>) {
        for key in &self.registry.ordered_keys {
            if let SignalBinding::HdlToPhotonic {
                hdl_net,
                photonic_heater,
                conversion,
            } = &self.registry.bindings[key]
            {
                if let Some(reg) = hdl_regs.get(hdl_net) {
                    let idx = *photonic_heater;
                    if idx >= self.current_voltages.len() {
                        self.current_voltages.resize(idx + 1, 0.0);
                        self.current_phases.resize(idx + 1, 0.0);
                    }
                    match conversion {
                        ConversionModel::ThermoOpticDac {
                            dac_bits,
                            v_ref,
                            resistance_ohm,
                            p_pi_watts,
                        } => {
                            let v = self.digital_to_analog(reg, *dac_bits, *v_ref);
                            let phi = self.analog_to_phase(v, *resistance_ohm, *p_pi_watts);
                            self.current_voltages[idx] = v;
                            self.current_phases[idx] = phi;
                        }
                        ConversionModel::ElectroOpticModulator {
                            dac_bits,
                            v_ref,
                            v_pi_v,
                        } => {
                            let v = self.digital_to_analog(reg, *dac_bits, *v_ref);
                            let phi = if v.is_nan() {
                                f64::NAN
                            } else {
                                std::f64::consts::PI * (v / v_pi_v.max(1e-9))
                            };
                            self.current_voltages[idx] = v;
                            self.current_phases[idx] = phi;
                        }
                    }
                }
            }
        }
    }

    /// Explicitly set heater phases (e.g., from direct test or optimizer output).
    pub fn set_phases_rad(&mut self, phases: &[f64]) {
        self.current_phases = phases.to_vec();
        self.current_voltages = phases
            .iter()
            .map(|&phi| {
                if phi.is_nan() {
                    f64::NAN
                } else {
                    let p_w = (phi / std::f64::consts::PI) * self.default_p_pi_watts;
                    (p_w * self.default_resistance_ohm).sqrt()
                }
            })
            .collect();
    }

    /// Evaluates the photonic circuit S-matrix (using `diff_photonic_circuit` Schur reduction
    /// for 2-mode MZI or `MziCell` Clements mesh for M>2 modes), multi-photon Fock distribution,
    /// and per-mode SNSPD click probabilities.
    pub fn update_photonic_state(
        &mut self,
        wavelength_m: f64,
        input_fock: &[usize],
    ) -> PhotonicSnapshot {
        let has_nan = self.current_phases.iter().any(|p| p.is_nan());
        if has_nan {
            let identity = MatrixC64::identity(self.num_modes);
            let mut fock_probabilities = BTreeMap::new();
            fock_probabilities.insert(input_fock.to_vec(), 0.0);
            let snap = PhotonicSnapshot {
                wavelength_m,
                heater_voltages_v: self.current_voltages.clone(),
                phase_angles_rad: self.current_phases.clone(),
                effective_phases_rad: self.current_phases.clone(),
                transmission_matrix: identity,
                fock_probabilities,
                detector_click_probs: vec![f64::NAN; self.num_modes],
                is_unknown_x: true,
            };
            self.last_snapshot = Some(snap.clone());
            return snap;
        }

        let effective_phases = self.apply_thermal_crosstalk_forward(&self.current_phases);
        let u_trans = if self.num_modes == 2 {
            self.solve_2mode_mzi_schur(wavelength_m, &effective_phases)
        } else {
            self.solve_multimode_mzi_mesh(&effective_phases)
        };

        let mut fock_in = input_fock.to_vec();
        fock_in.resize(self.num_modes, 0);
        let total_photons: usize = fock_in.iter().sum();

        let mut fock_probabilities = BTreeMap::new();
        let mut mode_click_probs = vec![0.0; self.num_modes];
        // Interactive ceiling: avoid O(C(M+N-1,N) * 2^N) permanent blowup above 6 modes or 4 photons.
        if total_photons <= 4 && self.num_modes <= 6 {
            let sampler = BosonSampler::new(self.num_modes);
            let dist = sampler
                .compute_full_distribution(&u_trans, &fock_in)
                .unwrap_or_default();
            for (out_state, prob) in dist {
                for (m, &n_photons) in out_state.iter().enumerate() {
                    let p_click_given_n = self.detector.click_probability(n_photons);
                    mode_click_probs[m] += prob * p_click_given_n;
                }
                fock_probabilities.insert(out_state, prob);
            }
        } else {
            for (m, p_out) in mode_click_probs.iter_mut().enumerate() {
                let mut intensity = 0.0;
                for (k, &photons_in) in fock_in.iter().enumerate() {
                    if photons_in > 0 && m < u_trans.rows && k < u_trans.cols {
                        intensity += photons_in as f64 * u_trans.get(m, k).norm_sqr();
                    }
                }
                *p_out = (1.0 - (-intensity * self.detector.quantum_efficiency).exp()).clamp(0.0, 1.0);
            }
            fock_probabilities.insert(fock_in, 1.0);
        }
        for p in &mut mode_click_probs {
            *p = p.clamp(0.0, 1.0);
        }

        let snap = PhotonicSnapshot {
            wavelength_m,
            heater_voltages_v: self.current_voltages.clone(),
            phase_angles_rad: self.current_phases.clone(),
            effective_phases_rad: effective_phases,
            transmission_matrix: u_trans,
            fock_probabilities,
            detector_click_probs: mode_click_probs,
            is_unknown_x: false,
        };
        self.last_snapshot = Some(snap.clone());
        snap
    }

    /// Evaluates a 2-mode Mach-Zehnder Interferometer using `diff_photonic_circuit::CompiledCircuit`
    /// Schur complement MNA solver and `diff_photonic_models`.
    fn solve_2mode_mzi_schur(&self, wavelength_m: f64, phases: &[f64]) -> MatrixC64 {
        let phi0 = phases.first().copied().unwrap_or(0.0);
        let phi1 = phases.get(1).copied().unwrap_or(0.0);

        let p_pi = self.default_p_pi_watts;
        let p0 = (phi0 / std::f64::consts::PI) * p_pi;
        let p1 = (phi1 / std::f64::consts::PI) * p_pi;

        let dc1 = DirectionalCouplerModel::splitter_50_50("dc1", 50e-6);
        let dc2 = DirectionalCouplerModel::splitter_50_50("dc2", 50e-6);
        let ps0 = ThermoOpticPhaseShifter {
            id: "ps0".into(),
            p_pi_watts: p_pi,
            heater_power_watts: p0,
            insertion_loss_db: 0.0,
        };
        let ps1 = ThermoOpticPhaseShifter {
            id: "ps1".into(),
            p_pi_watts: p_pi,
            heater_power_watts: p1,
            insertion_loss_db: 0.0,
        };

        let mut netlist = CircuitNetlist::new("mzi_2mode_bridge");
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

        let compiled = CompiledCircuit::compile(&netlist, &port_map).expect("valid MZI netlist");

        let mut s_map = HashMap::new();
        s_map.insert("dc1".into(), dc1.evaluate_s(wavelength_m).unwrap().matrix);
        s_map.insert("ps0".into(), ps0.evaluate_s(wavelength_m).unwrap().matrix);
        s_map.insert("ps1".into(), ps1.evaluate_s(wavelength_m).unwrap().matrix);
        s_map.insert("dc2".into(), dc2.evaluate_s(wavelength_m).unwrap().matrix);

        let full_s = compiled.solve(&s_map, wavelength_m).expect("Schur solve");
        // Extract 2x2 forward transmission block: rows [out0=2, out1=3], cols [in0=0, in1=1]
        let mut u = MatrixC64::zeros(2, 2);
        u.set(0, 0, full_s.matrix.get(2, 0));
        u.set(0, 1, full_s.matrix.get(2, 1));
        u.set(1, 0, full_s.matrix.get(3, 0));
        u.set(1, 1, full_s.matrix.get(3, 1));
        u
    }

    /// Evaluates a multi-mode MZI mesh ($M > 2$) built from `MziCell` stages.
    fn solve_multimode_mzi_mesh(&self, phases: &[f64]) -> MatrixC64 {
        let mut u = MatrixC64::identity(self.num_modes);
        let mut phase_iter = phases.iter().copied();
        let mut layer = 0usize;
        while let Some(theta) = phase_iter.next() {
            let phi = phase_iter.next().unwrap_or(0.0);
            let pair_idx = layer % (self.num_modes - 1);
            let cell = MziCell::new(pair_idx, pair_idx + 1, theta, phi);
            u = cell.embed_matrix(self.num_modes).matmul(&u);
            layer += 1;
        }
        u
    }

    /// Convert photonic detector click probability into a digital 4-state HDL `Logic4Val`.
    pub fn detector_to_digital(&self, click_prob: f64, threshold_sample: f64) -> Logic4Val {
        if click_prob.is_nan() {
            return Logic4Val::SCALAR_X;
        }
        Logic4Val::scalar_bool(click_prob >= threshold_sample)
    }

    /// Synchronized co-simulation step: checks `TemporalCoupler`, updates photonic state
    /// from bound HDL registers if due, and produces digital detector feedback signals.
    pub fn step_co_sim(
        &mut self,
        time_fs: u64,
        hdl_regs: &HashMap<String, Logic4Val>,
        wavelength_m: f64,
        input_fock: &[usize],
        detector_threshold: f64,
        is_end_of_sim: bool,
    ) -> Option<CoSimStepOutput> {
        let mut bound_regs = HashMap::new();
        for key in &self.registry.ordered_keys {
            if let SignalBinding::HdlToPhotonic { hdl_net, .. } = &self.registry.bindings[key] {
                if let Some(&val) = hdl_regs.get(hdl_net) {
                    bound_regs.insert(hdl_net.clone(), val);
                }
            }
        }

        if !self.coupler.should_sync(time_fs, &bound_regs, is_end_of_sim) {
            return None;
        }

        self.apply_hdl_registers(hdl_regs);
        let snapshot = self.update_photonic_state(wavelength_m, input_fock);

        let mut detector_digital_outputs = HashMap::new();
        for key in &self.registry.ordered_keys {
            if let SignalBinding::PhotonicToHdl {
                detector_idx,
                hdl_net,
            } = &self.registry.bindings[key]
            {
                let prob = snapshot
                    .detector_click_probs
                    .get(*detector_idx)
                    .copied()
                    .unwrap_or(0.0);
                detector_digital_outputs.insert(
                    hdl_net.clone(),
                    self.detector_to_digital(prob, detector_threshold),
                );
            }
        }

        Some(CoSimStepOutput {
            time_fs,
            snapshot,
            detector_digital_outputs,
        })
    }
}
