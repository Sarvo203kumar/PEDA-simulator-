//! Hierarchical `uvm_config_db`
//!
//! Maps hierarchical scope patterns to typed configuration parameters (`Box<dyn Any + Send + Sync>`).
//! Supports wildcard and prefix matching for component configuration distribution.

use std::any::Any;
use std::collections::HashMap;

pub struct UvmConfigDb {
    entries: HashMap<(String, String), Box<dyn Any + Send + Sync>>,
}

impl Default for UvmConfigDb {
    fn default() -> Self {
        Self::new()
    }
}

impl UvmConfigDb {
    pub fn new() -> Self {
        Self {
            entries: HashMap::new(),
        }
    }

    pub fn set<T: 'static + Send + Sync>(&mut self, scope: &str, field_name: &str, value: T) {
        self.entries.insert(
            (scope.to_string(), field_name.to_string()),
            Box::new(value),
        );
    }

    pub fn get<T: 'static>(&self, scope: &str, field_name: &str) -> Option<&T> {
        // Direct match
        if let Some(boxed) = self.entries.get(&(scope.to_string(), field_name.to_string())) {
            return boxed.downcast_ref::<T>();
        }

        // Wildcard fallback: check "*" scope
        if let Some(boxed) = self.entries.get(&("*".to_string(), field_name.to_string())) {
            return boxed.downcast_ref::<T>();
        }

        None
    }
}
