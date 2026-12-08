//! Stackful Fibers for Blocking DPI-C
//!
//! Manages procedural delays (`#delay`, `@event`) across foreign C tasks using stackful coroutines.
//! Deep-copies foreign pointers into fiber memory to prevent Use-After-Free of caller C stack.

use crate::svdpi::svScope;

pub struct DeepCopyBuffer {
    data: Vec<u8>,
}

impl DeepCopyBuffer {
    pub fn new() -> Self {
        Self { data: Vec::new() }
    }

    /// Deep-copies a foreign raw byte buffer into fiber-owned storage.
    ///
    /// # Safety
    /// Caller must ensure `ptr` points to at least `len` valid initialized bytes.
    pub unsafe fn copy_from_foreign(&mut self, ptr: *const u8, len: usize) {
        self.data.clear();
        self.data.reserve(len);
        let slice = unsafe { std::slice::from_raw_parts(ptr, len) };
        self.data.extend_from_slice(slice);
    }

    pub fn as_slice(&self) -> &[u8] {
        &self.data
    }

    pub fn len(&self) -> usize {
        self.data.len()
    }

    pub fn is_empty(&self) -> bool {
        self.data.is_empty()
    }
}

impl Default for DeepCopyBuffer {
    fn default() -> Self {
        Self::new()
    }
}

pub struct FiberContext {
    pub id: u64,
    pub scope: svScope,
    pub storage: DeepCopyBuffer,
}

impl FiberContext {
    pub fn new(id: u64) -> Self {
        Self {
            id,
            scope: std::ptr::null_mut(),
            storage: DeepCopyBuffer::new(),
        }
    }

    pub fn with_scope(id: u64, scope: svScope) -> Self {
        Self {
            id,
            scope,
            storage: DeepCopyBuffer::new(),
        }
    }
}
