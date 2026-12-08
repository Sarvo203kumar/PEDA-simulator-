//! Temporal coupling protocol bridging discrete-event HDL simulation time
//! and steady-state / quasi-static photonic circuit evaluation.

use photon_eda_project::CouplingModeSpec;
use serde::{Deserialize, Serialize};
use sim_core::logic4::Logic4Val;
use std::collections::HashMap;

/// Defines when the HDL discrete-event kernel triggers a photonic domain re-evaluation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CouplingMode {
    /// Photonic state recalculated every `interval_fs` femtoseconds.
    PeriodicLockstep { interval_fs: u64 },
    /// Photonic state recalculated only when a bound DAC register changes.
    EventDriven,
    /// Photonic steady-state evaluated once after HDL simulation finishes.
    PostSimulation,
}

impl CouplingMode {
    pub fn from_spec(spec: CouplingModeSpec, interval_fs: u64) -> Self {
        match spec {
            CouplingModeSpec::EventDriven => Self::EventDriven,
            CouplingModeSpec::PeriodicLockstep => Self::PeriodicLockstep {
                interval_fs: interval_fs.max(1),
            },
            CouplingModeSpec::PostSimulation => Self::PostSimulation,
        }
    }
}

/// Tracks temporal synchronization and dirty DAC register states.
#[derive(Debug, Clone)]
pub struct TemporalCoupler {
    pub mode: CouplingMode,
    pub last_sync_fs: Option<u64>,
    pub sync_count: u64,
    last_dac_values: HashMap<String, Logic4Val>,
}

impl TemporalCoupler {
    pub fn new(mode: CouplingMode) -> Self {
        Self {
            mode,
            last_sync_fs: None,
            sync_count: 0,
            last_dac_values: HashMap::new(),
        }
    }

    /// Determines whether the photonic engine must be re-evaluated at `time_fs`
    /// given the current HDL register values.
    pub fn should_sync(
        &mut self,
        time_fs: u64,
        bound_hdl_regs: &HashMap<String, Logic4Val>,
        is_end_of_sim: bool,
    ) -> bool {
        match self.mode {
            CouplingMode::PostSimulation => {
                if is_end_of_sim {
                    self.record_sync(time_fs, bound_hdl_regs);
                    true
                } else {
                    false
                }
            }
            CouplingMode::PeriodicLockstep { interval_fs } => {
                let due = match self.last_sync_fs {
                    None => true,
                    Some(prev) => time_fs >= prev.saturating_add(interval_fs),
                };
                if due || is_end_of_sim {
                    self.record_sync(time_fs, bound_hdl_regs);
                    true
                } else {
                    false
                }
            }
            CouplingMode::EventDriven => {
                let dirty = self.last_sync_fs.is_none()
                    || bound_hdl_regs.iter().any(|(k, v)| {
                        self.last_dac_values.get(k) != Some(v)
                    });
                if dirty {
                    self.record_sync(time_fs, bound_hdl_regs);
                    true
                } else {
                    false
                }
            }
        }
    }

    fn record_sync(&mut self, time_fs: u64, regs: &HashMap<String, Logic4Val>) {
        self.last_sync_fs = Some(time_fs);
        self.sync_count += 1;
        for (k, &v) in regs {
            self.last_dac_values.insert(k.clone(), v);
        }
    }
}
