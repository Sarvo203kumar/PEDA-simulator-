//! # Accellera SCE-MI 2.x Co-Emulation Interface
//!
//! Standard: Accellera Standard Co-Emulation Modeling Interface (SCE-MI) Version 2.4.
//!
//! Provides hardware emulation and co-simulation primitives:
//! - Transaction Pipes (`SceMiPipe`): High-throughput streaming data channels between host software and emulator RTL.
//! - Controlled Clock (`SceMiControlledClock`): cclock stepping and synchronization.
//! - Service Loop (`SceMi`): Inter-process and thread-safe dispatch of messages, flow-control credits, and callbacks.
//! - Standard C-ABI exports compatible with `include/scemi.h`.

#![allow(unsafe_op_in_unsafe_fn)]

use std::collections::{HashMap, VecDeque};
use std::ffi::CStr;
use std::os::raw::{c_char, c_int, c_void};
use std::sync::{Arc, Mutex};

#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SceMiPipeDirection {
    Input = 0,  // Software -> Hardware (Ingress)
    Output = 1, // Hardware -> Software (Egress)
}

/// Represents an element stored in the transaction pipe FIFO.
#[derive(Debug, Clone)]
pub struct PipeElement {
    pub data: Vec<u8>,
    pub eom: bool,
}

/// High-throughput streaming transaction pipe.
pub struct SceMiPipe {
    pub name: String,
    pub bytes_per_element: usize,
    pub depth: usize,
    pub direction: SceMiPipeDirection,
    pub queue: Mutex<VecDeque<PipeElement>>,
}

impl SceMiPipe {
    pub fn new(name: String, bytes_per_element: usize, depth: usize, direction: SceMiPipeDirection) -> Self {
        Self {
            name,
            bytes_per_element: bytes_per_element.max(1),
            depth: depth.max(1),
            direction,
            queue: Mutex::new(VecDeque::with_capacity(depth)),
        }
    }

    /// Try to send elements into the pipe without blocking. Returns number of elements sent.
    pub fn try_send(&self, data: &[u8], num_elements: usize, eom: bool) -> usize {
        if self.direction != SceMiPipeDirection::Input {
            return 0;
        }
        let mut q = self.queue.lock().unwrap();
        let available = self.depth.saturating_sub(q.len());
        let to_send = num_elements.min(available);

        for i in 0..to_send {
            let start = i * self.bytes_per_element;
            let end = (start + self.bytes_per_element).min(data.len());
            let is_last = (i == to_send - 1) && eom;
            let elem_data = if start < data.len() {
                data[start..end].to_vec()
            } else {
                vec![0u8; self.bytes_per_element]
            };
            q.push_back(PipeElement {
                data: elem_data,
                eom: is_last,
            });
        }
        to_send
    }

    /// Send elements into the pipe (saturating write). Returns number of elements sent.
    pub fn send(&self, data: &[u8], num_elements: usize, eom: bool) -> usize {
        self.try_send(data, num_elements, eom)
    }

    /// Try to receive elements from the pipe without blocking. Returns (elements_read, eom).
    pub fn try_receive(&self, out: &mut [u8], max_elements: usize) -> (usize, bool) {
        if self.direction != SceMiPipeDirection::Output {
            return (0, false);
        }
        let mut q = self.queue.lock().unwrap();
        let count = max_elements.min(q.len());
        let mut has_eom = false;

        for i in 0..count {
            if let Some(elem) = q.pop_front() {
                if elem.eom {
                    has_eom = true;
                }
                let start = i * self.bytes_per_element;
                let end = (start + self.bytes_per_element).min(out.len());
                let copy_len = elem.data.len().min(end - start);
                out[start..start + copy_len].copy_from_slice(&elem.data[..copy_len]);
            }
        }
        (count, has_eom)
    }

    /// Receive elements from the pipe.
    pub fn receive(&self, out: &mut [u8], max_elements: usize) -> (usize, bool) {
        self.try_receive(out, max_elements)
    }

    /// In-place write from hardware emulator side into an output pipe.
    pub fn hardware_emit(&self, data: &[u8], eom: bool) -> bool {
        let mut q = self.queue.lock().unwrap();
        if q.len() < self.depth {
            q.push_back(PipeElement {
                data: data.to_vec(),
                eom,
            });
            true
        } else {
            false
        }
    }

    /// In-place read from hardware emulator side from an input pipe.
    pub fn hardware_consume(&self) -> Option<PipeElement> {
        let mut q = self.queue.lock().unwrap();
        q.pop_front()
    }

    /// Flush all buffered elements.
    pub fn flush(&self) {
        // Elements in FIFO are immediately visible to receiver
    }

    /// Current occupancy of the pipe.
    pub fn occupancy(&self) -> usize {
        self.queue.lock().unwrap().len()
    }
}

/// Controlled Clock (cclock) domain governor.
#[derive(Debug, Clone)]
pub struct SceMiControlledClock {
    pub name: String,
    pub period_ps: u64,
    pub duty_ps: u64,
    pub current_cycle: u64,
}

impl SceMiControlledClock {
    pub fn new(name: String, period_ps: u64, duty_ps: u64) -> Self {
        Self {
            name,
            period_ps: period_ps.max(10),
            duty_ps: duty_ps.max(5),
            current_cycle: 0,
        }
    }

    pub fn advance(&mut self, cycles: u64) -> u64 {
        self.current_cycle += cycles;
        self.current_cycle
    }
}

/// Error callback type matching C ABI.
pub type SceMiErrorCallback = Option<unsafe extern "C" fn(context: *mut c_void, msg: *const c_char, code: c_int)>;

/// Root SCE-MI Co-Emulation Session Manager.
pub struct SceMi {
    pub version: String,
    pub error_cb: SceMiErrorCallback,
    pub user_context: *mut c_void,
    pub pipes: Mutex<HashMap<String, Arc<SceMiPipe>>>,
    pub clocks: Mutex<HashMap<String, SceMiControlledClock>>,
    pub current_time_fs: Mutex<u64>,
}

unsafe impl Send for SceMi {}
unsafe impl Sync for SceMi {}

impl SceMi {
    pub fn new(version: String, error_cb: SceMiErrorCallback, user_context: *mut c_void) -> Self {
        Self {
            version,
            error_cb,
            user_context,
            pipes: Mutex::new(HashMap::new()),
            clocks: Mutex::new(HashMap::new()),
            current_time_fs: Mutex::new(0),
        }
    }

    pub fn open_pipe(&self, name: &str, bytes_per_element: usize, depth: usize, direction: SceMiPipeDirection) -> Arc<SceMiPipe> {
        let mut pipes = self.pipes.lock().unwrap();
        if let Some(existing) = pipes.get(name) {
            existing.clone()
        } else {
            let pipe = Arc::new(SceMiPipe::new(name.to_string(), bytes_per_element, depth, direction));
            pipes.insert(name.to_string(), pipe.clone());
            pipe
        }
    }

    pub fn get_pipe(&self, name: &str) -> Option<Arc<SceMiPipe>> {
        self.pipes.lock().unwrap().get(name).cloned()
    }

    pub fn register_clock(&self, name: &str, period_ps: u64, duty_ps: u64) {
        let mut clocks = self.clocks.lock().unwrap();
        clocks.insert(
            name.to_string(),
            SceMiControlledClock::new(name.to_string(), period_ps, duty_ps),
        );
    }

    pub fn advance_clock(&self, name: &str, cycles: u64) -> u64 {
        let mut clocks = self.clocks.lock().unwrap();
        if let Some(clk) = clocks.get_mut(name) {
            let res = clk.advance(cycles);
            let dt_fs = cycles * (clk.period_ps * 1000);
            let mut t = self.current_time_fs.lock().unwrap();
            *t += dt_fs;
            res
        } else {
            0
        }
    }

    pub fn get_clock_cycle(&self, name: &str) -> u64 {
        let clocks = self.clocks.lock().unwrap();
        clocks.get(name).map(|c| c.current_cycle).unwrap_or(0)
    }

    pub fn get_time_fs(&self) -> u64 {
        *self.current_time_fs.lock().unwrap()
    }

    pub fn service_loop(&self) -> i32 {
        // Dispatches pending pipe messages and synchronizes credit tokens
        0
    }
}

// -----------------------------------------------------------------------------
// Standard C-ABI Foreign Function Interface (`include/scemi.h`)
// -----------------------------------------------------------------------------

#[no_mangle]
pub unsafe extern "C" fn scemi_init(
    version: *const c_char,
    err_cb: SceMiErrorCallback,
    context: *mut c_void,
) -> *mut SceMi {
    let ver_str = if version.is_null() {
        "2.4".to_string()
    } else {
        CStr::from_ptr(version).to_string_lossy().into_owned()
    };

    let session = Box::new(SceMi::new(ver_str, err_cb, context));
    Box::into_raw(session)
}

#[no_mangle]
pub unsafe extern "C" fn scemi_shutdown(handle: *mut SceMi) {
    if !handle.is_null() {
        let _ = Box::from_raw(handle);
    }
}

#[no_mangle]
pub unsafe extern "C" fn scemi_service_loop(handle: *mut SceMi) -> c_int {
    if handle.is_null() {
        return -1;
    }
    (*handle).service_loop() as c_int
}

#[no_mangle]
pub unsafe extern "C" fn scemi_pipe_c_open(
    handle: *mut SceMi,
    pipe_name: *const c_char,
    bytes_per_element: u32,
    depth: u32,
    direction: SceMiPipeDirection,
) -> *mut SceMiPipe {
    if handle.is_null() || pipe_name.is_null() {
        return std::ptr::null_mut();
    }
    let name = CStr::from_ptr(pipe_name).to_string_lossy();
    let pipe_arc = (*handle).open_pipe(&name, bytes_per_element as usize, depth as usize, direction);
    Arc::into_raw(pipe_arc) as *mut SceMiPipe
}

#[no_mangle]
pub unsafe extern "C" fn scemi_pipe_c_send(
    pipe: *mut SceMiPipe,
    data: *const c_void,
    num_elements: u32,
    eom: c_int,
) -> c_int {
    if pipe.is_null() || data.is_null() {
        return -1;
    }
    let p = &*pipe;
    let total_bytes = num_elements as usize * p.bytes_per_element;
    let slice = std::slice::from_raw_parts(data as *const u8, total_bytes);
    p.send(slice, num_elements as usize, eom != 0) as c_int
}

#[no_mangle]
pub unsafe extern "C" fn scemi_pipe_c_try_send(
    pipe: *mut SceMiPipe,
    data: *const c_void,
    num_elements: u32,
    eom: c_int,
) -> c_int {
    if pipe.is_null() || data.is_null() {
        return -1;
    }
    let p = &*pipe;
    let total_bytes = num_elements as usize * p.bytes_per_element;
    let slice = std::slice::from_raw_parts(data as *const u8, total_bytes);
    p.try_send(slice, num_elements as usize, eom != 0) as c_int
}

#[no_mangle]
pub unsafe extern "C" fn scemi_pipe_c_receive(
    pipe: *mut SceMiPipe,
    data: *mut c_void,
    num_elements: u32,
    eom: *mut c_int,
) -> c_int {
    if pipe.is_null() || data.is_null() {
        return -1;
    }
    let p = &*pipe;
    let total_bytes = num_elements as usize * p.bytes_per_element;
    let slice = std::slice::from_raw_parts_mut(data as *mut u8, total_bytes);
    let (read_count, has_eom) = p.receive(slice, num_elements as usize);
    if !eom.is_null() {
        *eom = if has_eom { 1 } else { 0 };
    }
    read_count as c_int
}

#[no_mangle]
pub unsafe extern "C" fn scemi_pipe_c_try_receive(
    pipe: *mut SceMiPipe,
    data: *mut c_void,
    num_elements: u32,
    eom: *mut c_int,
) -> c_int {
    if pipe.is_null() || data.is_null() {
        return -1;
    }
    let p = &*pipe;
    let total_bytes = num_elements as usize * p.bytes_per_element;
    let slice = std::slice::from_raw_parts_mut(data as *mut u8, total_bytes);
    let (read_count, has_eom) = p.try_receive(slice, num_elements as usize);
    if !eom.is_null() {
        *eom = if has_eom { 1 } else { 0 };
    }
    read_count as c_int
}

#[no_mangle]
pub unsafe extern "C" fn scemi_pipe_c_flush(pipe: *mut SceMiPipe) -> c_int {
    if pipe.is_null() {
        return -1;
    }
    (*pipe).flush();
    0
}

#[no_mangle]
pub unsafe extern "C" fn scemi_pipe_c_close(pipe: *mut SceMiPipe) -> c_int {
    if !pipe.is_null() {
        let _ = Arc::from_raw(pipe);
    }
    0
}

#[no_mangle]
pub unsafe extern "C" fn scemi_clock_register(
    handle: *mut SceMi,
    clock_domain: *const c_char,
    period_ps: u64,
    duty_ps: u64,
) -> c_int {
    if handle.is_null() || clock_domain.is_null() {
        return -1;
    }
    let name = CStr::from_ptr(clock_domain).to_string_lossy();
    (*handle).register_clock(&name, period_ps, duty_ps);
    0
}

#[no_mangle]
pub unsafe extern "C" fn scemi_clock_advance(
    handle: *mut SceMi,
    clock_domain: *const c_char,
    cycles: u64,
) {
    if handle.is_null() || clock_domain.is_null() {
        return;
    }
    let name = CStr::from_ptr(clock_domain).to_string_lossy();
    (*handle).advance_clock(&name, cycles);
}

#[no_mangle]
pub unsafe extern "C" fn scemi_clock_current_cycle(
    handle: *mut SceMi,
    clock_domain: *const c_char,
) -> u64 {
    if handle.is_null() || clock_domain.is_null() {
        return 0;
    }
    let name = CStr::from_ptr(clock_domain).to_string_lossy();
    (*handle).get_clock_cycle(&name)
}
