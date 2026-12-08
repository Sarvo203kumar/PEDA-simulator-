//! C-ABI Foreign Function Interface (FFI) for Python and PennyLane Integration.

use crate::circuit::QuantumCircuit;
use crate::gates::Gate;
use crate::observables::Observable;
use crate::photonic_bridge::PhotonicBridge;
use crate::statevector::AlignedStateVector;
use diff_photonic_core::{Complex, MatrixC64};
use std::slice;

/// Allocates an aligned state vector on the heap and returns an opaque pointer.
#[no_mangle]
pub extern "C" fn pl_statevector_new(num_qubits: usize) -> *mut AlignedStateVector {
    Box::into_raw(Box::new(AlignedStateVector::new(num_qubits)))
}

/// Frees an allocated state vector pointer.
#[no_mangle]
pub extern "C" fn pl_statevector_free(ptr: *mut AlignedStateVector) {
    if !ptr.is_null() {
        unsafe {
            drop(Box::from_raw(ptr));
        }
    }
}

/// Resets the state vector to |0...0>.
#[no_mangle]
pub extern "C" fn pl_statevector_reset(ptr: *mut AlignedStateVector) {
    if let Some(sv) = unsafe { ptr.as_mut() } {
        sv.reset();
    }
}

/// Copies real and imaginary components of state-vector amplitudes into caller-provided buffers.
#[no_mangle]
pub extern "C" fn pl_statevector_get_amplitudes(
    ptr: *const AlignedStateVector,
    out_real: *mut f64,
    out_imag: *mut f64,
) -> usize {
    if let Some(sv) = unsafe { ptr.as_ref() } {
        let slice = sv.as_slice();
        let len = slice.len();
        unsafe {
            for i in 0..len {
                *out_real.add(i) = slice[i].re;
                *out_imag.add(i) = slice[i].im;
            }
        }
        len
    } else {
        0
    }
}

/// Applies a single gate operation to the state vector in place.
#[no_mangle]
pub extern "C" fn pl_statevector_apply_gate(
    ptr: *mut AlignedStateVector,
    gate_id: u32,
    wire0: usize,
    wire1: usize,
    wire2: usize,
    param0: f64,
    param1: f64,
    param2: f64,
) -> i32 {
    let sv = match unsafe { ptr.as_mut() } {
        Some(s) => s,
        None => return -1,
    };

    let gate = match gate_id {
        1 => Gate::PauliX { wire: wire0 },
        2 => Gate::PauliY { wire: wire0 },
        3 => Gate::PauliZ { wire: wire0 },
        4 => Gate::Hadamard { wire: wire0 },
        5 => Gate::S { wire: wire0 },
        6 => Gate::T { wire: wire0 },
        7 => Gate::PhaseShift { wire: wire0, phi: param0 },
        8 => Gate::RX { wire: wire0, theta: param0 },
        9 => Gate::RY { wire: wire0, theta: param0 },
        10 => Gate::RZ { wire: wire0, theta: param0 },
        11 => Gate::Rot { wire: wire0, phi: param0, theta: param1, omega: param2 },

        20 => Gate::CNOT { control: wire0, target: wire1 },
        21 => Gate::CY { control: wire0, target: wire1 },
        22 => Gate::CZ { control: wire0, target: wire1 },
        23 => Gate::SWAP { wire0, wire1 },
        24 => Gate::ISWAP { wire0, wire1 },
        25 => Gate::CRX { control: wire0, target: wire1, theta: param0 },
        26 => Gate::CRY { control: wire0, target: wire1, theta: param0 },
        27 => Gate::CRZ { control: wire0, target: wire1, theta: param0 },
        28 => Gate::ControlledPhaseShift { control: wire0, target: wire1, phi: param0 },
        29 => Gate::IsingXX { wire0, wire1, theta: param0 },
        30 => Gate::IsingYY { wire0, wire1, theta: param0 },
        31 => Gate::IsingZZ { wire0, wire1, theta: param0 },

        40 => Gate::Toffoli { control0: wire0, control1: wire1, target: wire2 },
        _ => return -2, // Unknown gate ID
    };

    gate.apply(sv);
    0
}

/// Evaluates the expectation value of a single-qubit Pauli observable.
#[no_mangle]
pub extern "C" fn pl_statevector_expval_pauli(
    ptr: *const AlignedStateVector,
    pauli_type: u32,
    wire: usize,
) -> f64 {
    let sv = match unsafe { ptr.as_ref() } {
        Some(s) => s,
        None => return 0.0,
    };

    let obs = match pauli_type {
        1 => Observable::PauliX { wire },
        2 => Observable::PauliY { wire },
        3 => Observable::PauliZ { wire },
        _ => Observable::Identity { wire },
    };

    obs.expval(sv)
}

/// Simulates an entire circuit and computes analytical Adjoint Jacobian gradients in one call.
#[no_mangle]
pub extern "C" fn pl_circuit_execute_and_adjoint_grad(
    num_qubits: usize,
    gate_ids: *const u32,
    wires0: *const usize,
    wires1: *const usize,
    wires2: *const usize,
    params0: *const f64,
    params1: *const f64,
    params2: *const f64,
    num_gates: usize,
    obs_pauli_type: u32,
    obs_wire: usize,
    out_expval: *mut f64,
    out_grads: *mut f64,
) -> usize {
    if gate_ids.is_null() || num_gates == 0 {
        return 0;
    }

    let g_ids = unsafe { slice::from_raw_parts(gate_ids, num_gates) };
    let w0 = unsafe { slice::from_raw_parts(wires0, num_gates) };
    let w1 = unsafe { slice::from_raw_parts(wires1, num_gates) };
    let w2 = unsafe { slice::from_raw_parts(wires2, num_gates) };
    let p0 = unsafe { slice::from_raw_parts(params0, num_gates) };
    let p1 = unsafe { slice::from_raw_parts(params1, num_gates) };
    let p2 = unsafe { slice::from_raw_parts(params2, num_gates) };

    let mut circuit = QuantumCircuit::new(num_qubits);
    for i in 0..num_gates {
        let gate = match g_ids[i] {
            1 => Gate::PauliX { wire: w0[i] },
            2 => Gate::PauliY { wire: w0[i] },
            3 => Gate::PauliZ { wire: w0[i] },
            4 => Gate::Hadamard { wire: w0[i] },
            5 => Gate::S { wire: w0[i] },
            6 => Gate::T { wire: w0[i] },
            7 => Gate::PhaseShift { wire: w0[i], phi: p0[i] },
            8 => Gate::RX { wire: w0[i], theta: p0[i] },
            9 => Gate::RY { wire: w0[i], theta: p0[i] },
            10 => Gate::RZ { wire: w0[i], theta: p0[i] },
            11 => Gate::Rot { wire: w0[i], phi: p0[i], theta: p1[i], omega: p2[i] },
            20 => Gate::CNOT { control: w0[i], target: w1[i] },
            21 => Gate::CY { control: w0[i], target: w1[i] },
            22 => Gate::CZ { control: w0[i], target: w1[i] },
            23 => Gate::SWAP { wire0: w0[i], wire1: w1[i] },
            24 => Gate::ISWAP { wire0: w0[i], wire1: w1[i] },
            25 => Gate::CRX { control: w0[i], target: w1[i], theta: p0[i] },
            26 => Gate::CRY { control: w0[i], target: w1[i], theta: p0[i] },
            27 => Gate::CRZ { control: w0[i], target: w1[i], theta: p0[i] },
            28 => Gate::ControlledPhaseShift { control: w0[i], target: w1[i], phi: p0[i] },
            29 => Gate::IsingXX { wire0: w0[i], wire1: w1[i], theta: p0[i] },
            30 => Gate::IsingYY { wire0: w0[i], wire1: w1[i], theta: p0[i] },
            31 => Gate::IsingZZ { wire0: w0[i], wire1: w1[i], theta: p0[i] },
            40 => Gate::Toffoli { control0: w0[i], control1: w1[i], target: w2[i] },
            _ => continue,
        };
        circuit.add_gate(gate);
    }

    let obs = match obs_pauli_type {
        1 => Observable::PauliX { wire: obs_wire },
        2 => Observable::PauliY { wire: obs_wire },
        3 => Observable::PauliZ { wire: obs_wire },
        _ => Observable::Identity { wire: obs_wire },
    };

    if !out_expval.is_null() {
        unsafe {
            *out_expval = circuit.expval(&obs);
        }
    }

    if !out_grads.is_null() {
        let grads = circuit.compute_gradients(&obs);
        let grad_count = grads.len();
        unsafe {
            for (idx, g) in grads.iter().enumerate() {
                *out_grads.add(idx) = *g;
            }
        }
        grad_count
    } else {
        0
    }
}

/// Decomposes an optical unitary matrix into Clements MZI parameters.
#[no_mangle]
pub extern "C" fn pl_photonic_decompose_clements(
    dim: usize,
    u_real: *const f64,
    u_imag: *const f64,
    out_thetas: *mut f64,
    out_phis: *mut f64,
    out_modes_a: *mut usize,
    out_modes_b: *mut usize,
    max_cells: usize,
) -> usize {
    if u_real.is_null() || u_imag.is_null() || dim < 2 {
        return 0;
    }

    let n = dim * dim;
    let r_slice = unsafe { slice::from_raw_parts(u_real, n) };
    let i_slice = unsafe { slice::from_raw_parts(u_imag, n) };

    let mut mat_data = Vec::with_capacity(n);
    for idx in 0..n {
        mat_data.push(Complex::new(r_slice[idx], i_slice[idx]));
    }

    let unitary = MatrixC64::new(dim, dim, mat_data);
    let mesh = match PhotonicBridge::compile_unitary_to_mzi_mesh(&unitary) {
        Ok(m) => m,
        Err(_) => return 0,
    };

    let cells_count = mesh.cells.len().min(max_cells);
    unsafe {
        for (i, cell) in mesh.cells.iter().take(cells_count).enumerate() {
            if !out_thetas.is_null() {
                *out_thetas.add(i) = cell.theta_rad;
            }
            if !out_phis.is_null() {
                *out_phis.add(i) = cell.phi_rad;
            }
            if !out_modes_a.is_null() {
                *out_modes_a.add(i) = cell.mode_a;
            }
            if !out_modes_b.is_null() {
                *out_modes_b.add(i) = cell.mode_b;
            }
        }
    }

    cells_count
}

/// Converts a phase shift (radians) to thermo-optic micro-heater drive voltage.
#[no_mangle]
pub extern "C" fn pl_photonic_phase_to_heater_voltage(
    phi_rad: f64,
    p_pi_mw: f64,
    resistance_ohms: f64,
) -> f64 {
    PhotonicBridge::phase_to_heater_voltage(phi_rad, p_pi_mw, resistance_ohms)
}
