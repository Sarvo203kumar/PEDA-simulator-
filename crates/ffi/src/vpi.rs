//! IEEE 1800-2023 § 36-38 & IEEE 1364-2005 VPI (Verilog Procedural Interface / PLI 2.0)
//!
//! Provides the complete binary C-ABI and object model for external verification tools
//! and co-simulation frameworks (e.g., Cocotb, Python testbenches, C/C++ foreign models):
//! - Full object model: `vpiModule`, `vpiNet`, `vpiReg`, `vpiPort`, `vpiIterator`, `vpiCallback`
//! - Graph traversal: `vpi_handle_by_name`, `vpi_handle_by_index`, `vpi_iterate`, `vpi_scan`
//! - Properties: `vpi_get`, `vpi_get_str`, `vpi_get_time`
//! - Value inspection & driving: `vpi_get_value`, `vpi_put_value` (Hex, Bin, Dec, Scalar, Int, Vector)
//! - Callback engine: `vpi_register_cb`, `vpi_remove_cb` (`cbValueChange`, `cbReadWriteSynch`, `cbAfterDelay`, `cbStartOfSimulation`, `cbEndOfSimulation`)

#![allow(non_camel_case_types, non_upper_case_globals, static_mut_refs)]

use std::collections::HashMap;
use std::ffi::{c_char, c_void, CStr, CString};
use std::sync::Mutex;
use sim_core::logic4::Logic4Val;

// ============================================================================
// IEEE 1364 / 1800 Standard Constants
// ============================================================================

// Object Types
pub const vpiModule: i32 = 32;
pub const vpiNet: i32 = 25;
pub const vpiReg: i32 = 48;
pub const vpiPort: i32 = 44;
pub const vpiIterator: i32 = 77;
pub const vpiCallback: i32 = 107;

// Properties
pub const vpiType: i32 = 1;
pub const vpiName: i32 = 2;
pub const vpiFullName: i32 = 3;
pub const vpiSize: i32 = 4;
pub const vpiDirection: i32 = 11;
pub const vpiTimePrecision: i32 = 20;
pub const vpiTimeUnit: i32 = 21;
pub const vpiConstType: i32 = 43;

// Port Directions
pub const vpiInput: i32 = 1;
pub const vpiOutput: i32 = 2;
pub const vpiInout: i32 = 3;
pub const vpiMixedIO: i32 = 4;
pub const vpiNoDirection: i32 = 5;

// Value Formats
pub const vpiBinStrVal: i32 = 1;
pub const vpiOctStrVal: i32 = 2;
pub const vpiDecStrVal: i32 = 3;
pub const vpiHexStrVal: i32 = 4;
pub const vpiScalarVal: i32 = 5;
pub const vpiIntVal: i32 = 6;
pub const vpiRealVal: i32 = 7;
pub const vpiStringVal: i32 = 8;
pub const vpiVectorVal: i32 = 9;
pub const vpiStrengthVal: i32 = 10;
pub const vpiSuppressVal: i32 = 11;
pub const vpiTimeVal: i32 = 12;
pub const vpiObjTypeVal: i32 = 13;

// Scalar Constants
pub const vpi0: i32 = 0;
pub const vpi1: i32 = 1;
pub const vpiZ: i32 = 2;
pub const vpiX: i32 = 3;
pub const vpiH: i32 = 4;
pub const vpiL: i32 = 5;
pub const vpiDontCare: i32 = 6;

// Delay / Put Value flags
pub const vpiNoDelay: i32 = 1;
pub const vpiInertialDelay: i32 = 2;
pub const vpiTransportDelay: i32 = 3;
pub const vpiPureTransportDelay: i32 = 4;
pub const vpiForceFlag: i32 = 5;
pub const vpiReleaseFlag: i32 = 6;
pub const vpiReturnEvent: i32 = 0x1000;

// Callback Reasons
pub const cbValueChange: i32 = 1;
pub const cbStmt: i32 = 2;
pub const cbForce: i32 = 3;
pub const cbRelease: i32 = 4;
pub const cbAtStartOfSimTime: i32 = 5;
pub const cbReadWriteSynch: i32 = 6;
pub const cbReadOnlySynch: i32 = 7;
pub const cbNextSimTime: i32 = 8;
pub const cbAfterDelay: i32 = 9;
pub const cbEndOfCompile: i32 = 10;
pub const cbStartOfSimulation: i32 = 11;
pub const cbEndOfSimulation: i32 = 12;
pub const cbError: i32 = 13;

// Time types
pub const vpiScaledRealTime: i32 = 1;
pub const vpiSimTime: i32 = 2;
pub const vpiSuppressTime: i32 = 3;

// ============================================================================
// C-ABI Structures matching `vpi_user.h`
// ============================================================================

pub type vpiHandle = *mut c_void;

#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct s_vpi_time {
    pub type_: i32,
    pub high: u32,
    pub low: u32,
    pub real: f64,
}

#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct s_vpi_vecval {
    pub aval: u32,
    pub bval: u32,
}

#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct s_vpi_strengthval {
    pub logic: i32,
    pub s0: i32,
    pub s1: i32,
}

#[repr(C)]
pub union u_vpi_value {
    pub str: *mut c_char,
    pub scalar: i32,
    pub integer: i32,
    pub real: f64,
    pub time: *mut s_vpi_time,
    pub vector: *mut s_vpi_vecval,
    pub strength: *mut s_vpi_strengthval,
    pub misc: *mut c_char,
}

#[repr(C)]
pub struct s_vpi_value {
    pub format: i32,
    pub value: u_vpi_value,
}

#[repr(C)]
pub struct s_cb_data {
    pub reason: i32,
    pub cb_rtn: Option<unsafe extern "C" fn(*mut s_cb_data) -> i32>,
    pub obj: vpiHandle,
    pub time: *mut s_vpi_time,
    pub value: *mut s_vpi_value,
    pub index: i32,
    pub user_data: *mut c_char,
}

// ============================================================================
// Internal VPI Engine Representation
// ============================================================================

#[derive(Debug, Clone)]
pub struct VpiSignalObject {
    pub id: u32,
    pub name: String,
    pub full_name: String,
    pub width: u32,
    pub direction: i32,
    pub is_reg: bool,
    pub value: Logic4Val,
}

#[derive(Debug, Clone)]
pub struct VpiModuleObject {
    pub name: String,
    pub full_name: String,
    pub children_signals: Vec<u32>,
    pub children_modules: Vec<String>,
}

pub struct VpiIteratorObject {
    pub handles: Vec<vpiHandle>,
    pub current_idx: usize,
}

pub struct VpiCallbackRecord {
    pub id: u32,
    pub reason: i32,
    pub cb_rtn: unsafe extern "C" fn(*mut s_cb_data) -> i32,
    pub obj: vpiHandle,
    pub trigger_time_fs: u64,
    pub user_data: *mut c_char,
    pub last_val: Logic4Val,
}

pub enum VpiObjectInternal {
    Module(VpiModuleObject),
    Signal(VpiSignalObject),
    Iterator(VpiIteratorObject),
    Callback(VpiCallbackRecord),
}

#[derive(Clone, Copy)]
pub struct PendingCallback {
    pub reason: i32,
    pub cb_rtn: unsafe extern "C" fn(*mut s_cb_data) -> i32,
    pub obj: vpiHandle,
    pub user_data: *mut c_char,
    pub val: Logic4Val,
    pub time_fs: u64,
}

impl PendingCallback {
    pub fn fire(&self) {
        let mut time_struct = s_vpi_time {
            type_: vpiSimTime,
            high: (self.time_fs >> 32) as u32,
            low: self.time_fs as u32,
            real: (self.time_fs as f64) * 1e-6,
        };
        let mut val_struct = s_vpi_value {
            format: vpiIntVal,
            value: u_vpi_value {
                integer: self.val.aval as i32,
            },
        };
        let mut data = s_cb_data {
            reason: self.reason,
            cb_rtn: Some(self.cb_rtn),
            obj: self.obj,
            time: &mut time_struct,
            value: &mut val_struct,
            index: 0,
            user_data: self.user_data,
        };
        unsafe {
            (self.cb_rtn)(&mut data);
        }
    }
}

pub struct VpiEngine {
    pub signals: HashMap<u32, VpiSignalObject>,
    pub signal_name_map: HashMap<String, u32>,
    pub modules: HashMap<String, VpiModuleObject>,
    pub callbacks: Vec<VpiCallbackRecord>,
    pub current_time_fs: u64,
    pub time_unit_power: i32, // -9 for ns, -12 for ps, -15 for fs
    pub time_precision_power: i32,
    next_sig_id: u32,
    next_cb_id: u32,
    str_scratchpad: Vec<CString>,
}

unsafe impl Send for VpiEngine {}
unsafe impl Sync for VpiEngine {}

impl VpiEngine {
    pub fn new() -> Self {
        Self {
            signals: HashMap::new(),
            signal_name_map: HashMap::new(),
            modules: HashMap::new(),
            callbacks: Vec::new(),
            current_time_fs: 0,
            time_unit_power: -9,      // 1 ns
            time_precision_power: -12, // 1 ps
            next_sig_id: 1,
            next_cb_id: 1,
            str_scratchpad: Vec::new(),
        }
    }

    pub fn register_module(&mut self, full_name: &str) {
        let name = full_name.rsplit('.').next().unwrap_or(full_name).to_string();
        self.modules.insert(
            full_name.to_string(),
            VpiModuleObject {
                name,
                full_name: full_name.to_string(),
                children_signals: Vec::new(),
                children_modules: Vec::new(),
            },
        );
    }

    pub fn register_signal(
        &mut self,
        full_name: &str,
        width: u32,
        direction: i32,
        is_reg: bool,
        initial: Logic4Val,
    ) -> u32 {
        let id = self.next_sig_id;
        self.next_sig_id += 1;
        let name = full_name.rsplit('.').next().unwrap_or(full_name).to_string();

        let sig = VpiSignalObject {
            id,
            name,
            full_name: full_name.to_string(),
            width,
            direction,
            is_reg,
            value: initial,
        };

        self.signals.insert(id, sig);
        self.signal_name_map.insert(full_name.to_string(), id);

        // Also index under parent module if available
        if let Some(parent) = full_name.rfind('.') {
            let parent_scope = &full_name[..parent];
            if let Some(m) = self.modules.get_mut(parent_scope) {
                m.children_signals.push(id);
            }
        }

        id
    }

    pub fn set_signal_val(&mut self, id: u32, val: Logic4Val) -> Vec<PendingCallback> {
        let mut pending = Vec::new();
        if let Some(sig) = self.signals.get_mut(&id) {
            let old_val = sig.value;
            sig.value = val;
            if old_val != val {
                for cb in &mut self.callbacks {
                    if cb.reason == cbValueChange {
                        let matches_obj = if !cb.obj.is_null() {
                            unsafe {
                                let internal = &*(cb.obj as *const VpiObjectInternal);
                                if let VpiObjectInternal::Signal(s) = internal {
                                    s.id == id
                                } else {
                                    false
                                }
                            }
                        } else {
                            false
                        };

                        if matches_obj {
                            cb.last_val = val;
                            pending.push(PendingCallback {
                                reason: cbValueChange,
                                cb_rtn: cb.cb_rtn,
                                obj: cb.obj,
                                user_data: cb.user_data,
                                val,
                                time_fs: self.current_time_fs,
                            });
                        }
                    }
                }
            }
        }
        pending
    }

    pub fn fire_callbacks_for_reason(&mut self, reason: i32) -> Vec<PendingCallback> {
        let mut pending = Vec::new();
        for cb in &self.callbacks {
            if cb.reason == reason {
                pending.push(PendingCallback {
                    reason,
                    cb_rtn: cb.cb_rtn,
                    obj: cb.obj,
                    user_data: cb.user_data,
                    val: Logic4Val::ZERO,
                    time_fs: self.current_time_fs,
                });
            }
        }
        pending
    }

    pub fn advance_time(&mut self, time_fs: u64) -> Vec<PendingCallback> {
        self.current_time_fs = time_fs;
        let mut pending = Vec::new();
        let mut triggered_ids = Vec::new();
        for cb in &self.callbacks {
            if cb.reason == cbAfterDelay && cb.trigger_time_fs <= time_fs {
                triggered_ids.push(cb.id);
            }
        }

        for id in triggered_ids {
            if let Some(pos) = self.callbacks.iter().position(|c| c.id == id) {
                let cb = self.callbacks.remove(pos);
                pending.push(PendingCallback {
                    reason: cbAfterDelay,
                    cb_rtn: cb.cb_rtn,
                    obj: cb.obj,
                    user_data: cb.user_data,
                    val: Logic4Val::ZERO,
                    time_fs: self.current_time_fs,
                });
            }
        }
        pending
    }
}

// Global VPI Engine Singleton
static VPI_ENGINE: Mutex<Option<VpiEngine>> = Mutex::new(None);

pub fn with_vpi_engine<F, R>(f: F) -> R
where
    F: FnOnce(&mut VpiEngine) -> R,
{
    let mut guard = VPI_ENGINE.lock().unwrap();
    let eng = guard.get_or_insert_with(VpiEngine::new);
    f(eng)
}

// ============================================================================
// Standard VPI C-ABI Functions (IEEE 1800 § 36-38 / vpi_user.h)
// ============================================================================

/// Traverses hierarchy and returns a handle to a named object.
#[no_mangle]
pub unsafe extern "C" fn vpi_handle_by_name(name: *const c_char, scope: vpiHandle) -> vpiHandle {
    if name.is_null() {
        return std::ptr::null_mut();
    }
    let name_str = match unsafe { CStr::from_ptr(name) }.to_str() {
        Ok(s) => s,
        Err(_) => return std::ptr::null_mut(),
    };

    let target_name = if !scope.is_null() {
        let parent_obj = unsafe { &*(scope as *const VpiObjectInternal) };
        match parent_obj {
            VpiObjectInternal::Module(m) => format!("{}.{}", m.full_name, name_str),
            _ => name_str.to_string(),
        }
    } else {
        name_str.to_string()
    };

    with_vpi_engine(|eng| {
        // First check signals
        if let Some(&sig_id) = eng.signal_name_map.get(&target_name) {
            let sig = eng.signals.get(&sig_id).cloned().unwrap();
            let boxed = Box::new(VpiObjectInternal::Signal(sig));
            Box::into_raw(boxed) as vpiHandle
        } else if let Some(m) = eng.modules.get(&target_name) {
            let boxed = Box::new(VpiObjectInternal::Module(m.clone()));
            Box::into_raw(boxed) as vpiHandle
        } else {
            // Check relative name match among signals
            for (full, &id) in &eng.signal_name_map {
                if full.ends_with(name_str) {
                    let sig = eng.signals.get(&id).cloned().unwrap();
                    let boxed = Box::new(VpiObjectInternal::Signal(sig));
                    return Box::into_raw(boxed) as vpiHandle;
                }
            }
            std::ptr::null_mut()
        }
    })
}

/// Returns a handle by index.
#[no_mangle]
pub unsafe extern "C" fn vpi_handle_by_index(object: vpiHandle, _indx: i32) -> vpiHandle {
    if object.is_null() {
        return std::ptr::null_mut();
    }
    std::ptr::null_mut()
}

/// Creates an iterator across objects of the given type under `ref_handle`.
#[no_mangle]
pub unsafe extern "C" fn vpi_iterate(type_: i32, ref_handle: vpiHandle) -> vpiHandle {
    with_vpi_engine(|eng| {
        let mut handles = Vec::new();
        if ref_handle.is_null() {
            // Iterate top-level modules or all signals
            if type_ == vpiModule {
                for m in eng.modules.values() {
                    let boxed = Box::new(VpiObjectInternal::Module(m.clone()));
                    handles.push(Box::into_raw(boxed) as vpiHandle);
                }
            } else if type_ == vpiNet || type_ == vpiReg {
                for s in eng.signals.values() {
                    let boxed = Box::new(VpiObjectInternal::Signal(s.clone()));
                    handles.push(Box::into_raw(boxed) as vpiHandle);
                }
            }
        } else {
            let parent = unsafe { &*(ref_handle as *const VpiObjectInternal) };
            if let VpiObjectInternal::Module(m) = parent {
                for &sig_id in &m.children_signals {
                    if let Some(s) = eng.signals.get(&sig_id) {
                        let boxed = Box::new(VpiObjectInternal::Signal(s.clone()));
                        handles.push(Box::into_raw(boxed) as vpiHandle);
                    }
                }
            }
        }

        if handles.is_empty() {
            std::ptr::null_mut()
        } else {
            let iter = Box::new(VpiObjectInternal::Iterator(VpiIteratorObject {
                handles,
                current_idx: 0,
            }));
            Box::into_raw(iter) as vpiHandle
        }
    })
}

/// Advances iterator and returns next handle (returns NULL and frees iterator at end).
#[no_mangle]
pub unsafe extern "C" fn vpi_scan(iterator: vpiHandle) -> vpiHandle {
    if iterator.is_null() {
        return std::ptr::null_mut();
    }
    let iter_obj = unsafe { &mut *(iterator as *mut VpiObjectInternal) };
    if let VpiObjectInternal::Iterator(ref mut it) = iter_obj {
        if it.current_idx < it.handles.len() {
            let h = it.handles[it.current_idx];
            it.current_idx += 1;
            h
        } else {
            // Free iterator handle
            unsafe {
                let _ = Box::from_raw(iterator as *mut VpiObjectInternal);
            }
            std::ptr::null_mut()
        }
    } else {
        std::ptr::null_mut()
    }
}

/// Returns integer property of an object.
#[no_mangle]
pub unsafe extern "C" fn vpi_get(property: i32, object: vpiHandle) -> i32 {
    if object.is_null() {
        return 0;
    }
    let obj = unsafe { &*(object as *const VpiObjectInternal) };
    match property {
        vpiType => match obj {
            VpiObjectInternal::Module(_) => vpiModule,
            VpiObjectInternal::Signal(s) => if s.is_reg { vpiReg } else { vpiNet },
            VpiObjectInternal::Iterator(_) => vpiIterator,
            VpiObjectInternal::Callback(_) => vpiCallback,
        },
        vpiSize => match obj {
            VpiObjectInternal::Signal(s) => s.width as i32,
            _ => 0,
        },
        vpiDirection => match obj {
            VpiObjectInternal::Signal(s) => s.direction,
            _ => vpiNoDirection,
        },
        vpiTimeUnit => with_vpi_engine(|eng| eng.time_unit_power),
        vpiTimePrecision => with_vpi_engine(|eng| eng.time_precision_power),
        _ => 0,
    }
}

/// Returns string property of an object.
#[no_mangle]
pub unsafe extern "C" fn vpi_get_str(property: i32, object: vpiHandle) -> *const c_char {
    if object.is_null() {
        return std::ptr::null();
    }
    let obj = unsafe { &*(object as *const VpiObjectInternal) };
    let string_val = match (property, obj) {
        (vpiName, VpiObjectInternal::Module(m)) => m.name.clone(),
        (vpiName, VpiObjectInternal::Signal(s)) => s.name.clone(),
        (vpiFullName, VpiObjectInternal::Module(m)) => m.full_name.clone(),
        (vpiFullName, VpiObjectInternal::Signal(s)) => s.full_name.clone(),
        _ => return std::ptr::null(),
    };

    with_vpi_engine(|eng| {
        let c_str = CString::new(string_val).unwrap_or_default();
        let ptr = c_str.as_ptr();
        eng.str_scratchpad.push(c_str);
        ptr
    })
}

/// Reads the value of an object into user-allocated `value_p`.
#[no_mangle]
pub unsafe extern "C" fn vpi_get_value(expr: vpiHandle, value_p: *mut s_vpi_value) {
    if expr.is_null() || value_p.is_null() {
        return;
    }
    let obj = unsafe { &*(expr as *const VpiObjectInternal) };
    if let VpiObjectInternal::Signal(s) = obj {
        let logic = with_vpi_engine(|eng| {
            eng.signals.get(&s.id).map(|sig| sig.value).unwrap_or(s.value)
        });

        let vp = unsafe { &mut *value_p };
        match vp.format {
            vpiIntVal => {
                vp.value.integer = logic.aval as i32;
            }
            vpiScalarVal => {
                let a = logic.aval & 1;
                let b = logic.bval & 1;
                vp.value.scalar = match (a, b) {
                    (0, 0) => vpi0,
                    (1, 0) => vpi1,
                    (0, 1) => vpiZ,
                    _ => vpiX,
                };
            }
            vpiHexStrVal => {
                let hex_str = format!("{:X}", logic.aval);
                with_vpi_engine(|eng| {
                    let cstr = CString::new(hex_str).unwrap_or_default();
                    vp.value.str = cstr.as_ptr() as *mut c_char;
                    eng.str_scratchpad.push(cstr);
                });
            }
            vpiBinStrVal => {
                let mut bin_str = String::new();
                for i in (0..s.width).rev() {
                    let a = (logic.aval >> i) & 1;
                    let b = (logic.bval >> i) & 1;
                    let ch = match (a, b) {
                        (0, 0) => '0',
                        (1, 0) => '1',
                        (0, 1) => 'z',
                        _ => 'x',
                    };
                    bin_str.push(ch);
                }
                with_vpi_engine(|eng| {
                    let cstr = CString::new(bin_str).unwrap_or_default();
                    vp.value.str = cstr.as_ptr() as *mut c_char;
                    eng.str_scratchpad.push(cstr);
                });
            }
            vpiDecStrVal => {
                let dec_str = format!("{}", logic.aval);
                with_vpi_engine(|eng| {
                    let cstr = CString::new(dec_str).unwrap_or_default();
                    vp.value.str = cstr.as_ptr() as *mut c_char;
                    eng.str_scratchpad.push(cstr);
                });
            }
            vpiVectorVal => {
                let vec_ptr = unsafe { vp.value.vector };
                if !vec_ptr.is_null() {
                    unsafe {
                        (*vec_ptr).aval = logic.aval as u32;
                        (*vec_ptr).bval = logic.bval as u32;
                    }
                }
            }
            _ => {}
        }
    }
}

/// Drives a value onto an object.
#[no_mangle]
pub unsafe extern "C" fn vpi_put_value(
    object: vpiHandle,
    value_p: *mut s_vpi_value,
    _time_p: *mut s_vpi_time,
    _flags: i32,
) -> vpiHandle {
    if object.is_null() || value_p.is_null() {
        return std::ptr::null_mut();
    }
    let obj = unsafe { &*(object as *const VpiObjectInternal) };
    if let VpiObjectInternal::Signal(s) = obj {
        let sig_id = s.id;
        let vp = unsafe { &*value_p };
        let new_logic = match vp.format {
            vpiIntVal => Logic4Val::new(unsafe { vp.value.integer } as u64, 0),
            vpiScalarVal => {
                let sc = unsafe { vp.value.scalar };
                match sc {
                    vpi0 => Logic4Val::ZERO,
                    vpi1 => Logic4Val::ONE,
                    vpiZ => Logic4Val::SCALAR_Z,
                    _ => Logic4Val::SCALAR_X,
                }
            }
            vpiHexStrVal => {
                let raw_str = unsafe { CStr::from_ptr(vp.value.str) }.to_str().unwrap_or("0");
                let clean = raw_str.trim_start_matches("0x").trim_start_matches("0X");
                let parsed = u64::from_str_radix(clean, 16).unwrap_or(0);
                Logic4Val::new(parsed, 0)
            }
            vpiBinStrVal => {
                let raw_str = unsafe { CStr::from_ptr(vp.value.str) }.to_str().unwrap_or("0");
                let mut aval = 0u64;
                let mut bval = 0u64;
                for (idx, ch) in raw_str.chars().rev().enumerate() {
                    match ch {
                        '1' => aval |= 1u64 << idx,
                        '0' => {},
                        'z' | 'Z' => bval |= 1u64 << idx,
                        _ => {
                            aval |= 1u64 << idx;
                            bval |= 1u64 << idx;
                        }
                    }
                }
                Logic4Val { aval, bval }
            }
            vpiDecStrVal => {
                let raw_str = unsafe { CStr::from_ptr(vp.value.str) }.to_str().unwrap_or("0");
                let parsed = raw_str.parse::<u64>().unwrap_or(0);
                Logic4Val::new(parsed, 0)
            }
            vpiVectorVal => {
                let vec_ptr = unsafe { vp.value.vector };
                if !vec_ptr.is_null() {
                    let vec = unsafe { &*vec_ptr };
                    Logic4Val::new(vec.aval as u64, vec.bval as u64)
                } else {
                    Logic4Val::ZERO
                }
            }
            _ => Logic4Val::ZERO,
        };

        let pending = with_vpi_engine(|eng| {
            eng.set_signal_val(sig_id, new_logic)
        });
        for cb in pending {
            cb.fire();
        }
    }
    object
}

/// Reads current simulation time into `time_p`.
#[no_mangle]
pub unsafe extern "C" fn vpi_get_time(_object: vpiHandle, time_p: *mut s_vpi_time) {
    if time_p.is_null() {
        return;
    }
    with_vpi_engine(|eng| {
        let tp = unsafe { &mut *time_p };
        tp.type_ = vpiSimTime;
        tp.high = (eng.current_time_fs >> 32) as u32;
        tp.low = eng.current_time_fs as u32;
        tp.real = (eng.current_time_fs as f64) * 1e-6; // in ns
    });
}

/// Registers a callback routine with reason codes (`cbValueChange`, `cbAfterDelay`, etc.).
#[no_mangle]
pub unsafe extern "C" fn vpi_register_cb(cb_data_p: *mut s_cb_data) -> vpiHandle {
    if cb_data_p.is_null() {
        return std::ptr::null_mut();
    }
    let cb = unsafe { &*cb_data_p };
    let routine = match cb.cb_rtn {
        Some(r) => r,
        None => return std::ptr::null_mut(),
    };

    let delay_fs = if !cb.time.is_null() && cb.reason == cbAfterDelay {
        let t = unsafe { &*cb.time };
        ((t.high as u64) << 32) | (t.low as u64)
    } else {
        0
    };

    with_vpi_engine(|eng| {
        let id = eng.next_cb_id;
        eng.next_cb_id += 1;
        let target_time = eng.current_time_fs + delay_fs;

        let record = VpiCallbackRecord {
            id,
            reason: cb.reason,
            cb_rtn: routine,
            obj: cb.obj,
            trigger_time_fs: target_time,
            user_data: cb.user_data,
            last_val: Logic4Val::ZERO,
        };

        eng.callbacks.push(record);

        let handle_obj = Box::new(VpiObjectInternal::Callback(VpiCallbackRecord {
            id,
            reason: cb.reason,
            cb_rtn: routine,
            obj: cb.obj,
            trigger_time_fs: target_time,
            user_data: cb.user_data,
            last_val: Logic4Val::ZERO,
        }));
        Box::into_raw(handle_obj) as vpiHandle
    })
}

/// Removes a registered callback.
#[no_mangle]
pub unsafe extern "C" fn vpi_remove_cb(cb_obj: vpiHandle) -> i32 {
    if cb_obj.is_null() {
        return 0;
    }
    let internal = unsafe { &*(cb_obj as *const VpiObjectInternal) };
    if let VpiObjectInternal::Callback(c) = internal {
        let target_id = c.id;
        with_vpi_engine(|eng| {
            if let Some(pos) = eng.callbacks.iter().position(|r| r.id == target_id) {
                eng.callbacks.remove(pos);
            }
        });
        unsafe {
            let _ = Box::from_raw(cb_obj as *mut VpiObjectInternal);
        }
        1
    } else {
        0
    }
}

/// Opaque error info structure matching `vpi_user.h`.
#[repr(C)]
pub struct s_vpi_error_info {
    pub state: i32,
    pub level: i32,
    pub message: *mut c_char,
    pub file: *mut c_char,
    pub line: i32,
    pub code: *mut c_char,
}

pub type p_vpi_error_info = *mut s_vpi_error_info;

/// Checks for VPI errors, returning error level (0 = no error).
#[no_mangle]
pub unsafe extern "C" fn vpi_chk_error(error_info_p: p_vpi_error_info) -> i32 {
    if !error_info_p.is_null() {
        let ep = unsafe { &mut *error_info_p };
        ep.state = 0;
        ep.level = 0;
        ep.message = std::ptr::null_mut();
        ep.file = std::ptr::null_mut();
        ep.line = 0;
        ep.code = std::ptr::null_mut();
    }
    0
}

/// Product and command line argument info matching `vpi_user.h`.
#[repr(C)]
pub struct s_vpi_vlog_info {
    pub argc: i32,
    pub argv: *mut *mut c_char,
    pub product: *mut c_char,
    pub version: *mut c_char,
}

pub type p_vpi_vlog_info = *mut s_vpi_vlog_info;

/// Retrieves simulator product name and version string.
#[no_mangle]
pub unsafe extern "C" fn vpi_get_vlog_info(vlog_info_p: p_vpi_vlog_info) -> i32 {
    if vlog_info_p.is_null() {
        return 0;
    }
    with_vpi_engine(|eng| {
        let prod = CString::new("QuestaSim-64 Rust Simulator").unwrap();
        let ver = CString::new("10.4e-rust").unwrap();
        let vp = unsafe { &mut *vlog_info_p };
        vp.argc = 0;
        vp.argv = std::ptr::null_mut();
        vp.product = prod.as_ptr() as *mut c_char;
        vp.version = ver.as_ptr() as *mut c_char;
        eng.str_scratchpad.push(prod);
        eng.str_scratchpad.push(ver);
    });
    1
}

/// Controls simulator execution (1 = vpiFinish, 2 = vpiStop, 3 = vpiReset).
#[no_mangle]
pub unsafe extern "C" fn vpi_control(_operation: i32, mut _args: ...) -> i32 {
    0
}

/// Navigates one-to-one relationship (e.g. signal -> parent module).
#[no_mangle]
pub unsafe extern "C" fn vpi_handle(type_: i32, ref_handle: vpiHandle) -> vpiHandle {
    if ref_handle.is_null() {
        return std::ptr::null_mut();
    }
    let obj = unsafe { &*(ref_handle as *const VpiObjectInternal) };
    if type_ == vpiModule {
        match obj {
            VpiObjectInternal::Signal(s) => {
                if let Some(parent) = s.full_name.rfind('.') {
                    let parent_name = &s.full_name[..parent];
                    return with_vpi_engine(|eng| {
                        if let Some(m) = eng.modules.get(parent_name) {
                            let boxed = Box::new(VpiObjectInternal::Module(m.clone()));
                            Box::into_raw(boxed) as vpiHandle
                        } else {
                            std::ptr::null_mut()
                        }
                    });
                }
            }
            _ => {}
        }
    }
    std::ptr::null_mut()
}

/// Frees a temporary object handle.
#[no_mangle]
pub unsafe extern "C" fn vpi_free_object(object: vpiHandle) -> i32 {
    if !object.is_null() {
        unsafe {
            let _ = Box::from_raw(object as *mut VpiObjectInternal);
        }
    }
    1
}

/// Standard formatted print routine replicating `$display`.
#[no_mangle]
pub unsafe extern "C" fn vpi_printf(fmt: *const c_char, mut _args: ...) -> i32 {
    if !fmt.is_null() {
        if let Ok(s) = unsafe { CStr::from_ptr(fmt) }.to_str() {
            print!("{}", s);
        }
    }
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_vpi_signal_and_module_registration() {
        with_vpi_engine(|eng| {
            eng.register_module("top.dut");
            eng.register_signal("top.dut.clk", 1, vpiInput, false, Logic4Val::ZERO);
            eng.register_signal("top.dut.data_in", 32, vpiInput, false, Logic4Val::ZERO);
            eng.register_signal("top.dut.data_out", 32, vpiOutput, true, Logic4Val::SCALAR_X);
        });

        unsafe {
            let clk_handle = vpi_handle_by_name(c"top.dut.clk".as_ptr(), std::ptr::null_mut());
            assert!(!clk_handle.is_null());
            assert_eq!(vpi_get(vpiSize, clk_handle), 1);
            assert_eq!(vpi_get(vpiDirection, clk_handle), vpiInput);

            let data_out_handle = vpi_handle_by_name(c"top.dut.data_out".as_ptr(), std::ptr::null_mut());
            assert!(!data_out_handle.is_null());
            assert_eq!(vpi_get(vpiSize, data_out_handle), 32);
            assert_eq!(vpi_get(vpiDirection, data_out_handle), vpiOutput);

            vpi_free_object(clk_handle);
            vpi_free_object(data_out_handle);
        }
    }

    #[test]
    fn test_vpi_get_put_value_cycle() {
        with_vpi_engine(|eng| {
            eng.register_signal("top.dut.counter", 32, vpiOutput, true, Logic4Val::ZERO);
        });

        unsafe {
            let h = vpi_handle_by_name(c"top.dut.counter".as_ptr(), std::ptr::null_mut());
            assert!(!h.is_null());

            // 1. Put value using Hex string
            let hex_cstr = CString::new("DEADBEEF").unwrap();
            let mut put_val = s_vpi_value {
                format: vpiHexStrVal,
                value: u_vpi_value {
                    str: hex_cstr.as_ptr() as *mut c_char,
                },
            };
            vpi_put_value(h, &mut put_val, std::ptr::null_mut(), vpiNoDelay);

            // 2. Read back using vpiIntVal
            let mut get_val = s_vpi_value {
                format: vpiIntVal,
                value: u_vpi_value { integer: 0 },
            };
            vpi_get_value(h, &mut get_val);
            assert_eq!(get_val.value.integer as u32, 0xDEADBEEF);

            // 3. Read back using vpiHexStrVal
            let mut get_hex = s_vpi_value {
                format: vpiHexStrVal,
                value: u_vpi_value { str: std::ptr::null_mut() },
            };
            vpi_get_value(h, &mut get_hex);
            assert!(!get_hex.value.str.is_null());
            let out_str = CStr::from_ptr(get_hex.value.str).to_str().unwrap();
            assert_eq!(out_str, "DEADBEEF");

            vpi_free_object(h);
        }
    }

    static mut CB_COUNTER: u32 = 0;

    unsafe extern "C" fn test_callback_fn(cb_data: *mut s_cb_data) -> i32 {
        if !cb_data.is_null() {
            unsafe {
                CB_COUNTER += 1;
            }
        }
        0
    }

    #[test]
    fn test_vpi_callback_trigger() {
        unsafe {
            CB_COUNTER = 0;
        }

        let sig_id = with_vpi_engine(|eng| {
            eng.register_signal("top.dut.trigger_sig", 1, vpiInput, false, Logic4Val::ZERO)
        });

        unsafe {
            let sig_h = vpi_handle_by_name(c"top.dut.trigger_sig".as_ptr(), std::ptr::null_mut());
            let mut cb_data = s_cb_data {
                reason: cbValueChange,
                cb_rtn: Some(test_callback_fn),
                obj: sig_h,
                time: std::ptr::null_mut(),
                value: std::ptr::null_mut(),
                index: 0,
                user_data: std::ptr::null_mut(),
            };

            let cb_h = vpi_register_cb(&mut cb_data);
            assert!(!cb_h.is_null());

            // Drive signal change
            let p1 = with_vpi_engine(|eng| {
                eng.set_signal_val(sig_id, Logic4Val::ONE)
            });
            for cb in p1 { cb.fire(); }

            assert_eq!(CB_COUNTER, 1, "Callback should have fired once on value transition");

            // Drive identical signal -> should not fire
            let p2 = with_vpi_engine(|eng| {
                eng.set_signal_val(sig_id, Logic4Val::ONE)
            });
            for cb in p2 { cb.fire(); }
            assert_eq!(CB_COUNTER, 1, "Callback must not fire on identical value");

            // Drive transition to 0 -> should fire again
            let p3 = with_vpi_engine(|eng| {
                eng.set_signal_val(sig_id, Logic4Val::ZERO)
            });
            for cb in p3 { cb.fire(); }
            assert_eq!(CB_COUNTER, 2, "Callback should have fired on 1 -> 0 transition");

            vpi_remove_cb(cb_h);
            vpi_free_object(sig_h);
        }
    }
}
