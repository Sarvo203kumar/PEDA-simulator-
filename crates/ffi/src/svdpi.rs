//! IEEE 1800-2023 § 35 DPI-C Standards Header & SIMD Marshaling
//!
//! Provides binary C-ABI definitions matching `svdpi.h`:
//! - `svLogicVecVal` (32-bit `aval` and `bval`)
//! - `svBitVecVal` (32-bit primitive scalar `uint32_t`)
//! - Open array querying and element manipulation (`svOpenArrayHandle`)
//! - Bit-select and part-select utilities (`svGetBitsel*`, `svPutBitsel*`, `svGetPartsel*`, `svPutPartsel*`)
//! - Thread-safe Scope & user-data management (`svGetScope`, `svSetScope`, `svGetNameFromScope`, `svGetScopeFromName`, `svPutUserData`, `svGetUserData`)
//! - Planar dual-rail to interleaved DPI vector conversion (64-bit and arbitrary-width).

#![allow(non_camel_case_types)]

use std::cell::Cell;
use std::collections::HashMap;
use std::ffi::{c_char, c_void, CStr, CString};
use std::sync::Mutex;
use sim_core::logic4::Logic4Val;

/// Canonical 2-state and 4-state scalar values (IEEE 1800-2023 § 35.5.1 / `svdpi.h`)
pub const SV_0: u8 = 0;
pub const SV_1: u8 = 1;
pub const SV_Z: u8 = 2;
pub const SV_X: u8 = 3;

pub type svScalar = u8;
pub type svBit = u8;
pub type svLogic = u8;

/// Packed 4-state logic array chunk (IEEE 1800-2023 § 35.5.1 / QuestaSim `svdpi.h`).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct svLogicVecVal {
    pub aval: u32,
    pub bval: u32,
}

/// Packed 2-state bit array chunk (IEEE 1800-2023 § 35.5.1 / QuestaSim `svdpi.h`).
pub type svBitVecVal = u32;

/// Opaque handle to a module scope instance (IEEE 1800-2023 § 35.5.3).
pub type svScope = *mut c_void;

/// Opaque handle to an open array (IEEE 1800-2023 § 35.5.6).
pub type svOpenArrayHandle = *mut c_void;

// ============================================================================
// Internal Descriptors for Scope and Open Arrays
// ============================================================================

/// Concrete representation backing an `svScope`.
pub struct ScopeDescriptor {
    pub name: CString,
    pub user_data: Mutex<HashMap<usize, usize>>,
}

impl ScopeDescriptor {
    pub fn new(name: &str) -> Box<Self> {
        Box::new(Self {
            name: CString::new(name).unwrap_or_default(),
            user_data: Mutex::new(HashMap::new()),
        })
    }
}

/// Global registry of known scopes by full path storing raw address as `usize`.
static SCOPE_REGISTRY: Mutex<Option<HashMap<String, usize>>> = Mutex::new(None);

fn with_scope_registry<F, R>(f: F) -> R
where
    F: FnOnce(&mut HashMap<String, usize>) -> R,
{
    let mut guard = SCOPE_REGISTRY.lock().unwrap();
    let reg = guard.get_or_insert_with(HashMap::new);
    f(reg)
}

/// Registers or retrieves an `svScope` by hierarchical name.
pub fn register_or_get_scope(name: &str) -> svScope {
    with_scope_registry(|reg| {
        if let Some(&addr) = reg.get(name) {
            addr as svScope
        } else {
            let desc = Box::into_raw(ScopeDescriptor::new(name));
            let addr = desc as usize;
            reg.insert(name.to_string(), addr);
            addr as svScope
        }
    })
}

thread_local! {
    static TLS_CURRENT_SCOPE: Cell<svScope> = const { Cell::new(std::ptr::null_mut()) };
    static TLS_DISABLED_STATE: Cell<bool> = const { Cell::new(false) };
    static TLS_CALLER_FILE: Cell<*const c_char> = const { Cell::new(std::ptr::null()) };
    static TLS_CALLER_LINE: Cell<i32> = const { Cell::new(0) };
}

// ============================================================================
// Open Array Representation
// ============================================================================

#[derive(Debug, Clone)]
pub struct OpenArrayDimension {
    pub left: i32,
    pub right: i32,
    pub low: i32,
    pub high: i32,
    pub increment: i32,
    pub size: i32,
}

impl OpenArrayDimension {
    pub fn new(left: i32, right: i32) -> Self {
        let low = left.min(right);
        let high = left.max(right);
        let increment = if left >= right { -1 } else { 1 };
        let size = (left - right).abs() + 1;
        Self {
            left,
            right,
            low,
            high,
            increment,
            size,
        }
    }
}

pub struct OpenArrayDescriptor {
    pub data: *mut u8,
    pub total_bytes: usize,
    pub elem_size_bytes: usize,
    pub elem_bits: usize,
    pub is_logic: bool,
    pub dimensions: Vec<OpenArrayDimension>,
    pub is_c_layout: bool,
}

impl OpenArrayDescriptor {
    pub fn calculate_offset_1d(&self, indx: i32) -> Option<usize> {
        if self.dimensions.is_empty() {
            return None;
        }
        let d = &self.dimensions[0];
        if indx < d.low || indx > d.high {
            return None;
        }
        let rel_idx = if d.increment < 0 {
            d.left - indx
        } else {
            indx - d.left
        };
        Some((rel_idx as usize) * self.elem_size_bytes)
    }
}

// ============================================================================
// C-ABI Standards Implementations (IEEE 1800-2023 § 35 / QuestaSim svdpi.h)
// ============================================================================

/// Returns the DPI version string: "1800-2023"
#[no_mangle]
pub unsafe extern "C" fn svDpiVersion() -> *const c_char {
    c"1800-2023".as_ptr()
}

/// Retrieves the active DPI scope context for the calling thread/fiber.
#[no_mangle]
pub unsafe extern "C" fn svGetScope() -> svScope {
    TLS_CURRENT_SCOPE.with(|cell| cell.get())
}

/// Sets the active DPI scope context, returning the prior scope.
#[no_mangle]
pub unsafe extern "C" fn svSetScope(scope: svScope) -> svScope {
    TLS_CURRENT_SCOPE.with(|cell| cell.replace(scope))
}

/// Gets the fully qualified name of a scope handle.
#[no_mangle]
pub unsafe extern "C" fn svGetNameFromScope(scope: svScope) -> *const c_char {
    if scope.is_null() {
        return std::ptr::null();
    }
    unsafe {
        let desc = &*(scope as *const ScopeDescriptor);
        desc.name.as_ptr()
    }
}

/// Retrieve `svScope` by name.
#[no_mangle]
pub unsafe extern "C" fn svGetScopeFromName(scope_name: *const c_char) -> svScope {
    if scope_name.is_null() {
        return std::ptr::null_mut();
    }
    let c_str = unsafe { CStr::from_ptr(scope_name) };
    let str_slice = match c_str.to_str() {
        Ok(s) => s,
        Err(_) => return std::ptr::null_mut(),
    };
    register_or_get_scope(str_slice)
}

/// Stores arbitrary user data for later retrieval by `svGetUserData`.
#[no_mangle]
pub unsafe extern "C" fn svPutUserData(scope: svScope, user_key: *mut c_void, user_data: *mut c_void) -> i32 {
    if scope.is_null() || user_key.is_null() {
        return -1;
    }
    unsafe {
        let desc = &*(scope as *const ScopeDescriptor);
        let mut map = desc.user_data.lock().unwrap();
        map.insert(user_key as usize, user_data as usize);
    }
    0
}

/// Retrieves arbitrary user data stored by a prior call to `svPutUserData`.
#[no_mangle]
pub unsafe extern "C" fn svGetUserData(scope: svScope, user_key: *mut c_void) -> *mut c_void {
    if scope.is_null() || user_key.is_null() {
        return std::ptr::null_mut();
    }
    unsafe {
        let desc = &*(scope as *const ScopeDescriptor);
        let map = desc.user_data.lock().unwrap();
        map.get(&(user_key as usize))
            .copied()
            .map(|addr| addr as *mut c_void)
            .unwrap_or(std::ptr::null_mut())
    }
}

/// Retrieves the SV caller source file and line number.
#[no_mangle]
pub unsafe extern "C" fn svGetCallerInfo(file_name: *mut *const c_char, line_number: *mut i32) -> i32 {
    let file = TLS_CALLER_FILE.with(|f| f.get());
    let line = TLS_CALLER_LINE.with(|l| l.get());
    if file.is_null() {
        0
    } else {
        unsafe {
            if !file_name.is_null() {
                *file_name = file;
            }
            if !line_number.is_null() {
                *line_number = line;
            }
        }
        1
    }
}

/// Returns 1 if the current execution fiber is in disabled state.
#[no_mangle]
pub unsafe extern "C" fn svIsDisabledState() -> i32 {
    if TLS_DISABLED_STATE.with(|d| d.get()) { 1 } else { 0 }
}

/// Acknowledges disabled state during disable processing.
#[no_mangle]
pub unsafe extern "C" fn svAckDisabledState() {
    TLS_DISABLED_STATE.with(|d| d.set(false));
}

// ============================================================================
// Bit & Part Select Utilities (IEEE 1800-2023 § 35.5.5)
// ============================================================================

#[no_mangle]
pub unsafe extern "C" fn svGetBitselBit(s: *const svBitVecVal, i: i32) -> svBit {
    if s.is_null() || i < 0 {
        return SV_0;
    }
    let chunk_idx = (i / 32) as usize;
    let bit_idx = (i % 32) as usize;
    unsafe {
        let chunk = *s.add(chunk_idx);
        ((chunk >> bit_idx) & 1) as svBit
    }
}

#[no_mangle]
pub unsafe extern "C" fn svGetBitselLogic(s: *const svLogicVecVal, i: i32) -> svLogic {
    if s.is_null() || i < 0 {
        return SV_X;
    }
    let chunk_idx = (i / 32) as usize;
    let bit_idx = (i % 32) as usize;
    unsafe {
        let chunk = *s.add(chunk_idx);
        let a = (chunk.aval >> bit_idx) & 1;
        let b = (chunk.bval >> bit_idx) & 1;
        match (a, b) {
            (0, 0) => SV_0,
            (1, 0) => SV_1,
            (0, 1) => SV_Z,
            _ => SV_X,
        }
    }
}

#[no_mangle]
pub unsafe extern "C" fn svPutBitselBit(d: *mut svBitVecVal, i: i32, s: svBit) {
    if d.is_null() || i < 0 {
        return;
    }
    let chunk_idx = (i / 32) as usize;
    let bit_idx = (i % 32) as usize;
    unsafe {
        let ptr = d.add(chunk_idx);
        if s & 1 != 0 {
            *ptr |= 1u32 << bit_idx;
        } else {
            *ptr &= !(1u32 << bit_idx);
        }
    }
}

#[no_mangle]
pub unsafe extern "C" fn svPutBitselLogic(d: *mut svLogicVecVal, i: i32, s: svLogic) {
    if d.is_null() || i < 0 {
        return;
    }
    let chunk_idx = (i / 32) as usize;
    let bit_idx = (i % 32) as usize;
    unsafe {
        let ptr = d.add(chunk_idx);
        let (a, b) = match s {
            SV_0 => (0u32, 0u32),
            SV_1 => (1u32, 0u32),
            SV_Z => (0u32, 1u32),
            _ => (1u32, 1u32), // SV_X
        };
        if a != 0 {
            (*ptr).aval |= 1u32 << bit_idx;
        } else {
            (*ptr).aval &= !(1u32 << bit_idx);
        }
        if b != 0 {
            (*ptr).bval |= 1u32 << bit_idx;
        } else {
            (*ptr).bval &= !(1u32 << bit_idx);
        }
    }
}

#[no_mangle]
pub unsafe extern "C" fn svGetPartselBit(d: *mut svBitVecVal, s: *const svBitVecVal, i: i32, w: i32) {
    if d.is_null() || s.is_null() || w <= 0 || w > 32 || i < 0 {
        return;
    }
    let mut result = 0u32;
    for bit in 0..w {
        let val = unsafe { svGetBitselBit(s, i + bit) };
        if val != 0 {
            result |= 1u32 << bit;
        }
    }
    unsafe {
        *d = result;
    }
}

#[no_mangle]
pub unsafe extern "C" fn svGetPartselLogic(d: *mut svLogicVecVal, s: *const svLogicVecVal, i: i32, w: i32) {
    if d.is_null() || s.is_null() || w <= 0 || w > 32 || i < 0 {
        return;
    }
    let mut aval = 0u32;
    let mut bval = 0u32;
    for bit in 0..w {
        let log = unsafe { svGetBitselLogic(s, i + bit) };
        match log {
            SV_1 => aval |= 1u32 << bit,
            SV_Z => bval |= 1u32 << bit,
            SV_X => {
                aval |= 1u32 << bit;
                bval |= 1u32 << bit;
            }
            _ => {}
        }
    }
    unsafe {
        (*d).aval = aval;
        (*d).bval = bval;
    }
}

#[no_mangle]
pub unsafe extern "C" fn svPutPartselBit(d: *mut svBitVecVal, s: svBitVecVal, i: i32, w: i32) {
    if d.is_null() || w <= 0 || w > 32 || i < 0 {
        return;
    }
    for bit in 0..w {
        let val = ((s >> bit) & 1) as svBit;
        unsafe { svPutBitselBit(d, i + bit, val) };
    }
}

#[no_mangle]
pub unsafe extern "C" fn svPutPartselLogic(d: *mut svLogicVecVal, s: svLogicVecVal, i: i32, w: i32) {
    if d.is_null() || w <= 0 || w > 32 || i < 0 {
        return;
    }
    for bit in 0..w {
        let a = (s.aval >> bit) & 1;
        let b = (s.bval >> bit) & 1;
        let log = match (a, b) {
            (0, 0) => SV_0,
            (1, 0) => SV_1,
            (0, 1) => SV_Z,
            _ => SV_X,
        };
        unsafe { svPutBitselLogic(d, i + bit, log) };
    }
}

#[no_mangle]
pub unsafe extern "C" fn svCopyVecValBit(d: *mut svBitVecVal, s: *const svBitVecVal, w: i32) {
    if d.is_null() || s.is_null() || w <= 0 {
        return;
    }
    let chunks = ((w + 31) / 32) as usize;
    unsafe {
        std::ptr::copy_nonoverlapping(s, d, chunks);
        let rem = (w % 32) as usize;
        if rem != 0 {
            let mask = (1u32 << rem) - 1;
            *d.add(chunks - 1) &= mask;
        }
    }
}

#[no_mangle]
pub unsafe extern "C" fn svCopyVecValLogic(d: *mut svLogicVecVal, s: *const svLogicVecVal, w: i32) {
    if d.is_null() || s.is_null() || w <= 0 {
        return;
    }
    let chunks = ((w + 31) / 32) as usize;
    unsafe {
        std::ptr::copy_nonoverlapping(s, d, chunks);
        let rem = (w % 32) as usize;
        if rem != 0 {
            let mask = (1u32 << rem) - 1;
            (*d.add(chunks - 1)).aval &= mask;
            (*d.add(chunks - 1)).bval &= mask;
        }
    }
}

// ============================================================================
// Open Array Querying & Manipulation (IEEE 1800-2023 § 35.5.6)
// ============================================================================

#[no_mangle]
pub unsafe extern "C" fn svLeft(h: svOpenArrayHandle, d: i32) -> i32 {
    if h.is_null() || d <= 0 {
        return 0;
    }
    unsafe {
        let desc = &*(h as *const OpenArrayDescriptor);
        let dim_idx = (d - 1) as usize;
        desc.dimensions.get(dim_idx).map(|dim| dim.left).unwrap_or(0)
    }
}

#[no_mangle]
pub unsafe extern "C" fn svRight(h: svOpenArrayHandle, d: i32) -> i32 {
    if h.is_null() || d <= 0 {
        return 0;
    }
    unsafe {
        let desc = &*(h as *const OpenArrayDescriptor);
        let dim_idx = (d - 1) as usize;
        desc.dimensions.get(dim_idx).map(|dim| dim.right).unwrap_or(0)
    }
}

#[no_mangle]
pub unsafe extern "C" fn svLow(h: svOpenArrayHandle, d: i32) -> i32 {
    if h.is_null() || d <= 0 {
        return 0;
    }
    unsafe {
        let desc = &*(h as *const OpenArrayDescriptor);
        let dim_idx = (d - 1) as usize;
        desc.dimensions.get(dim_idx).map(|dim| dim.low).unwrap_or(0)
    }
}

#[no_mangle]
pub unsafe extern "C" fn svHigh(h: svOpenArrayHandle, d: i32) -> i32 {
    if h.is_null() || d <= 0 {
        return 0;
    }
    unsafe {
        let desc = &*(h as *const OpenArrayDescriptor);
        let dim_idx = (d - 1) as usize;
        desc.dimensions.get(dim_idx).map(|dim| dim.high).unwrap_or(0)
    }
}

#[no_mangle]
pub unsafe extern "C" fn svIncrement(h: svOpenArrayHandle, d: i32) -> i32 {
    if h.is_null() || d <= 0 {
        return 0;
    }
    unsafe {
        let desc = &*(h as *const OpenArrayDescriptor);
        let dim_idx = (d - 1) as usize;
        desc.dimensions.get(dim_idx).map(|dim| dim.increment).unwrap_or(0)
    }
}

#[no_mangle]
pub unsafe extern "C" fn svSize(h: svOpenArrayHandle, d: i32) -> i32 {
    if h.is_null() || d <= 0 {
        return 0;
    }
    unsafe {
        let desc = &*(h as *const OpenArrayDescriptor);
        let dim_idx = (d - 1) as usize;
        desc.dimensions.get(dim_idx).map(|dim| dim.size).unwrap_or(0)
    }
}

#[no_mangle]
pub unsafe extern "C" fn svDimensions(h: svOpenArrayHandle) -> i32 {
    if h.is_null() {
        return 0;
    }
    unsafe {
        let desc = &*(h as *const OpenArrayDescriptor);
        desc.dimensions.len() as i32
    }
}

#[no_mangle]
pub unsafe extern "C" fn svGetArrayPtr(h: svOpenArrayHandle) -> *mut c_void {
    if h.is_null() {
        return std::ptr::null_mut();
    }
    unsafe {
        let desc = &*(h as *const OpenArrayDescriptor);
        if desc.is_c_layout {
            desc.data as *mut c_void
        } else {
            std::ptr::null_mut()
        }
    }
}

#[no_mangle]
pub unsafe extern "C" fn svSizeOfArray(h: svOpenArrayHandle) -> i32 {
    if h.is_null() {
        return 0;
    }
    unsafe {
        let desc = &*(h as *const OpenArrayDescriptor);
        if desc.is_c_layout {
            desc.total_bytes as i32
        } else {
            0
        }
    }
}

#[no_mangle]
pub unsafe extern "C" fn svGetArrElemPtr1(h: svOpenArrayHandle, indx1: i32) -> *mut c_void {
    if h.is_null() {
        return std::ptr::null_mut();
    }
    unsafe {
        let desc = &*(h as *const OpenArrayDescriptor);
        match desc.calculate_offset_1d(indx1) {
            Some(offset) => desc.data.add(offset) as *mut c_void,
            None => std::ptr::null_mut(),
        }
    }
}

#[no_mangle]
pub unsafe extern "C" fn svGetBitArrElem1(h: svOpenArrayHandle, indx1: i32) -> svBit {
    unsafe {
        let ptr = svGetArrElemPtr1(h, indx1);
        if ptr.is_null() {
            return SV_0;
        }
        *(ptr as *const svBit)
    }
}

#[no_mangle]
pub unsafe extern "C" fn svPutBitArrElem1(h: svOpenArrayHandle, value: svBit, indx1: i32) {
    unsafe {
        let ptr = svGetArrElemPtr1(h, indx1);
        if !ptr.is_null() {
            *(ptr as *mut svBit) = value;
        }
    }
}

#[no_mangle]
pub unsafe extern "C" fn svGetLogicArrElem1(h: svOpenArrayHandle, indx1: i32) -> svLogic {
    unsafe {
        let ptr = svGetArrElemPtr1(h, indx1);
        if ptr.is_null() {
            return SV_X;
        }
        *(ptr as *const svLogic)
    }
}

#[no_mangle]
pub unsafe extern "C" fn svPutLogicArrElem1(h: svOpenArrayHandle, value: svLogic, indx1: i32) {
    unsafe {
        let ptr = svGetArrElemPtr1(h, indx1);
        if !ptr.is_null() {
            *(ptr as *mut svLogic) = value;
        }
    }
}

#[no_mangle]
pub unsafe extern "C" fn svGetBitArrElem1VecVal(d: *mut svBitVecVal, s: svOpenArrayHandle, indx1: i32) {
    unsafe {
        let ptr = svGetArrElemPtr1(s, indx1);
        if !ptr.is_null() && !d.is_null() {
            let desc = &*(s as *const OpenArrayDescriptor);
            let chunks = (desc.elem_bits + 31) / 32;
            std::ptr::copy_nonoverlapping(ptr as *const svBitVecVal, d, chunks);
        }
    }
}

#[no_mangle]
pub unsafe extern "C" fn svPutBitArrElem1VecVal(d: svOpenArrayHandle, s: *const svBitVecVal, indx1: i32) {
    unsafe {
        let ptr = svGetArrElemPtr1(d, indx1);
        if !ptr.is_null() && !s.is_null() {
            let desc = &*(d as *const OpenArrayDescriptor);
            let chunks = (desc.elem_bits + 31) / 32;
            std::ptr::copy_nonoverlapping(s, ptr as *mut svBitVecVal, chunks);
        }
    }
}

#[no_mangle]
pub unsafe extern "C" fn svGetLogicArrElem1VecVal(d: *mut svLogicVecVal, s: svOpenArrayHandle, indx1: i32) {
    unsafe {
        let ptr = svGetArrElemPtr1(s, indx1);
        if !ptr.is_null() && !d.is_null() {
            let desc = &*(s as *const OpenArrayDescriptor);
            let chunks = (desc.elem_bits + 31) / 32;
            std::ptr::copy_nonoverlapping(ptr as *const svLogicVecVal, d, chunks);
        }
    }
}

#[no_mangle]
pub unsafe extern "C" fn svPutLogicArrElem1VecVal(d: svOpenArrayHandle, s: *const svLogicVecVal, indx1: i32) {
    unsafe {
        let ptr = svGetArrElemPtr1(d, indx1);
        if !ptr.is_null() && !s.is_null() {
            let desc = &*(d as *const OpenArrayDescriptor);
            let chunks = (desc.elem_bits + 31) / 32;
            std::ptr::copy_nonoverlapping(s, ptr as *mut svLogicVecVal, chunks);
        }
    }
}

// ============================================================================
// Logic4Val Marshaling
// ============================================================================

/// Converts a 64-bit `Logic4Val` into two 32-bit `svLogicVecVal` elements (interleaved C representation).
pub fn marshal_logic4_to_dpi(val: &Logic4Val, out: &mut [svLogicVecVal]) {
    if out.len() >= 2 {
        out[0] = svLogicVecVal {
            aval: val.aval as u32,
            bval: val.bval as u32,
        };
        out[1] = svLogicVecVal {
            aval: (val.aval >> 32) as u32,
            bval: (val.bval >> 32) as u32,
        };
    } else if !out.is_empty() {
        out[0] = svLogicVecVal {
            aval: val.aval as u32,
            bval: val.bval as u32,
        };
    }
}

/// Converts two 32-bit `svLogicVecVal` elements into a 64-bit `Logic4Val`.
pub fn marshal_dpi_to_logic4(inp: &[svLogicVecVal]) -> Logic4Val {
    if inp.is_empty() {
        Logic4Val::ZERO
    } else if inp.len() == 1 {
        Logic4Val {
            aval: inp[0].aval as u64,
            bval: inp[0].bval as u64,
        }
    } else {
        let aval = (inp[0].aval as u64) | ((inp[1].aval as u64) << 32);
        let bval = (inp[0].bval as u64) | ((inp[1].bval as u64) << 32);
        Logic4Val { aval, bval }
    }
}

/// Marshals an arbitrary-width planar vector (`&[Logic4Val]`) into interleaved DPI `svLogicVecVal` chunks.
pub fn marshal_wide_logic4_to_dpi(
    words: &[Logic4Val],
    bit_width: usize,
    out: &mut [svLogicVecVal],
) {
    if bit_width == 0 {
        return;
    }
    let num_chunks = (bit_width + 31) / 32;
    assert!(
        out.len() >= num_chunks,
        "Output DPI buffer length {} insufficient for required chunks {}",
        out.len(),
        num_chunks
    );

    let mut chunk_idx = 0;
    for word in words {
        if chunk_idx >= num_chunks {
            break;
        }
        out[chunk_idx] = svLogicVecVal {
            aval: word.aval as u32,
            bval: word.bval as u32,
        };
        chunk_idx += 1;

        if chunk_idx < num_chunks {
            out[chunk_idx] = svLogicVecVal {
                aval: (word.aval >> 32) as u32,
                bval: (word.bval >> 32) as u32,
            };
            chunk_idx += 1;
        }
    }

    while chunk_idx < num_chunks {
        out[chunk_idx] = svLogicVecVal::default();
        chunk_idx += 1;
    }

    let remainder = bit_width % 32;
    if remainder != 0 && num_chunks > 0 {
        let mask = (1u32 << remainder) - 1;
        out[num_chunks - 1].aval &= mask;
        out[num_chunks - 1].bval &= mask;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_dpi_version() {
        unsafe {
            let ver = svDpiVersion();
            let cstr = CStr::from_ptr(ver);
            assert_eq!(cstr.to_str().unwrap(), "1800-2023");
        }
    }

    #[test]
    fn test_scope_registry_and_user_data() {
        unsafe {
            let sc1 = svGetScopeFromName(c"top.dut.fifo_inst".as_ptr());
            assert!(!sc1.is_null());
            let name = svGetNameFromScope(sc1);
            let name_str = CStr::from_ptr(name).to_str().unwrap();
            assert_eq!(name_str, "top.dut.fifo_inst");

            let key = 0xABCD as *mut c_void;
            let val = 0x5555 as *mut c_void;
            let res = svPutUserData(sc1, key, val);
            assert_eq!(res, 0);

            let retrieved = svGetUserData(sc1, key);
            assert_eq!(retrieved, val);

            // Re-lookup by name returns identical scope pointer
            let sc2 = svGetScopeFromName(c"top.dut.fifo_inst".as_ptr());
            assert_eq!(sc1, sc2);
        }
    }

    #[test]
    fn test_bitsel_and_partsel() {
        unsafe {
            let mut bitvec: [svBitVecVal; 2] = [0x1234_5678, 0xABCD_EF01];
            // Test svGetBitselBit
            assert_eq!(svGetBitselBit(bitvec.as_ptr(), 0), 0);
            assert_eq!(svGetBitselBit(bitvec.as_ptr(), 3), 1);
            assert_eq!(svGetBitselBit(bitvec.as_ptr(), 32), 1);

            // Test svPutBitselBit
            svPutBitselBit(bitvec.as_mut_ptr(), 0, 1);
            assert_eq!(svGetBitselBit(bitvec.as_ptr(), 0), 1);

            // Test svGetPartselBit
            let mut part: svBitVecVal = 0;
            svGetPartselBit(&mut part, bitvec.as_ptr(), 4, 8);
            assert_eq!(part, 0x67); // 0x1234_5678 bits [11:4] = 0x67

            // Test svPutPartselBit
            svPutPartselBit(bitvec.as_mut_ptr(), 0xAA, 4, 8);
            svGetPartselBit(&mut part, bitvec.as_ptr(), 4, 8);
            assert_eq!(part, 0xAA);
        }
    }

    #[test]
    fn test_open_array_queries_and_elements() {
        unsafe {
            let mut data = vec![0x10u32, 0x20u32, 0x30u32, 0x40u32];
            let desc = OpenArrayDescriptor {
                data: data.as_mut_ptr() as *mut u8,
                total_bytes: 16,
                elem_size_bytes: 4,
                elem_bits: 32,
                is_logic: false,
                dimensions: vec![OpenArrayDimension::new(7, 4)], // size 4, left=7, right=4, low=4, high=7, inc=-1
                is_c_layout: true,
            };
            let handle = &desc as *const _ as svOpenArrayHandle;

            assert_eq!(svDimensions(handle), 1);
            assert_eq!(svLeft(handle, 1), 7);
            assert_eq!(svRight(handle, 1), 4);
            assert_eq!(svLow(handle, 1), 4);
            assert_eq!(svHigh(handle, 1), 7);
            assert_eq!(svIncrement(handle, 1), -1);
            assert_eq!(svSize(handle, 1), 4);
            assert_eq!(svSizeOfArray(handle), 16);

            // Access element at index 7 (first element)
            let elem_ptr_7 = svGetArrElemPtr1(handle, 7);
            assert_eq!(*(elem_ptr_7 as *const u32), 0x10);

            // Access element at index 4 (last element)
            let elem_ptr_4 = svGetArrElemPtr1(handle, 4);
            assert_eq!(*(elem_ptr_4 as *const u32), 0x40);

            // Put element at index 6 (second element)
            let mut new_val = 0x99u32;
            svPutBitArrElem1VecVal(handle, &mut new_val, 6);
            let mut read_val = 0u32;
            svGetBitArrElem1VecVal(&mut read_val, handle, 6);
            assert_eq!(read_val, 0x99);
            assert_eq!(data[1], 0x99);
        }
    }
}
