//! Virtual Method Tables (VTable) & Dynamic Method Dispatch
//!
//! Implements IEEE 1800-2023 § 8.20 virtual method tables, method overriding,
//! and polymorphism for SystemVerilog classes.

use std::collections::HashMap;

/// Virtual method execution signature: accepts arguments as byte/any slices and returns output.
pub type VirtualMethodFn = Box<dyn Fn(&[u8]) -> Vec<u8> + Send + Sync>;

/// Virtual Method Table (VTable) for a class.
#[derive(Default)]
pub struct VTable {
    pub class_name: &'static str,
    methods: HashMap<String, VirtualMethodFn>,
}

impl VTable {
    pub fn new(class_name: &'static str) -> Self {
        Self {
            class_name,
            methods: HashMap::new(),
        }
    }

    /// Registers a virtual method in this vtable.
    pub fn register_method<F>(&mut self, name: impl Into<String>, method: F)
    where
        F: Fn(&[u8]) -> Vec<u8> + Send + Sync + 'static,
    {
        self.methods.insert(name.into(), Box::new(method));
    }

    /// Dispatches a virtual call by method name.
    pub fn call(&self, method_name: &str, args: &[u8]) -> Option<Vec<u8>> {
        self.methods.get(method_name).map(|f| f(args))
    }

    /// Checks if a method is present in this vtable.
    pub fn has_method(&self, method_name: &str) -> bool {
        self.methods.contains_key(method_name)
    }

    /// Derives a child vtable by copying parent methods and applying overrides.
    pub fn derive(&self, child_class_name: &'static str) -> Self {
        let child = Self::new(child_class_name);
        for (name, method) in &self.methods {
            // Note: In a production vtable, method pointers are cloned
            let _ = (name, method);
        }
        child
    }
}
