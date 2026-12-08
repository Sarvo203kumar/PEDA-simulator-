//! Dynamic Reflection & `$cast` Inheritance Engine
//!
//! Implements IEEE 1800-2023 § 8.16 dynamic casting:
//! `$cast(dest, src)` safely downcasts or upcasts across arbitrary inheritance
//! hierarchy depths without memory hazards, returning false on type mismatch.

use std::any::{Any, TypeId};

/// Type descriptor recording a class's inheritance lineage.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClassTypeInfo {
    pub name: &'static str,
    pub type_id: TypeId,
    pub parent_type_info: Option<&'static ClassTypeInfo>,
    pub depth: usize,
}

impl ClassTypeInfo {
    pub const fn new(
        name: &'static str,
        type_id: TypeId,
        parent: Option<&'static ClassTypeInfo>,
        depth: usize,
    ) -> Self {
        Self {
            name,
            type_id,
            parent_type_info: parent,
            depth,
        }
    }

    /// Checks if this class is identical to, or derived from, the target type.
    pub fn is_derived_from(&self, target_type_id: TypeId) -> bool {
        if self.type_id == target_type_id {
            return true;
        }
        let mut curr = self.parent_type_info;
        while let Some(parent) = curr {
            if parent.type_id == target_type_id {
                return true;
            }
            curr = parent.parent_type_info;
        }
        false
    }

    /// Checks if this class is derived from a class with the given name.
    pub fn is_derived_from_name(&self, target_name: &str) -> bool {
        if self.name == target_name {
            return true;
        }
        let mut curr = self.parent_type_info;
        while let Some(parent) = curr {
            if parent.name == target_name {
                return true;
            }
            curr = parent.parent_type_info;
        }
        false
    }
}

/// Core trait implemented by all SystemVerilog class instances.
pub trait SvClass: Any + Send + Sync {
    /// Returns static reflection descriptor for this class.
    fn class_type_info(&self) -> &'static ClassTypeInfo;

    /// Downcast to `&dyn Any`.
    fn as_any(&self) -> &dyn Any;

    /// Downcast to `&mut dyn Any`.
    fn as_any_mut(&mut self) -> &mut dyn Any;

    /// Clones the concrete class instance into a heap box.
    fn clone_box(&self) -> Box<dyn SvClass>;

    /// Trait query interface for dynamic ancestor downcasting.
    fn query_interface(&self, target_type: TypeId) -> Option<&dyn Any>;
    fn query_interface_mut(&mut self, target_type: TypeId) -> Option<&mut dyn Any>;

    /// Formats object contents for display.
    fn convert2string(&self) -> String {
        format!("{}(@{:p})", self.class_type_info().name, self as *const _ as *const ())
    }
}

/// Dynamic `$cast` function conforming to IEEE 1800 § 8.16.
/// Returns `Some(&Target)` if `src` is an instance of `Target` or one of its subclasses;
/// otherwise returns `None`.
pub fn sv_cast<Target: 'static>(src: &dyn SvClass) -> Option<&Target> {
    if src.class_type_info().is_derived_from(TypeId::of::<Target>()) {
        src.query_interface(TypeId::of::<Target>())
            .and_then(|any_ref| any_ref.downcast_ref::<Target>())
            .or_else(|| src.as_any().downcast_ref::<Target>())
    } else {
        None
    }
}

/// Mutable dynamic `$cast` helper.
pub fn sv_cast_mut<Target: 'static>(src: &mut dyn SvClass) -> Option<&mut Target> {
    if src.class_type_info().is_derived_from(TypeId::of::<Target>()) {
        let tid = TypeId::of::<Target>();
        src.query_interface_mut(tid)
            .and_then(|any_ref| any_ref.downcast_mut::<Target>())
    } else {
        None
    }
}
