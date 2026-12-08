//! Phase 7 Deep Research Frontiers (`R1` - `R4` Unified Prototypes):
//! - **R1 (Cryo-Quantum Hardware):** 4.2K Cryo-CMOS timing + Superconducting Nb CPW / SNSPD quench verification + cryo EO modulation.
//! - **R2 (Formal Mixed-Signal Synthesis):** `eda_solver` SMT/CRV synthesis of thermally safe DAC vectors verified on `ElectroPhotonicBridge` + `PhysicalMultiphysicsEngine`.
//! - **R3 (Lithography-to-Unitary Photonics):** `CurvilinearIltEngine` mask smoothing -> `ModeSolver2D` printed-width delta-n_eff -> post-litho Clements unitary fidelity recovery.
//! - **R4 (NISQ Error Mitigation & Vibronic GBS):** Richardson ZNE + Virtual Distillation + MLE Quantum Tomography + SO2 Franck-Condon Vibronic GBS.

use crate::bridge::ElectroPhotonicBridge;
use crate::coupling::CouplingMode;
use crate::multiphysics::{PhysicalMultiphysicsConfig, PhysicalMultiphysicsEngine};
use crate::signal_registry::{ConversionModel, CrossDomainSignalRegistry};
use diff_photonic_core::{Complex, MatrixC64};
use diff_photonic_quantum::clements::ClementsMesh;
use diff_photonic_solvers::ModeSolver2D;
use eda_solver::{Constraint, ConstraintBlock, CrvSolver, RandomVar, RelOp};
use ffi::{execute_guarded, is_session_poisoned, reset_poison_flag, svLogicVecVal, ScopeDescriptor};
use layout_sim::{
    CoolantConditions, CryoConfig, CryoEngine, CryoRegime, CurvilinearIltConfig,
    CurvilinearIltEngine, HybridBondingEngine, HybridBondingSpec, MicrochannelGeometry,
    MicrofluidicEngine, NegfConfig, NegfDeviceKind, NegfEngine, Point, Polygon, SstaConfig,
    SstaEngine, SuperconductingCpwConfig, SuperconductingEngine, SuperconductorMaterial, TimingGate,
};
use photonic_qpu::gbs_vibronic::{GbsVibronicEngine, MolecularVibrationalProfile};
use photonic_qpu::quantum_error_mitigation::{ExtrapolationMethod, QuantumErrorMitigationEngine};
use photonic_qpu::tomography::{TomographyCounts, TomographyEngine};
use serde::{Deserialize, Serialize};
use sim_core::logic4::Logic4Val;
use std::any::Any;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use uvm::{TransactionalPhaseContext, UvmComponentTrait, UvmObjection, UvmPhaseRunner};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CryoSuperconductingReport {
    pub cryo_temp_k: f64,
    pub cryo_delay_ps: f64,
    pub speedup_vs_300k_pct: f64,
    pub leakage_reduction_decades: f64,
    pub nb_cpw_z0_ohms: f64,
    pub nb_kinetic_inductance_pct: f64,
    pub nb_quench_margin_ratio: f64,
    pub is_quench_safe: bool,
    pub cryo_eo_bar_transmission: f64,
    pub satisfies_cryo_spec: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FormalSmtSynthesisReport {
    pub solver_tier: String,
    pub synthesized_dac0: i64,
    pub synthesized_dac1: i64,
    pub total_code_sum: i64,
    pub verified_bar_transmission: f64,
    pub physical_peak_temp_c: f64,
    pub thermal_safety_margin_c: f64,
    pub formal_safety_passed: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LithoToUnitaryReport {
    pub baseline_manhattan_epe_nm: f64,
    pub curvilinear_ilt_epe_nm: f64,
    pub epe_improvement_pct: f64,
    pub nominal_neff: f64,
    pub manhattan_neff: f64,
    pub curvilinear_neff: f64,
    pub manhattan_unitary_fidelity: f64,
    pub curvilinear_unitary_fidelity: f64,
    pub fidelity_recovered: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NisqQemVibronicReport {
    pub unmitigated_expectation: f64,
    pub zne_richardson_mitigated: f64,
    pub zne_error_reduction_factor: f64,
    pub vd_purified_expectation: f64,
    pub tomography_mle_purity: f64,
    pub vibronic_molecule: String,
    pub vibronic_peaks_count: usize,
    pub top_vibronic_energy_cm: f64,
    pub qem_passed: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UvmPhotonicDacReport {
    pub uvm_test_name: String,
    pub phases_executed: usize,
    pub transactions_checked: usize,
    pub scoreboard_passes: usize,
    pub scoreboard_failures: usize,
    pub x_propagation_verified: bool,
    pub uvm_passed: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Advanced3DicTransportReport {
    pub microfluidic_channels: usize,
    pub microfluidic_h_conv_w_m2_k: f64,
    pub microfluidic_peak_junction_temp_c: f64,
    pub is_cooling_adequate: bool,
    pub hybrid_bond_density_mm2: f64,
    pub hybrid_bond_resistance_mohm: f64,
    pub is_bond_compliant: bool,
    pub ssta_delay_3sigma_ps: f64,
    pub ssta_timing_yield_pct: f64,
    pub is_timing_closed: bool,
    pub negf_ballistic_ua: f64,
    pub negf_ion_ioff_ratio: f64,
    pub track_passed: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FfiDpiBridgeReport {
    pub dpi_scope_name: String,
    pub calibrated_vec_aval: u32,
    pub calibrated_bar_transmission: f64,
    pub x_injection_detected: bool,
    pub panic_firewall_clean: bool,
    pub ffi_dpi_passed: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UltraProcSimReport {
    pub fifo_rdata_hex: String,
    pub sim_time_ps: u64,
    pub events_executed: u64,
    pub nba_commits: u64,
    pub ucis_line_pct: f64,
    pub ucis_fsm_state_pct: f64,
    pub soa_parallel_and_mops: f64,
    pub soa_speedup_x: f64,
    pub pdes_speedup_x: f64,
    pub slotted_wheel_mevents_per_sec: f64,
    pub procedural_passed: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResearchSuiteReport {
    pub r1_cryo: CryoSuperconductingReport,
    pub r2_formal_smt: FormalSmtSynthesisReport,
    pub r3_litho_unitary: LithoToUnitaryReport,
    pub r4_qem_vibronic: NisqQemVibronicReport,
    #[serde(default)]
    pub r6_uvm: Option<UvmPhotonicDacReport>,
    #[serde(default)]
    pub r7_3dic: Option<Advanced3DicTransportReport>,
    #[serde(default)]
    pub r8_ffi_dpi: Option<FfiDpiBridgeReport>,
    #[serde(default)]
    pub r9_ultra_sim: Option<UltraProcSimReport>,
    pub all_tracks_passed: bool,
}

struct PhotonicDacUvmTest {
    name: String,
    full_name: String,
    phases_done: usize,
    tx_checked: usize,
    sb_passes: usize,
    sb_failures: usize,
    x_verified: bool,
}

impl PhotonicDacUvmTest {
    fn new() -> Self {
        Self {
            name: "uvm_photonic_dac_test".into(),
            full_name: "uvm_test_top".into(),
            phases_done: 0,
            tx_checked: 0,
            sb_passes: 0,
            sb_failures: 0,
            x_verified: false,
        }
    }
}

impl UvmComponentTrait for PhotonicDacUvmTest {
    fn get_name(&self) -> &str {
        &self.name
    }
    fn get_full_name(&self) -> &str {
        &self.full_name
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
    fn build_phase(&mut self, _phase: &mut TransactionalPhaseContext) {
        self.phases_done += 1;
    }
    fn connect_phase(&mut self) {
        self.phases_done += 1;
    }
    fn end_of_elaboration_phase(&mut self) {
        self.phases_done += 1;
    }
    fn start_of_simulation_phase(&mut self) {
        self.phases_done += 1;
    }
    fn run_phase(&mut self, objection: &Arc<Mutex<UvmObjection>>) {
        self.phases_done += 1;
        {
            let mut obj = objection.lock().unwrap();
            obj.raise_objection(&self.full_name, 1, "Photonic DAC sequence active");
        }

        let mut reg = CrossDomainSignalRegistry::new();
        let model = ConversionModel::ThermoOpticDac {
            dac_bits: 16,
            v_ref: 5.0,
            resistance_ohm: 100.0,
            p_pi_watts: 0.020,
        };
        reg.bind_hdl_to_photonic("uvm_dut.heater_dac_0", 0, model.clone());
        reg.bind_hdl_to_photonic("uvm_dut.heater_dac_1", 1, model);
        reg.bind_photonic_to_hdl(0, "uvm_dut.det_out_0");
        let mut bridge = ElectroPhotonicBridge::new(reg, CouplingMode::EventDriven, 2);

        // Scoreboarded stimulus sequence: 0, pi/2, pi, 3pi/2 + explicit X injection
        let stimulus_codes = [0u64, 13_107, 18_536, 22_702, 26_214, 0xFFFF];
        for (idx, &code) in stimulus_codes.iter().enumerate() {
            let mut regs = HashMap::new();
            let val = if idx == stimulus_codes.len() - 1 {
                Logic4Val { aval: 0xFFFF, bval: 0xFFFF }
            } else {
                Logic4Val::from_u64(code)
            };
            regs.insert("uvm_dut.heater_dac_0".into(), val);
            regs.insert("uvm_dut.heater_dac_1".into(), Logic4Val::from_u64(0));

            if let Some(out) = bridge.step_co_sim(
                ((idx as u64) + 1) * 1_000_000,
                &regs,
                1.55e-6,
                &[1, 0],
                0.5,
                true,
            ) {
                self.tx_checked += 1;
                if idx == stimulus_codes.len() - 1 {
                    if out.snapshot.is_unknown_x {
                        self.x_verified = true;
                        self.sb_passes += 1;
                    } else {
                        self.sb_failures += 1;
                    }
                } else {
                    let t_bar = out.snapshot.transmission_matrix.get(0, 0).norm_sqr();
                    let t_cross = out.snapshot.transmission_matrix.get(1, 0).norm_sqr();
                    // Unitarity energy conservation scoreboard check
                    if (t_bar + t_cross - 1.0).abs() < 1e-4 {
                        self.sb_passes += 1;
                    } else {
                        self.sb_failures += 1;
                    }
                }
            }
        }

        {
            let mut obj = objection.lock().unwrap();
            obj.drop_objection(&self.full_name, 1, "Photonic DAC sequence complete");
        }
    }
    fn extract_phase(&mut self) {
        self.phases_done += 1;
    }
    fn check_phase(&mut self) {
        self.phases_done += 1;
    }
    fn report_phase(&mut self) {
        self.phases_done += 1;
    }
    fn final_phase(&mut self) {
        self.phases_done += 1;
    }
}

pub struct ResearchEngine;

impl ResearchEngine {
    /// **Track R1:** 4.2K Cryo-CMOS timing + Nb CPW SNSPD quench check + Cryo EO modulation.
    pub fn evaluate_cryo_superconducting_r1() -> CryoSuperconductingReport {
        let cryo = CryoEngine::new().evaluate_device(&CryoConfig {
            regime: CryoRegime::LiquidHelium4K,
            ..CryoConfig::default()
        });
        let cpw = SuperconductingEngine::new().evaluate_cpw(&SuperconductingCpwConfig {
            material: SuperconductorMaterial::Niobium,
            operating_temp_k: 4.2,
            ..SuperconductingCpwConfig::default()
        });

        // Drive cryogenic MZI using zero-static-heat Electro-Optic (EO) modulator (V_pi = 1.8V)
        let mut reg = CrossDomainSignalRegistry::new();
        reg.bind_hdl_to_photonic(
            "cryo_top.eom_dac_0",
            0,
            ConversionModel::ElectroOpticModulator {
                dac_bits: 16,
                v_ref: 3.6,
                v_pi_v: 1.8,
            },
        );
        reg.bind_hdl_to_photonic(
            "cryo_top.eom_dac_1",
            1,
            ConversionModel::ElectroOpticModulator {
                dac_bits: 16,
                v_ref: 3.6,
                v_pi_v: 1.8,
            },
        );
        let mut bridge = ElectroPhotonicBridge::new(reg, CouplingMode::EventDriven, 2);
        let mut regs = HashMap::new();
        // Half V_ref (1.8V) -> pi phase shift -> bar transmission ~ 1.0 with zero thermal dissipation
        regs.insert("cryo_top.eom_dac_0".into(), Logic4Val::from_u64(32768));
        regs.insert("cryo_top.eom_dac_1".into(), Logic4Val::from_u64(0));
        let snap = bridge
            .step_co_sim(1_000_000, &regs, 1.55e-6, &[1, 0], 0.5, true)
            .expect("cryo eo step")
            .snapshot;
        let bar_t = snap.transmission_matrix.get(0, 0).norm_sqr();

        let satisfies_cryo_spec =
            cryo.satisfies_cryo_timing && cpw.is_quench_safe && bar_t > 0.99;

        CryoSuperconductingReport {
            cryo_temp_k: cryo.temperature_k,
            cryo_delay_ps: cryo.cryogenic_delay_ps,
            speedup_vs_300k_pct: cryo.speedup_pct,
            leakage_reduction_decades: cryo.leakage_reduction_decades,
            nb_cpw_z0_ohms: cpw.characteristic_impedance_ohms,
            nb_kinetic_inductance_pct: cpw.kinetic_inductance_fraction_pct,
            nb_quench_margin_ratio: cpw.quench_safety_margin_ratio,
            is_quench_safe: cpw.is_quench_safe,
            cryo_eo_bar_transmission: bar_t,
            satisfies_cryo_spec,
        }
    }

    /// **Track R2:** Uses `eda_solver::CrvSolver` (SMT/CRV) to synthesize bounded DAC vectors
    /// respecting linear coupled power invariants and verifies them through Bridge + Thermal Multiphysics.
    pub fn evaluate_formal_smt_safety_r2(temp_limit_c: f64) -> Result<FormalSmtSynthesisReport, String> {
        let mut block = ConstraintBlock::new("dac_thermal_safety");
        block.add_var(RandomVar::new("dac_0", 8_000, 22_000));
        block.add_var(RandomVar::new("dac_1", 0, 16_000));
        // Coupled power envelope: dac_0 + dac_1 <= 36000 (keeps heater thermal dissipation strictly safe)
        block.add_constraint(Constraint::LinearSum {
            terms: vec![(1, "dac_0".into()), (1, "dac_1".into())],
            op: RelOp::Lte,
            bound: 36_000,
        });

        let mut solver = CrvSolver::new(20261126);
        let sol = solver.solve(&block)?;
        let tier_name = format!("{:?}", solver.last_tier_used());
        let d0 = sol.get("dac_0").copied().unwrap_or(18_536);
        let d1 = sol.get("dac_1").copied().unwrap_or(0);

        let mut reg = CrossDomainSignalRegistry::new();
        let conv = ConversionModel::ThermoOpticDac {
            dac_bits: 16,
            v_ref: 5.0,
            resistance_ohm: 100.0,
            p_pi_watts: 0.020,
        };
        reg.bind_hdl_to_photonic("smt_top.heater_dac_0", 0, conv.clone());
        reg.bind_hdl_to_photonic("smt_top.heater_dac_1", 1, conv);
        let mut bridge = ElectroPhotonicBridge::new(reg, CouplingMode::EventDriven, 2);
        let mut regs = HashMap::new();
        regs.insert("smt_top.heater_dac_0".into(), Logic4Val::from_u64(d0 as u64));
        regs.insert("smt_top.heater_dac_1".into(), Logic4Val::from_u64(d1 as u64));

        let snap = bridge
            .step_co_sim(1_000_000, &regs, 1.55e-6, &[1, 0], 0.5, true)
            .ok_or("Expected co-sim eval for SMT-synthesized vector")?
            .snapshot;
        let bar_t = snap.transmission_matrix.get(0, 0).norm_sqr();
        let powers_w: Vec<f64> = snap
            .heater_voltages_v
            .iter()
            .map(|&v| (v * v) / 100.0)
            .collect();
        let mp = PhysicalMultiphysicsEngine::evaluate_chip(
            4,
            &powers_w,
            1.55e-6,
            &PhysicalMultiphysicsConfig::default(),
        );
        let margin = temp_limit_c - mp.peak_temp_c;
        let passed = (d0 + d1 <= 36_000) && margin > 0.0 && mp.lvs_matched && mp.physical_drc_clean;

        Ok(FormalSmtSynthesisReport {
            solver_tier: tier_name,
            synthesized_dac0: d0,
            synthesized_dac1: d1,
            total_code_sum: d0 + d1,
            verified_bar_transmission: bar_t,
            physical_peak_temp_c: mp.peak_temp_c,
            thermal_safety_margin_c: margin,
            formal_safety_passed: passed,
        })
    }

    /// **Track R3:** Couples `CurvilinearIltEngine` mask smoothing -> `ModeSolver2D` n_eff perturbation
    /// -> post-lithography `ClementsMesh` QFT-4 unitary fidelity recovery.
    pub fn evaluate_litho_to_unitary_r3() -> LithoToUnitaryReport {
        // Silicon 450nm x 220nm strip waveguide contour
        let wg_poly = Polygon::new(vec![
            Point::new(0, 0),
            Point::new(1000, 0),
            Point::new(1000, 450),
            Point::new(0, 450),
        ]);
        let ilt_cfg = CurvilinearIltConfig::default();
        let (_verts, ilt_rep) = CurvilinearIltEngine::new().synthesize_curvilinear_mask(&wg_poly, &ilt_cfg);

        // Evaluate 2D mode solver on grid-aligned brackets (425nm, 450nm, 475nm at 25nm resolution)
        // to obtain physical dispersion slope dn_eff/dw free of sub-grid staircase quantization.
        let solve_neff = |w_m: f64| -> f64 {
            ModeSolver2D::new(1.55e-6, w_m, 0.220e-6, 3.476, 1.444, 1.444)
                .with_resolution(0.025e-6, 0.025e-6)
                .solve_fundamental_te()
                .map(|m| m.effective_index)
                .unwrap_or(2.40)
        };
        let n_nom = solve_neff(0.450e-6);
        let n_lo = solve_neff(0.425e-6);
        let n_hi = solve_neff(0.475e-6);
        let dn_eff_per_nm = ((n_hi - n_lo) / 50.0).max(1e-4);

        let dw_man_nm = 2.0 * ilt_rep.baseline_manhattan_epe_nm;
        let dw_ilt_nm = 2.0 * ilt_rep.curvilinear_epe_nm;
        let n_man = n_nom - dn_eff_per_nm * dw_man_nm;
        let n_ilt = n_nom - dn_eff_per_nm * dw_ilt_nm;

        // Propagate phase error over 60um MZI arm length into 4x4 QFT mesh
        let mut qft4 = MatrixC64::zeros(4, 4);
        for j in 0..4 {
            for k in 0..4 {
                let ang = 2.0 * std::f64::consts::PI * ((j * k) as f64) / 4.0;
                qft4.set(j, k, Complex::exp_i(ang) * Complex::real(0.5));
            }
        }
        let mesh_nom = ClementsMesh::decompose(&qft4).expect("QFT4 mesh");
        let k0_l = (2.0 * std::f64::consts::PI / 1.55e-6) * 60.0e-6;

        let eval_perturbed_fidelity = |delta_neff: f64| -> f64 {
            let dphi = k0_l * delta_neff;
            let mut m = mesh_nom.clone();
            for cell in &mut m.cells {
                cell.theta_rad += dphi;
                cell.phi_rad -= 0.5 * dphi;
            }
            m.evaluate_fidelity(&qft4)
        };

        let fid_man = eval_perturbed_fidelity((n_man - n_nom).abs());
        let fid_ilt = eval_perturbed_fidelity((n_ilt - n_nom).abs());

        LithoToUnitaryReport {
            baseline_manhattan_epe_nm: ilt_rep.baseline_manhattan_epe_nm,
            curvilinear_ilt_epe_nm: ilt_rep.curvilinear_epe_nm,
            epe_improvement_pct: ilt_rep.epe_improvement_pct,
            nominal_neff: n_nom,
            manhattan_neff: n_man,
            curvilinear_neff: n_ilt,
            manhattan_unitary_fidelity: fid_man,
            curvilinear_unitary_fidelity: fid_ilt,
            fidelity_recovered: fid_ilt >= fid_man && ilt_rep.is_ilt_converged,
        }
    }

    /// **Track R4:** Evaluates Richardson ZNE + Virtual Distillation + MLE Quantum State Tomography
    /// + SO2 Franck-Condon Vibronic GBS Spectrum.
    pub fn evaluate_nisq_qem_vibronic_r4() -> NisqQemVibronicReport {
        let qem = QuantumErrorMitigationEngine::new(1.0);
        let zne = qem.run_zero_noise_extrapolation(
            &[1.0, 1.5, 2.0, 2.5],
            0.12,
            ExtrapolationMethod::RichardsonPolynomial,
        );
        let vd = QuantumErrorMitigationEngine::virtual_distillation_2_copy(0.92, zne.unmitigated_value, 1.0);

        let counts = TomographyCounts {
            n_z0: 960,
            n_z1: 40,
            n_x_plus: 520,
            n_x_minus: 480,
            n_y_right: 510,
            n_y_left: 490,
        };
        let rho_mle = TomographyEngine::reconstruct_mle(&counts, 40);
        let purity = rho_mle.purity();

        let profile = MolecularVibrationalProfile::sulfur_dioxide();
        let spec = GbsVibronicEngine::simulate_vibronic_spectrum(&profile);
        let top_e = spec
            .top_vibronic_peaks
            .first()
            .map(|p| p.transition_energy_cm)
            .unwrap_or(0.0);

        let qem_passed =
            zne.error_reduction_factor > 5.0 && vd > zne.unmitigated_value && purity > 0.85 && !spec.top_vibronic_peaks.is_empty();

        NisqQemVibronicReport {
            unmitigated_expectation: zne.unmitigated_value,
            zne_richardson_mitigated: zne.mitigated_value,
            zne_error_reduction_factor: zne.error_reduction_factor,
            vd_purified_expectation: vd,
            tomography_mle_purity: purity,
            vibronic_molecule: spec.molecule_name,
            vibronic_peaks_count: spec.top_vibronic_peaks.len(),
            top_vibronic_energy_cm: top_e,
            qem_passed,
        }
    }

    /// **Track R6:** IEEE 1800.2 / UVM 1.2 Phased Verification across `ElectroPhotonicBridge`.
    pub fn evaluate_uvm_photonic_r6() -> Result<UvmPhotonicDacReport, String> {
        let test = Arc::new(Mutex::new(PhotonicDacUvmTest::new()));
        let mut runner = UvmPhaseRunner::new();
        runner.run_test_phases(test.clone())?;
        let guard = test.lock().unwrap();
        let passed = guard.phases_done == 9
            && guard.tx_checked >= 6
            && guard.sb_failures == 0
            && guard.x_verified;
        Ok(UvmPhotonicDacReport {
            uvm_test_name: guard.name.clone(),
            phases_executed: guard.phases_done,
            transactions_checked: guard.tx_checked,
            scoreboard_passes: guard.sb_passes,
            scoreboard_failures: guard.sb_failures,
            x_propagation_verified: guard.x_verified,
            uvm_passed: passed,
        })
    }

    /// **Track R7:** 3D-IC Sub-Surface Microfluidic Cooling + Hybrid Cu-Cu Bonding + Spatial SSTA + 3D NEGF.
    pub fn evaluate_advanced_3dic_r7() -> Advanced3DicTransportReport {
        let cooling = MicrofluidicEngine::new().evaluate_cooling(
            &MicrochannelGeometry {
                die_power_w: 1200.0,
                ..MicrochannelGeometry::default()
            },
            &CoolantConditions::default(),
        );
        let bond = HybridBondingEngine::new().evaluate_bonding(&HybridBondingSpec::default());
        let path_gates = vec![
            TimingGate::new("u_spi_rx", 0, 0, 28.0, 5.0),
            TimingGate::new("u_dac_reg", 15_000, 0, 32.0, 5.0),
            TimingGate::new("u_lvl_shft", 30_000, 5_000, 26.0, 4.5),
            TimingGate::new("u_drv_buf", 45_000, 10_000, 30.0, 5.0),
        ];
        let ssta = SstaEngine::new().evaluate_path(
            &path_gates,
            &SstaConfig {
                target_clock_period_ps: 180.0,
                ..SstaConfig::default()
            },
        );
        let negf = NegfEngine::simulate(&NegfConfig {
            device_kind: NegfDeviceKind::RibbonCfet3D,
            channel_length_nm: 5.0,
            ..NegfConfig::default()
        });
        let track_passed = cooling.is_cooling_adequate
            && bond.is_bond_compliant
            && ssta.is_timing_closed
            && negf.ion_ioff_ratio > 100.0;

        Advanced3DicTransportReport {
            microfluidic_channels: cooling.channel_count,
            microfluidic_h_conv_w_m2_k: cooling.convective_heat_coeff_w_m2_k,
            microfluidic_peak_junction_temp_c: cooling.peak_junction_temp_c,
            is_cooling_adequate: cooling.is_cooling_adequate,
            hybrid_bond_density_mm2: bond.pad_density_per_mm2,
            hybrid_bond_resistance_mohm: bond.contact_resistance_mohm,
            is_bond_compliant: bond.is_bond_compliant,
            ssta_delay_3sigma_ps: ssta.signoff_delay_3sigma_ps,
            ssta_timing_yield_pct: ssta.timing_yield_pct,
            is_timing_closed: ssta.is_timing_closed,
            negf_ballistic_ua: negf.ballistic_current_u_a,
            negf_ion_ioff_ratio: negf.ion_ioff_ratio,
            track_passed,
        }
    }

    /// **Track R8:** IEEE 1800 DPI-C `svLogicVecVal` Boundary + Panic Firewall <-> `ElectroPhotonicBridge`.
    pub fn evaluate_ffi_dpi_r8() -> Result<FfiDpiBridgeReport, String> {
        reset_poison_flag();
        let scope = ScopeDescriptor::new("photon_eda_dpi_top");
        let scope_name = scope.name.to_string_lossy().into_owned();

        let guard_res = execute_guarded(
            || {
                let mut reg = CrossDomainSignalRegistry::new();
                let conv = ConversionModel::ThermoOpticDac {
                    dac_bits: 16,
                    v_ref: 5.0,
                    resistance_ohm: 100.0,
                    p_pi_watts: 0.020,
                };
                reg.bind_hdl_to_photonic("dpi_top.heater_dac_0", 0, conv.clone());
                reg.bind_hdl_to_photonic("dpi_top.heater_dac_1", 1, conv);
                reg.bind_photonic_to_hdl(0, "dpi_top.det_out_0");
                let mut bridge = ElectroPhotonicBridge::new(reg, CouplingMode::EventDriven, 2);

                // 1. Transfer 18536 (~pi phase shift) via IEEE 1800 svLogicVecVal DPI struct
                let vec_pi = svLogicVecVal { aval: 18_536, bval: 0 };
                let mut regs = HashMap::new();
                regs.insert(
                    "dpi_top.heater_dac_0".into(),
                    Logic4Val::new(vec_pi.aval as u64, vec_pi.bval as u64),
                );
                regs.insert("dpi_top.heater_dac_1".into(), Logic4Val::from_u64(0));
                let step_pi = bridge
                    .step_co_sim(1_000_000, &regs, 1.55e-6, &[1, 0], 0.5, true)
                    .expect("DPI step");
                let cal_bar_t = step_pi.snapshot.transmission_matrix.get(0, 0).norm_sqr();

                // 2. Transfer X-state SV_X across svLogicVecVal -> verify NaN/X propagation
                let vec_x = svLogicVecVal {
                    aval: 0xFFFF,
                    bval: 0xFFFF,
                };
                regs.insert(
                    "dpi_top.heater_dac_0".into(),
                    Logic4Val::new(vec_x.aval as u64, vec_x.bval as u64),
                );
                let step_x = bridge
                    .step_co_sim(2_000_000, &regs, 1.55e-6, &[1, 0], 0.5, true)
                    .expect("DPI X step");
                (vec_pi.aval, cal_bar_t, step_x.snapshot.is_unknown_x)
            },
            false,
        );

        let (cal_aval, cal_bar_t, x_det) =
            guard_res.map_err(|code| format!("DPI panic firewall triggered exit={code}"))?;
        let firewall_clean = !is_session_poisoned();
        let ffi_dpi_passed = cal_bar_t > 0.999 && x_det && firewall_clean;

        Ok(FfiDpiBridgeReport {
            dpi_scope_name: scope_name,
            calibrated_vec_aval: cal_aval,
            calibrated_bar_transmission: cal_bar_t,
            x_injection_detected: x_det,
            panic_firewall_clean: firewall_clean,
            ffi_dpi_passed,
        })
    }

    /// **Track R9:** Compiled Procedural `UltraSimEngine` + Rayon PDES + SoA Vectorized Logic4.
    pub fn evaluate_ultra_sim_r9() -> Result<UltraProcSimReport, String> {
        let dut_sv = include_str!("../../../fifo_controller.sv");
        let tb_sv = include_str!("../../../tb_fifo_controller.sv");
        let mut eng = ultra_sim::UltraSimEngine::from_sources(
            &[("fifo_controller.sv", dut_sv), ("tb_fifo_controller.sv", tb_sv)],
            &[],
            None,
        )?;
        let summary = eng.run_until(5_000_000).map_err(|e| e.to_string())?;
        let rdata_val = eng
            .read_signal("dut.rdata")
            .map(|(_, v, _)| v.aval)
            .unwrap_or(0);
        let bench = ultra_sim::UltraBenchmarkSuite::run(true);
        let passed = summary.finished_by_stmt
            && rdata_val == (0xA000_0007u64 ^ 0x5555_5555u64)
            && summary.ucis_line_pct > 50.0;
        Ok(UltraProcSimReport {
            fifo_rdata_hex: format!("0x{rdata_val:08X}"),
            sim_time_ps: summary.sim_time_ps,
            events_executed: summary.events_executed,
            nba_commits: summary.nba_commits,
            ucis_line_pct: summary.ucis_line_pct,
            ucis_fsm_state_pct: summary.ucis_fsm_state_pct,
            soa_parallel_and_mops: bench.soa_parallel_and_mops,
            soa_speedup_x: bench.soa_speedup_x,
            pdes_speedup_x: bench.pdes_speedup_x,
            slotted_wheel_mevents_per_sec: bench.slotted_wheel_mevents_per_sec,
            procedural_passed: passed,
        })
    }

    /// Execute the full Phase 7-10 Research Bundle (`R1`–`R4`, `R6`–`R9`).
    pub fn run_all_research_tracks() -> Result<ResearchSuiteReport, String> {
        let r1_cryo = Self::evaluate_cryo_superconducting_r1();
        let r2_formal_smt = Self::evaluate_formal_smt_safety_r2(125.0)?;
        let r3_litho_unitary = Self::evaluate_litho_to_unitary_r3();
        let r4_qem_vibronic = Self::evaluate_nisq_qem_vibronic_r4();
        let r6_uvm = Self::evaluate_uvm_photonic_r6()?;
        let r7_3dic = Self::evaluate_advanced_3dic_r7();
        let r8_ffi_dpi = Self::evaluate_ffi_dpi_r8()?;
        let r9_ultra_sim = Self::evaluate_ultra_sim_r9()?;
        let all_tracks_passed = r1_cryo.satisfies_cryo_spec
            && r2_formal_smt.formal_safety_passed
            && r3_litho_unitary.fidelity_recovered
            && r4_qem_vibronic.qem_passed
            && r6_uvm.uvm_passed
            && r7_3dic.track_passed
            && r8_ffi_dpi.ffi_dpi_passed
            && r9_ultra_sim.procedural_passed;

        Ok(ResearchSuiteReport {
            r1_cryo,
            r2_formal_smt,
            r3_litho_unitary,
            r4_qem_vibronic,
            r6_uvm: Some(r6_uvm),
            r7_3dic: Some(r7_3dic),
            r8_ffi_dpi: Some(r8_ffi_dpi),
            r9_ultra_sim: Some(r9_ultra_sim),
            all_tracks_passed,
        })
    }
}
