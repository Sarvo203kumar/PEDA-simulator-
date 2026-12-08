//! # UVM 1.2 Component Hierarchy & Specialized Components
//!
//! Compliant with IEEE 1800.2 § 9-11 and Accellera UVM 1.2:
//! - Hierarchical naming (`uvm_test_top.env.agent.driver`).
//! - Standard phasing callbacks (`build_phase`, `connect_phase`, `run_phase`, `check_phase`, `report_phase`).
//! - Specialized roles: `uvm_driver`, `uvm_monitor`, `uvm_sequencer`, `uvm_agent`, `uvm_scoreboard`, `uvm_env`, `uvm_test`.
//! - Agent active/passive modes (`UvmActivePassiveEnum`).

use std::any::Any;
use std::sync::{Arc, Mutex};
use crate::phase_context::TransactionalPhaseContext;

/// Agent operating mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UvmActivePassiveEnum {
    UvmActive,
    UvmPassive,
}

/// Objection tracking mechanism for controlling the duration of `run_phase`.
#[derive(Debug, Default)]
pub struct UvmObjection {
    count: usize,
    history: Vec<String>,
}

impl UvmObjection {
    pub fn new() -> Self {
        Self {
            count: 0,
            history: Vec::new(),
        }
    }

    pub fn raise_objection(&mut self, context: &str, count: usize, description: &str) {
        self.count += count;
        self.history.push(format!("+{} from '{}' (total {}): {}", count, context, self.count, description));
    }

    pub fn drop_objection(&mut self, context: &str, count: usize, description: &str) {
        if self.count >= count {
            self.count -= count;
        } else {
            self.count = 0;
        }
        self.history.push(format!("-{} from '{}' (remaining {}): {}", count, context, self.count, description));
    }

    pub fn get_objection_count(&self) -> usize {
        self.count
    }

    pub fn is_all_dropped(&self) -> bool {
        self.count == 0
    }
}

/// Phase execution callbacks implemented by UVM components.
pub trait UvmComponentTrait: Send + Sync {
    fn get_name(&self) -> &str;
    fn get_full_name(&self) -> &str;
    fn as_any(&self) -> &dyn Any;
    fn as_any_mut(&mut self) -> &mut dyn Any;

    // Common Phasing Methods
    fn build_phase(&mut self, _phase: &mut TransactionalPhaseContext) {}
    fn connect_phase(&mut self) {}
    fn end_of_elaboration_phase(&mut self) {}
    fn start_of_simulation_phase(&mut self) {}
    fn run_phase(&mut self, _objection: &Arc<Mutex<UvmObjection>>) {}
    fn extract_phase(&mut self) {}
    fn check_phase(&mut self) {}
    fn report_phase(&mut self) {}
    fn final_phase(&mut self) {}
}

/// Generic UVM Component representing a node in the verification component hierarchy.
pub struct UvmComponent {
    pub name: String,
    pub full_name: String,
    pub children: Vec<Arc<Mutex<dyn UvmComponentTrait>>>,
}

impl UvmComponent {
    pub fn new(name: &str, parent_full_name: &str) -> Self {
        let full_name = if parent_full_name.is_empty() {
            name.to_string()
        } else {
            format!("{}.{}", parent_full_name, name)
        };
        Self {
            name: name.to_string(),
            full_name,
            children: Vec::new(),
        }
    }

    pub fn add_child(&mut self, child: Arc<Mutex<dyn UvmComponentTrait>>) {
        self.children.push(child);
    }
}

/// Standard UVM Driver component.
pub struct UvmDriver<REQ: Send + Sync + 'static> {
    pub base: UvmComponent,
    pub driven_transactions: Vec<REQ>,
}

impl<REQ: Send + Sync + 'static> UvmDriver<REQ> {
    pub fn new(name: &str, parent_path: &str) -> Self {
        Self {
            base: UvmComponent::new(name, parent_path),
            driven_transactions: Vec::new(),
        }
    }
}

impl<REQ: Send + Sync + 'static> UvmComponentTrait for UvmDriver<REQ> {
    fn get_name(&self) -> &str {
        &self.base.name
    }
    fn get_full_name(&self) -> &str {
        &self.base.full_name
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

/// Standard UVM Monitor component.
pub struct UvmMonitor {
    pub base: UvmComponent,
    pub sampled_count: usize,
}

impl UvmMonitor {
    pub fn new(name: &str, parent_path: &str) -> Self {
        Self {
            base: UvmComponent::new(name, parent_path),
            sampled_count: 0,
        }
    }
}

impl UvmComponentTrait for UvmMonitor {
    fn get_name(&self) -> &str {
        &self.base.name
    }
    fn get_full_name(&self) -> &str {
        &self.base.full_name
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

/// Standard UVM Sequencer component.
pub struct UvmSequencer<REQ: Send + Sync + 'static> {
    pub base: UvmComponent,
    pub sequence_queue: Vec<REQ>,
}

impl<REQ: Send + Sync + 'static> UvmSequencer<REQ> {
    pub fn new(name: &str, parent_path: &str) -> Self {
        Self {
            base: UvmComponent::new(name, parent_path),
            sequence_queue: Vec::new(),
        }
    }
}

impl<REQ: Send + Sync + 'static> UvmComponentTrait for UvmSequencer<REQ> {
    fn get_name(&self) -> &str {
        &self.base.name
    }
    fn get_full_name(&self) -> &str {
        &self.base.full_name
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

/// Standard UVM Agent component.
pub struct UvmAgent {
    pub base: UvmComponent,
    pub is_active: UvmActivePassiveEnum,
}

impl UvmAgent {
    pub fn new(name: &str, parent_path: &str, is_active: UvmActivePassiveEnum) -> Self {
        Self {
            base: UvmComponent::new(name, parent_path),
            is_active,
        }
    }
}

impl UvmComponentTrait for UvmAgent {
    fn get_name(&self) -> &str {
        &self.base.name
    }
    fn get_full_name(&self) -> &str {
        &self.base.full_name
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

/// Standard UVM Scoreboard component.
pub struct UvmScoreboard {
    pub base: UvmComponent,
    pub match_count: usize,
    pub mismatch_count: usize,
}

impl UvmScoreboard {
    pub fn new(name: &str, parent_path: &str) -> Self {
        Self {
            base: UvmComponent::new(name, parent_path),
            match_count: 0,
            mismatch_count: 0,
        }
    }
}

impl UvmComponentTrait for UvmScoreboard {
    fn get_name(&self) -> &str {
        &self.base.name
    }
    fn get_full_name(&self) -> &str {
        &self.base.full_name
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

/// Standard UVM Environment (`uvm_env`).
pub struct UvmEnv {
    pub base: UvmComponent,
}

impl UvmEnv {
    pub fn new(name: &str, parent_path: &str) -> Self {
        Self {
            base: UvmComponent::new(name, parent_path),
        }
    }
}

impl UvmComponentTrait for UvmEnv {
    fn get_name(&self) -> &str {
        &self.base.name
    }
    fn get_full_name(&self) -> &str {
        &self.base.full_name
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

/// Standard UVM Test root (`uvm_test`).
pub struct UvmTest {
    pub base: UvmComponent,
}

impl UvmTest {
    pub fn new(name: &str) -> Self {
        Self {
            base: UvmComponent::new(name, ""),
        }
    }
}

impl UvmComponentTrait for UvmTest {
    fn get_name(&self) -> &str {
        &self.base.name
    }
    fn get_full_name(&self) -> &str {
        &self.base.full_name
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}
