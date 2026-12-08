//! Synchronized Multi-Domain Trace Recorder (`CoSimTraceRecorder`)
//!
//! Captures cycle-accurate digital HDL `Logic4Val` register histories alongside
//! analog DAC voltages, thermo-optic phase shifts, optical transmission, and
//! SNSPD detector probabilities, with deterministic VCD and CSV export.

use crate::bridge::CoSimStepOutput;
use serde::{Deserialize, Serialize};
use sim_core::logic4::Logic4Val;
use std::collections::{BTreeMap, HashMap, VecDeque};
use std::fmt::Write as _;

/// Serializable 4-state logic value snapshot (`aval`, `bval`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Logic4Sample {
    pub aval: u64,
    pub bval: u64,
}

impl Logic4Sample {
    pub fn from_logic4(v: Logic4Val) -> Self {
        Self {
            aval: v.aval,
            bval: v.bval,
        }
    }

    pub fn is_2state(&self) -> bool {
        self.bval == 0
    }
}

/// Single synchronized time-point across HDL, Analog/Thermal, and Photonic domains.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CoSimTraceSample {
    pub time_fs: u64,
    pub dac_registers: BTreeMap<String, Logic4Sample>,
    pub heater_voltages_v: Vec<f64>,
    pub phase_angles_rad: Vec<f64>,
    pub bar_transmission: f64,
    pub cross_transmission: f64,
    pub detector_click_probs: Vec<f64>,
    pub detector_digital_outputs: BTreeMap<String, Logic4Sample>,
    pub is_unknown_x: bool,
}

/// Time-series trace recorder for interactive waveform scrubbing and VCD/CSV export.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CoSimTraceRecorder {
    pub samples: VecDeque<CoSimTraceSample>,
    pub max_samples: usize,
}

impl CoSimTraceRecorder {
    pub fn new(max_samples: usize) -> Self {
        Self {
            samples: VecDeque::new(),
            max_samples: max_samples.max(16),
        }
    }

    pub fn clear(&mut self) {
        self.samples.clear();
    }

    pub fn len(&self) -> usize {
        self.samples.len()
    }

    pub fn is_empty(&self) -> bool {
        self.samples.is_empty()
    }

    /// Append one synchronized step produced by `ElectroPhotonicBridge::step_co_sim`.
    pub fn record_step(&mut self, hdl_regs: &HashMap<String, Logic4Val>, step: &CoSimStepOutput) {
        let mut dac_registers = BTreeMap::new();
        for (k, &v) in hdl_regs {
            dac_registers.insert(k.clone(), Logic4Sample::from_logic4(v));
        }
        let mut detector_digital_outputs = BTreeMap::new();
        for (k, &v) in &step.detector_digital_outputs {
            detector_digital_outputs.insert(k.clone(), Logic4Sample::from_logic4(v));
        }

        let bar_transmission = step.snapshot.transmission_matrix.get(0, 0).norm_sqr();
        let cross_transmission = if step.snapshot.transmission_matrix.rows > 1 {
            step.snapshot.transmission_matrix.get(1, 0).norm_sqr()
        } else {
            0.0
        };

        while self.samples.len() >= self.max_samples {
            self.samples.pop_front();
        }
        self.samples.push_back(CoSimTraceSample {
            time_fs: step.time_fs,
            dac_registers,
            heater_voltages_v: step.snapshot.heater_voltages_v.clone(),
            phase_angles_rad: step.snapshot.phase_angles_rad.clone(),
            bar_transmission,
            cross_transmission,
            detector_click_probs: step.snapshot.detector_click_probs.clone(),
            detector_digital_outputs,
            is_unknown_x: step.snapshot.is_unknown_x,
        });
    }

    /// Locate the sample nearest in time (`time_fs`) for waveform cursor scrubbing.
    pub fn sample_at_time(&self, time_fs: u64) -> Option<&CoSimTraceSample> {
        self.samples
            .iter()
            .min_by_key(|s| s.time_fs.abs_diff(time_fs))
    }

    /// Export recorded co-simulation traces to IEEE 1364 VCD (digital + real signals).
    pub fn to_vcd(&self, top_module: &str) -> String {
        let mut out = String::new();
        let _ = writeln!(out, "$date\n   Photon-EDA Co-Simulation Trace\n$end");
        let _ = writeln!(out, "$version\n   electro_photonic_bridge 0.1.0\n$end");
        let _ = writeln!(out, "$timescale 1ns $end");
        let _ = writeln!(out, "$scope module {} $end", top_module);

        let mut net_names: Vec<String> = Vec::new();
        for s in &self.samples {
            for k in s.dac_registers.keys() {
                if !net_names.contains(k) {
                    net_names.push(k.clone());
                }
            }
        }
        net_names.sort();

        for (i, name) in net_names.iter().enumerate() {
            let short = name.rsplit('.').next().unwrap_or(name);
            let sym = format!("r{i}");
            let _ = writeln!(out, "$var reg 16 {sym} {short} $end");
        }
        let _ = writeln!(out, "$var real 64 bar bar_transmission $end");
        let _ = writeln!(out, "$var real 64 crs cross_transmission $end");
        let _ = writeln!(out, "$var real 64 phi0 phase_0_rad $end");
        let _ = writeln!(out, "$upscope $end");
        let _ = writeln!(out, "$enddefinitions $end");

        for s in &self.samples {
            let ns = s.time_fs / 1_000_000;
            let _ = writeln!(out, "#{ns}");
            for (i, name) in net_names.iter().enumerate() {
                let sym = format!("r{i}");
                if let Some(val) = s.dac_registers.get(name) {
                    if val.is_2state() {
                        let _ = writeln!(out, "b{:016b} {sym}", val.aval & 0xFFFF);
                    } else {
                        let _ = writeln!(out, "bx {sym}");
                    }
                }
            }
            let _ = writeln!(out, "r{:.6} bar", s.bar_transmission);
            let _ = writeln!(out, "r{:.6} crs", s.cross_transmission);
            let phi0 = s.phase_angles_rad.first().copied().unwrap_or(0.0);
            if phi0.is_finite() {
                let _ = writeln!(out, "r{:.6} phi0", phi0);
            }
        }
        out
    }

    /// Export recorded samples to CSV for Python / Jupyter / MATLAB analysis.
    pub fn to_csv(&self) -> String {
        let mut out = String::from(
            "time_ns,bar_transmission,cross_transmission,phi0_rad,v0_v,is_unknown_x\n",
        );
        for s in &self.samples {
            let ns = s.time_fs / 1_000_000;
            let phi0 = s.phase_angles_rad.first().copied().unwrap_or(0.0);
            let v0 = s.heater_voltages_v.first().copied().unwrap_or(0.0);
            let _ = writeln!(
                out,
                "{ns},{:.6},{:.6},{:.6},{:.6},{}",
                s.bar_transmission, s.cross_transmission, phi0, v0, s.is_unknown_x
            );
        }
        out
    }
}
