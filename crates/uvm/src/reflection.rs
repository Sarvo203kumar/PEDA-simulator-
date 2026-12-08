//! Multi-Tier Dynamic `$cast` Reflection Engine
//!
//! Re-exports dynamic reflection and ancestor downcasting primitives
//! from `crate::sv_cast`.

pub use crate::sv_cast::*;

/// Legacy trait alias for `SvClass`.
pub type UvmObjectTrait = dyn SvClass;

/// Base component struct implementing query interface for standard base types.
#[derive(Debug, Clone)]
pub struct UvmComponentBase {
    pub name: String,
}

impl UvmComponentBase {
    pub fn new(name: &str) -> Self {
        Self { name: name.to_string() }
    }
}
