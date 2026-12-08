//! SystemVerilog Standard Base Classes & Randomization Integration
//!
//! Implements `uvm_void`, `uvm_object`, `uvm_transaction`, `uvm_sequence_item`,
//! and `uvm_component` with full constrained-random `randomize()` support.

use std::any::{Any, TypeId};
use eda_solver::ast::{Constraint, ConstraintBlock, RandomVar};
use eda_solver::solver::CrvSolver;
use crate::sv_cast::{ClassTypeInfo, SvClass};

// -----------------------------------------------------------------------------
// 1. Static Type Information Descriptors
// -----------------------------------------------------------------------------

pub static UVM_VOID_TYPE: ClassTypeInfo = ClassTypeInfo::new(
    "uvm_void",
    TypeId::of::<UvmVoid>(),
    None,
    0,
);

pub static UVM_OBJECT_TYPE: ClassTypeInfo = ClassTypeInfo::new(
    "uvm_object",
    TypeId::of::<UvmObject>(),
    Some(&UVM_VOID_TYPE),
    1,
);

pub static UVM_TRANSACTION_TYPE: ClassTypeInfo = ClassTypeInfo::new(
    "uvm_transaction",
    TypeId::of::<UvmTransaction>(),
    Some(&UVM_OBJECT_TYPE),
    2,
);

pub static UVM_SEQUENCE_ITEM_TYPE: ClassTypeInfo = ClassTypeInfo::new(
    "uvm_sequence_item",
    TypeId::of::<UvmSequenceItem>(),
    Some(&UVM_TRANSACTION_TYPE),
    3,
);

// -----------------------------------------------------------------------------
// 2. Base Classes
// -----------------------------------------------------------------------------

/// Abstract root class of all SystemVerilog objects.
#[derive(Debug, Clone, Default)]
pub struct UvmVoid;

impl SvClass for UvmVoid {
    fn class_type_info(&self) -> &'static ClassTypeInfo {
        &UVM_VOID_TYPE
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }

    fn clone_box(&self) -> Box<dyn SvClass> {
        Box::new(self.clone())
    }

    fn query_interface(&self, target_type: TypeId) -> Option<&dyn Any> {
        if target_type == TypeId::of::<UvmVoid>() {
            Some(self)
        } else {
            None
        }
    }

    fn query_interface_mut(&mut self, target_type: TypeId) -> Option<&mut dyn Any> {
        if target_type == TypeId::of::<UvmVoid>() {
            Some(self)
        } else {
            None
        }
    }
}

/// Primary base class for all data and hierarchical objects in UVM.
#[derive(Debug, Clone)]
pub struct UvmObject {
    pub name: String,
    pub inst_id: u64,
    pub constraint_block: ConstraintBlock,
}

impl UvmObject {
    pub fn new(name: &str) -> Self {
        Self {
            name: name.to_string(),
            inst_id: 0,
            constraint_block: ConstraintBlock::new(format!("{}_cb", name)),
        }
    }

    /// Adds a random variable to this object's constraint block.
    pub fn add_rand_var(&mut self, var: RandomVar) {
        self.constraint_block.add_var(var);
    }

    /// Adds a constraint to this object's constraint block.
    pub fn add_constraint(&mut self, constraint: Constraint) {
        self.constraint_block.add_constraint(constraint);
    }

    /// Solves object constraints using the Two-Tier CRV engine.
    pub fn randomize(&mut self, solver: &mut CrvSolver) -> Result<std::collections::HashMap<String, i64>, String> {
        solver.solve(&self.constraint_block)
    }

    /// Solves object constraints with inline constraints: `randomize() with { ... }`.
    pub fn randomize_with(
        &mut self,
        solver: &mut CrvSolver,
        inline: &[Constraint],
    ) -> Result<std::collections::HashMap<String, i64>, String> {
        solver.solve_with(&self.constraint_block, inline)
    }
}

impl SvClass for UvmObject {
    fn class_type_info(&self) -> &'static ClassTypeInfo {
        &UVM_OBJECT_TYPE
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }

    fn clone_box(&self) -> Box<dyn SvClass> {
        Box::new(self.clone())
    }

    fn query_interface(&self, target_type: TypeId) -> Option<&dyn Any> {
        if target_type == TypeId::of::<UvmObject>() {
            Some(self)
        } else {
            None
        }
    }

    fn query_interface_mut(&mut self, target_type: TypeId) -> Option<&mut dyn Any> {
        if target_type == TypeId::of::<UvmObject>() {
            Some(self)
        } else {
            None
        }
    }

    fn convert2string(&self) -> String {
        format!("uvm_object: '{}' (vars: {})", self.name, self.constraint_block.variables.len())
    }
}

/// Transaction base class capturing timing and transaction ID metadata.
#[derive(Debug, Clone)]
pub struct UvmTransaction {
    pub base: UvmObject,
    pub transaction_id: u64,
    pub accept_time_ps: f64,
    pub begin_time_ps: f64,
    pub end_time_ps: f64,
}

impl UvmTransaction {
    pub fn new(name: &str) -> Self {
        Self {
            base: UvmObject::new(name),
            transaction_id: 1,
            accept_time_ps: 0.0,
            begin_time_ps: 0.0,
            end_time_ps: 0.0,
        }
    }
}

impl SvClass for UvmTransaction {
    fn class_type_info(&self) -> &'static ClassTypeInfo {
        &UVM_TRANSACTION_TYPE
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }

    fn clone_box(&self) -> Box<dyn SvClass> {
        Box::new(self.clone())
    }

    fn query_interface(&self, target_type: TypeId) -> Option<&dyn Any> {
        if target_type == TypeId::of::<UvmTransaction>() {
            Some(self)
        } else if target_type == TypeId::of::<UvmObject>() {
            Some(&self.base)
        } else {
            None
        }
    }

    fn query_interface_mut(&mut self, target_type: TypeId) -> Option<&mut dyn Any> {
        if target_type == TypeId::of::<UvmTransaction>() {
            Some(self)
        } else if target_type == TypeId::of::<UvmObject>() {
            Some(&mut self.base)
        } else {
            None
        }
    }

    fn convert2string(&self) -> String {
        format!("uvm_transaction '{}' (id: {})", self.base.name, self.transaction_id)
    }
}

/// Base class for sequence items generated by verification sequences.
#[derive(Debug, Clone)]
pub struct UvmSequenceItem {
    pub trans: UvmTransaction,
    pub sequence_id: u32,
    pub item_priority: i32,
}

impl UvmSequenceItem {
    pub fn new(name: &str) -> Self {
        Self {
            trans: UvmTransaction::new(name),
            sequence_id: 0,
            item_priority: -1,
        }
    }
}

impl SvClass for UvmSequenceItem {
    fn class_type_info(&self) -> &'static ClassTypeInfo {
        &UVM_SEQUENCE_ITEM_TYPE
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }

    fn clone_box(&self) -> Box<dyn SvClass> {
        Box::new(self.clone())
    }

    fn query_interface(&self, target_type: TypeId) -> Option<&dyn Any> {
        if target_type == TypeId::of::<UvmSequenceItem>() {
            Some(self)
        } else if target_type == TypeId::of::<UvmTransaction>() {
            Some(&self.trans)
        } else if target_type == TypeId::of::<UvmObject>() {
            Some(&self.trans.base)
        } else {
            None
        }
    }

    fn query_interface_mut(&mut self, target_type: TypeId) -> Option<&mut dyn Any> {
        if target_type == TypeId::of::<UvmSequenceItem>() {
            Some(self)
        } else if target_type == TypeId::of::<UvmTransaction>() {
            Some(&mut self.trans)
        } else if target_type == TypeId::of::<UvmObject>() {
            Some(&mut self.trans.base)
        } else {
            None
        }
    }

    fn convert2string(&self) -> String {
        format!("uvm_sequence_item '{}' (seq_id: {})", self.trans.base.name, self.sequence_id)
    }
}
