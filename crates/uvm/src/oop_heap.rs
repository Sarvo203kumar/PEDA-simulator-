//! Generational Heap for SystemVerilog Class Instances
//!
//! Manages dynamic class allocations (`new`), object references, and
//! generational index safety, eliminating raw pointer vulnerabilities and use-after-free hazards.

use slotmap::{new_key_type, SlotMap};
use crate::sv_cast::SvClass;

new_key_type! {
    /// Generational reference handle to a heap-allocated SystemVerilog class instance.
    pub struct ClassHandle;
}

/// Heap container storing active SystemVerilog class objects.
pub struct SvClassHeap {
    objects: SlotMap<ClassHandle, Box<dyn SvClass>>,
    total_allocations: u64,
}

impl Default for SvClassHeap {
    fn default() -> Self {
        Self::new()
    }
}

impl SvClassHeap {
    pub fn new() -> Self {
        Self {
            objects: SlotMap::with_key(),
            total_allocations: 0,
        }
    }

    /// Allocates a new class object on the heap and returns its generational handle.
    pub fn allocate<T: SvClass + 'static>(&mut self, obj: T) -> ClassHandle {
        self.total_allocations += 1;
        self.objects.insert(Box::new(obj))
    }

    /// Allocates an already boxed class object.
    pub fn allocate_boxed(&mut self, boxed: Box<dyn SvClass>) -> ClassHandle {
        self.total_allocations += 1;
        self.objects.insert(boxed)
    }

    /// Immutably accesses an object on the heap by handle.
    pub fn get(&self, handle: ClassHandle) -> Option<&dyn SvClass> {
        self.objects.get(handle).map(|b| b.as_ref())
    }

    /// Mutably accesses an object on the heap by handle.
    pub fn get_mut(&mut self, handle: ClassHandle) -> Option<&mut dyn SvClass> {
        self.objects.get_mut(handle).map(|b| b.as_mut())
    }

    /// Frees/deallocates an object from the heap.
    pub fn free(&mut self, handle: ClassHandle) -> bool {
        self.objects.remove(handle).is_some()
    }

    /// Clones an object on the heap, producing a new independent instance (shallow/deep copy).
    pub fn clone_object(&mut self, handle: ClassHandle) -> Option<ClassHandle> {
        let boxed = self.get(handle)?.clone_box();
        Some(self.allocate_boxed(boxed))
    }

    /// Total number of currently active objects on the heap.
    pub fn active_count(&self) -> usize {
        self.objects.len()
    }

    /// Cumulative number of allocations performed since heap creation.
    pub fn total_allocations(&self) -> u64 {
        self.total_allocations
    }
}
