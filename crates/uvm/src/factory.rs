//! # UVM 1.2 Factory Architecture (`uvm_factory`)
//!
//! Compliant with IEEE 1800.2 § 8 and Accellera UVM 1.2:
//! - Type-based registration for lightweight polymorphic construction.
//! - Type overrides (`set_type_override`) allowing global replacement of standard components/transactions.
//! - Instance overrides (`set_inst_override`) allowing targeted replacement by hierarchical path.
//! - Factory introspection and summary display (`factory.print()`).

use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

/// Type constructor closure returning a boxed generic object or component representation.
pub type ObjectCreator = Box<dyn Fn(&str) -> Box<dyn std::any::Any + Send + Sync> + Send + Sync>;

#[derive(Clone)]
pub struct TypeOverride {
    pub original_type: String,
    pub override_type: String,
}

#[derive(Clone)]
pub struct InstOverride {
    pub original_type: String,
    pub override_type: String,
    pub full_inst_path: String,
}

pub struct UvmFactory {
    creators: HashMap<String, ObjectCreator>,
    type_overrides: HashMap<String, String>,
    inst_overrides: Vec<InstOverride>,
}

impl Default for UvmFactory {
    fn default() -> Self {
        Self::new()
    }
}

impl UvmFactory {
    pub fn new() -> Self {
        Self {
            creators: HashMap::new(),
            type_overrides: HashMap::new(),
            inst_overrides: Vec::new(),
        }
    }

    /// Registers a type name and constructor closure.
    pub fn register<F>(&mut self, type_name: &str, creator: F)
    where
        F: Fn(&str) -> Box<dyn std::any::Any + Send + Sync> + Send + Sync + 'static,
    {
        self.creators.insert(type_name.to_string(), Box::new(creator));
    }

    /// Sets a global type override.
    pub fn set_type_override(&mut self, original_type: &str, override_type: &str) {
        self.type_overrides.insert(original_type.to_string(), override_type.to_string());
    }

    /// Sets an instance override for a specific hierarchical path.
    pub fn set_inst_override(&mut self, original_type: &str, override_type: &str, full_inst_path: &str) {
        self.inst_overrides.push(InstOverride {
            original_type: original_type.to_string(),
            override_type: override_type.to_string(),
            full_inst_path: full_inst_path.to_string(),
        });
    }

    /// Resolves the effective type name taking instance overrides and type overrides into account.
    pub fn resolve_type(&self, requested_type: &str, inst_path: &str) -> String {
        // 1. Check instance overrides (most specific first)
        for inst_ov in self.inst_overrides.iter().rev() {
            if inst_ov.original_type == requested_type {
                if inst_path == inst_ov.full_inst_path || inst_ov.full_inst_path == "*" || inst_path.ends_with(&inst_ov.full_inst_path) {
                    return inst_ov.override_type.clone();
                }
            }
        }

        // 2. Check global type overrides
        if let Some(target) = self.type_overrides.get(requested_type) {
            return target.clone();
        }

        requested_type.to_string()
    }

    /// Creates an instance using the registered creator for the resolved type.
    pub fn create_object(&self, requested_type: &str, inst_path: &str, name: &str) -> Result<Box<dyn std::any::Any + Send + Sync>, String> {
        let effective_type = self.resolve_type(requested_type, inst_path);
        if let Some(creator) = self.creators.get(&effective_type) {
            Ok(creator(name))
        } else {
            Err(format!("UVM Factory Error: Type '{}' (resolved to '{}') is not registered with the factory.", requested_type, effective_type))
        }
    }

    /// Formats the factory registry and override table matching QuestaSim's `factory.print()`.
    pub fn print_overrides(&self) -> String {
        let mut out = String::new();
        out.push_str("\n#### Factory Configuration (* = any) ####\n\n");
        out.push_str("  No. of registered types: ");
        out.push_str(&format!("{}\n", self.creators.len()));

        if !self.type_overrides.is_empty() {
            out.push_str("\n  Type Overrides:\n");
            out.push_str(&format!("    {:<30} -> {:<30}\n", "Original Type", "Override Type"));
            out.push_str(&format!("    {:-<64}\n", ""));
            for (orig, ov) in &self.type_overrides {
                out.push_str(&format!("    {:<30} -> {:<30}\n", orig, ov));
            }
        }

        if !self.inst_overrides.is_empty() {
            out.push_str("\n  Instance Overrides:\n");
            out.push_str(&format!("    {:<25} {:<25} {:<25}\n", "Original Type", "Override Type", "Path"));
            out.push_str(&format!("    {:-<75}\n", ""));
            for inst in &self.inst_overrides {
                out.push_str(&format!("    {:<25} {:<25} {:<25}\n", inst.original_type, inst.override_type, inst.full_inst_path));
            }
        }
        out
    }
}

static GLOBAL_FACTORY: OnceLock<Arc<Mutex<UvmFactory>>> = OnceLock::new();

pub fn get_global_factory() -> &'static Arc<Mutex<UvmFactory>> {
    GLOBAL_FACTORY.get_or_init(|| Arc::new(Mutex::new(UvmFactory::new())))
}
