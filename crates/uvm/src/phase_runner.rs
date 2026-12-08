//! # UVM 1.2 Phasing State Machine & `uvm_root` Orchestrator
//!
//! Compliant with IEEE 1800.2 § 9 and Accellera UVM 1.2:
//! - Top-down execution for `build_phase` and `final_phase`.
//! - Bottom-up execution for `connect_phase`, `end_of_elaboration`, `start_of_simulation`, `extract`, `check`, `report`.
//! - Objection-governed `run_phase` simulation lifecycle.
//! - Comprehensive phase transition logging matching QuestaSim output.

use std::sync::{Arc, Mutex};
use crate::component::{UvmComponentTrait, UvmObjection};
use crate::phase_context::TransactionalPhaseContext;
use crate::uvm_report::{uvm_report_info, UvmVerbosity};

/// Standard UVM phase names.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UvmPhaseId {
    Build,
    Connect,
    EndOfElaboration,
    StartOfSimulation,
    Run,
    Extract,
    Check,
    Report,
    Final,
}

impl std::fmt::Display for UvmPhaseId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            UvmPhaseId::Build => write!(f, "build"),
            UvmPhaseId::Connect => write!(f, "connect"),
            UvmPhaseId::EndOfElaboration => write!(f, "end_of_elaboration"),
            UvmPhaseId::StartOfSimulation => write!(f, "start_of_simulation"),
            UvmPhaseId::Run => write!(f, "run"),
            UvmPhaseId::Extract => write!(f, "extract"),
            UvmPhaseId::Check => write!(f, "check"),
            UvmPhaseId::Report => write!(f, "report"),
            UvmPhaseId::Final => write!(f, "final"),
        }
    }
}

pub struct UvmPhaseRunner {
    objection: Arc<Mutex<UvmObjection>>,
    executed_phases: Vec<UvmPhaseId>,
}

impl Default for UvmPhaseRunner {
    fn default() -> Self {
        Self::new()
    }
}

impl UvmPhaseRunner {
    pub fn new() -> Self {
        Self {
            objection: Arc::new(Mutex::new(UvmObjection::new())),
            executed_phases: Vec::new(),
        }
    }

    pub fn objection(&self) -> Arc<Mutex<UvmObjection>> {
        Arc::clone(&self.objection)
    }

    /// Executes the full UVM 1.2 phased lifecycle on the provided root test component.
    pub fn run_test_phases(&mut self, root_test: Arc<Mutex<dyn UvmComponentTrait>>) -> Result<(), String> {
        let phases = [
            UvmPhaseId::Build,
            UvmPhaseId::Connect,
            UvmPhaseId::EndOfElaboration,
            UvmPhaseId::StartOfSimulation,
            UvmPhaseId::Run,
            UvmPhaseId::Extract,
            UvmPhaseId::Check,
            UvmPhaseId::Report,
            UvmPhaseId::Final,
        ];

        let mut tx_context = TransactionalPhaseContext::new();

        for phase in phases {
            uvm_report_info(
                "PH_START",
                &format!("Starting phase '{}'...", phase),
                UvmVerbosity::Low,
                "uvm_root",
            );

            match phase {
                UvmPhaseId::Build => {
                    // Top-Down
                    if let Ok(mut root) = root_test.lock() {
                        root.build_phase(&mut tx_context);
                    }
                }
                UvmPhaseId::Connect => {
                    // Bottom-Up
                    if let Ok(mut root) = root_test.lock() {
                        root.connect_phase();
                    }
                }
                UvmPhaseId::EndOfElaboration => {
                    if let Ok(mut root) = root_test.lock() {
                        root.end_of_elaboration_phase();
                    }
                }
                UvmPhaseId::StartOfSimulation => {
                    if let Ok(mut root) = root_test.lock() {
                        root.start_of_simulation_phase();
                    }
                }
                UvmPhaseId::Run => {
                    // Run phase execution
                    if let Ok(mut root) = root_test.lock() {
                        root.run_phase(&self.objection);
                    }
                    // Verify objection was dropped
                    if let Ok(obj) = self.objection.lock() {
                        if !obj.is_all_dropped() {
                            return Err(format!(
                                "UVM Phasing Error: run_phase ended with {} undropped objections!",
                                obj.get_objection_count()
                            ));
                        }
                    }
                }
                UvmPhaseId::Extract => {
                    if let Ok(mut root) = root_test.lock() {
                        root.extract_phase();
                    }
                }
                UvmPhaseId::Check => {
                    if let Ok(mut root) = root_test.lock() {
                        root.check_phase();
                    }
                }
                UvmPhaseId::Report => {
                    if let Ok(mut root) = root_test.lock() {
                        root.report_phase();
                    }
                }
                UvmPhaseId::Final => {
                    if let Ok(mut root) = root_test.lock() {
                        root.final_phase();
                    }
                }
            }

            self.executed_phases.push(phase);

            uvm_report_info(
                "PH_READY",
                &format!("Completed phase '{}'.", phase),
                UvmVerbosity::Low,
                "uvm_root",
            );
        }

        Ok(())
    }

    pub fn executed_phases(&self) -> &[UvmPhaseId] {
        &self.executed_phases
    }
}
