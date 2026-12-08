//! Live Elaborated RTL Co-Simulation Driver (`RtlCoSimDriver`)
//!
//! Connects elaborated `frontend::ElaboratedDesign` parameters & ports directly to
//! `scheduler::StratifiedScheduler` and `ElectroPhotonicBridge`, executing real reset +
//! synchronous clock cycles while feeding SNSPD detector outputs back to HDL inputs.

use crate::bridge::{CoSimStepOutput, ElectroPhotonicBridge};
use crate::trace::CoSimTraceRecorder;
use frontend::{ElaboratedDesign, PortDirection};
use scheduler::StratifiedScheduler;
use sim_core::logic4::Logic4Val;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use ultra_sim::UltraSimEngine;

/// Tracks elaborated HDL state and executes cycle-accurate closed-loop ticks.
#[derive(Debug, Clone)]
pub struct RtlCoSimDriver {
    pub design: ElaboratedDesign,
    pub cycle: u64,
    pub clk_period_fs: u64,
    pub reset_cycles: u64,
    pub feedback_step_lsb: u64,
    pub registers: HashMap<String, Logic4Val>,
    pub proc_engine: Option<Arc<Mutex<UltraSimEngine>>>,
}

impl RtlCoSimDriver {
    /// Construct a live driver from an elaborated `frontend::ElaboratedDesign`.
    pub fn from_design(design: ElaboratedDesign) -> Self {
        Self::build_internal(design, None)
    }

    /// Construct a live procedural driver compiled directly from SystemVerilog sources.
    pub fn from_sv_sources(
        sources: &[(&str, &str)],
        design: ElaboratedDesign,
    ) -> Result<Self, String> {
        let eng = UltraSimEngine::from_sources(sources, &[], Some(&design.top_module))?;
        Ok(Self::build_internal(design, Some(Arc::new(Mutex::new(eng)))))
    }

    fn build_internal(
        design: ElaboratedDesign,
        proc_engine: Option<Arc<Mutex<UltraSimEngine>>>,
    ) -> Self {
        let mut registers = HashMap::new();
        let top = design.top_module.clone();

        registers.insert(format!("{top}.clk"), Logic4Val::SCALAR_0);
        registers.insert(format!("{top}.rst_n"), Logic4Val::SCALAR_0);

        for p in &design.ports {
            let full = format!("{top}.{}", p.name);
            let init_val = Self::resolve_init_param(&design, &p.name);
            registers.entry(full).or_insert(init_val);
        }
        // Populate default channel nets if ports omitted them
        if !design.parameters.is_empty() {
            for (pname, &pval) in &design.parameters {
                if let Some(suffix) = pname.strip_prefix("DAC_INIT_") {
                    let net = format!("{top}.heater_dac_{}", suffix.to_ascii_lowercase());
                    registers.insert(net, Logic4Val::from_u64(pval.max(0) as u64));
                }
            }
        }

        Self {
            design,
            cycle: 0,
            clk_period_fs: 10_000_000, // 10 ns = 100 MHz control clock
            reset_cycles: 1,
            feedback_step_lsb: 256,
            registers,
            proc_engine,
        }
    }

    fn resolve_init_param(design: &ElaboratedDesign, port_name: &str) -> Logic4Val {
        // Match `heater_dac_0` -> `DAC_INIT_0`, or fallback to 0
        if let Some(idx) = port_name.strip_prefix("heater_dac_") {
            let key = format!("DAC_INIT_{}", idx.to_ascii_uppercase());
            if let Some(&v) = design.parameters.get(&key) {
                return Logic4Val::from_u64(v.max(0) as u64);
            }
        }
        Logic4Val::from_u64(0)
    }

    /// Reset cycle count and re-initialize registers from elaborated SV parameters.
    pub fn reset(&mut self) {
        self.cycle = 0;
        let top = self.design.top_module.clone();
        self.registers.insert(format!("{top}.clk"), Logic4Val::SCALAR_0);
        self.registers.insert(format!("{top}.rst_n"), Logic4Val::SCALAR_0);
        for p in &self.design.ports {
            if matches!(p.direction, PortDirection::Output) {
                let full = format!("{top}.{}", p.name);
                let init_val = Self::resolve_init_param(&self.design, &p.name);
                self.registers.insert(full, init_val);
            }
        }
    }

    /// Execute one HDL clock cycle via `StratifiedScheduler`, step `ElectroPhotonicBridge`,
    /// feed detector clicks back into HDL input ports, and record into `CoSimTraceRecorder`.
    pub fn step_cycle(
        &mut self,
        scheduler: &mut StratifiedScheduler,
        bridge: &mut ElectroPhotonicBridge,
        recorder: &mut CoSimTraceRecorder,
        wavelength_m: f64,
        input_fock: &[usize],
        detector_threshold: f64,
    ) -> Option<CoSimStepOutput> {
        let top = self.design.top_module.clone();
        self.cycle += 1;
        let time_fs = self.cycle * self.clk_period_fs;

        // Release active-low reset after `reset_cycles`
        let rst_n = self.cycle > self.reset_cycles;
        self.registers
            .insert(format!("{top}.rst_n"), Logic4Val::scalar_bool(rst_n));
        self.registers
            .insert(format!("{top}.clk"), Logic4Val::SCALAR_1);

        // Advance stratified DES regions
        for _ in 0..17 {
            let _ = scheduler.step_region();
        }

        // Apply elaborated synchronous logic via compiled procedural AST when loaded
        if let Some(ref proc_arc) = self.proc_engine {
            if let Ok(mut eng) = proc_arc.lock() {
                let mut drv_inputs = HashMap::new();
                drv_inputs.insert(format!("{top}.rst_n"), Logic4Val::scalar_bool(rst_n));
                if let Some(&det0) = self.registers.get(&format!("{top}.det_out_0")) {
                    drv_inputs.insert(format!("{top}.det_out_0"), det0);
                }
                if let Ok(snapshot) =
                    eng.step_external_clock_cycle(&drv_inputs, &format!("{top}.clk"), (self.clk_period_fs / 1000).max(2))
                {
                    for (k, v) in snapshot {
                        self.registers.insert(k, v);
                    }
                }
            }
        } else if !rst_n {
            for p in &self.design.ports {
                if matches!(p.direction, PortDirection::Output) {
                    let full = format!("{top}.{}", p.name);
                    let init_val = Self::resolve_init_param(&self.design, &p.name);
                    self.registers.insert(full, init_val);
                }
            }
        } else {
            let det0_active = self
                .registers
                .get(&format!("{top}.det_out_0"))
                .map(|v| v.is_2state() && (v.aval & 1) == 1)
                .unwrap_or(false);

            // Closed-loop feedback update on bound DAC outputs when detector clicks or ramps
            let mut updated_outputs = Vec::new();
            for (name, val) in &self.registers {
                if name.contains("heater_dac_") && val.is_2state() {
                    let delta = if det0_active { self.feedback_step_lsb } else { 0 };
                    let next = (val.aval + delta) & 0xFFFF;
                    updated_outputs.push((name.clone(), Logic4Val::from_u64(next)));
                }
            }
            for (k, v) in updated_outputs {
                self.registers.insert(k, v);
            }
        }

        // Sync optical domain and route SNSPD clicks back to HDL input nets
        let out = bridge.step_co_sim(
            time_fs,
            &self.registers,
            wavelength_m,
            input_fock,
            detector_threshold,
            true,
        );
        if let Some(ref step) = out {
            for (det_net, &det_val) in &step.detector_digital_outputs {
                self.registers.insert(det_net.clone(), det_val);
            }
            recorder.record_step(&self.registers, step);
        } else if let Some(ref last_snap) = bridge.last_snapshot {
            // Preserve synchronized cycle-by-cycle waveform trace under EventDriven skip
            let step = CoSimStepOutput {
                time_fs,
                snapshot: last_snap.clone(),
                detector_digital_outputs: HashMap::new(),
            };
            recorder.record_step(&self.registers, &step);
        }

        self.registers
            .insert(format!("{top}.clk"), Logic4Val::SCALAR_0);
        out
    }
}
