"""
pennylane_rust_device.py
Native Rust Quantum Simulation & Photonic QPU Device for PennyLane.
Directly interfaces with target/release/pennylane_rust.dll via ctypes C-ABI.
"""

import os
import ctypes
import numpy as np
import pennylane as qml
from pennylane.devices import Device

# Path to compiled release DLL
DLL_PATH = os.path.join(os.path.dirname(__file__), "target", "release", "pennylane_rust.dll")

if not os.path.exists(DLL_PATH):
    raise FileNotFoundError(f"Native Rust library not found at: {DLL_PATH}. Run 'cargo build --release -p pennylane_rust'")

# Load DLL
_rust = ctypes.CDLL(DLL_PATH)

# ==============================================================================
# ctypes Function Signatures
# ==============================================================================

# pl_statevector_new(num_qubits: usize) -> *mut AlignedStateVector
_rust.pl_statevector_new.argtypes = [ctypes.c_size_t]
_rust.pl_statevector_new.restype = ctypes.c_void_p

# pl_statevector_free(ptr: *mut AlignedStateVector)
_rust.pl_statevector_free.argtypes = [ctypes.c_void_p]
_rust.pl_statevector_free.restype = None

# pl_statevector_reset(ptr: *mut AlignedStateVector)
_rust.pl_statevector_reset.argtypes = [ctypes.c_void_p]
_rust.pl_statevector_reset.restype = None

# pl_statevector_get_amplitudes(ptr, out_real, out_imag) -> usize
_rust.pl_statevector_get_amplitudes.argtypes = [
    ctypes.c_void_p,
    ctypes.POINTER(ctypes.c_double),
    ctypes.POINTER(ctypes.c_double),
]
_rust.pl_statevector_get_amplitudes.restype = ctypes.c_size_t

# pl_statevector_apply_gate(ptr, gate_id, w0, w1, w2, p0, p1, p2) -> i32
_rust.pl_statevector_apply_gate.argtypes = [
    ctypes.c_void_p,
    ctypes.c_uint32,
    ctypes.c_size_t,
    ctypes.c_size_t,
    ctypes.c_size_t,
    ctypes.c_double,
    ctypes.c_double,
    ctypes.c_double,
]
_rust.pl_statevector_apply_gate.restype = ctypes.c_int32

# pl_statevector_expval_pauli(ptr, pauli_type, wire) -> f64
_rust.pl_statevector_expval_pauli.argtypes = [
    ctypes.c_void_p,
    ctypes.c_uint32,
    ctypes.c_size_t,
]
_rust.pl_statevector_expval_pauli.restype = ctypes.c_double

# pl_circuit_execute_and_adjoint_grad(...) -> usize
_rust.pl_circuit_execute_and_adjoint_grad.argtypes = [
    ctypes.c_size_t,                     # num_qubits
    ctypes.POINTER(ctypes.c_uint32),     # gate_ids
    ctypes.POINTER(ctypes.c_size_t),     # wires0
    ctypes.POINTER(ctypes.c_size_t),     # wires1
    ctypes.POINTER(ctypes.c_size_t),     # wires2
    ctypes.POINTER(ctypes.c_double),     # params0
    ctypes.POINTER(ctypes.c_double),     # params1
    ctypes.POINTER(ctypes.c_double),     # params2
    ctypes.c_size_t,                     # num_gates
    ctypes.c_uint32,                     # obs_pauli_type
    ctypes.c_size_t,                     # obs_wire
    ctypes.POINTER(ctypes.c_double),     # out_expval
    ctypes.POINTER(ctypes.c_double),     # out_grads
]
_rust.pl_circuit_execute_and_adjoint_grad.restype = ctypes.c_size_t

# pl_photonic_decompose_clements(...) -> usize
_rust.pl_photonic_decompose_clements.argtypes = [
    ctypes.c_size_t,
    ctypes.POINTER(ctypes.c_double),
    ctypes.POINTER(ctypes.c_double),
    ctypes.POINTER(ctypes.c_double),
    ctypes.POINTER(ctypes.c_double),
    ctypes.POINTER(ctypes.c_size_t),
    ctypes.POINTER(ctypes.c_size_t),
    ctypes.c_size_t,
]
_rust.pl_photonic_decompose_clements.restype = ctypes.c_size_t

# pl_photonic_phase_to_heater_voltage(phi, p_pi, r) -> f64
_rust.pl_photonic_phase_to_heater_voltage.argtypes = [
    ctypes.c_double,
    ctypes.c_double,
    ctypes.c_double,
]
_rust.pl_photonic_phase_to_heater_voltage.restype = ctypes.c_double

# ==============================================================================
# Gate Mapping Constants
# ==============================================================================

GATE_MAP = {
    "PauliX": 1,
    "PauliY": 2,
    "PauliZ": 3,
    "Hadamard": 4,
    "S": 5,
    "T": 6,
    "PhaseShift": 7,
    "RX": 8,
    "RY": 9,
    "RZ": 10,
    "Rot": 11,
    "CNOT": 20,
    "CY": 21,
    "CZ": 22,
    "SWAP": 23,
    "ISWAP": 24,
    "CRX": 25,
    "CRY": 26,
    "CRZ": 27,
    "ControlledPhaseShift": 28,
    "IsingXX": 29,
    "IsingYY": 30,
    "IsingZZ": 31,
    "Toffoli": 40,
}

OBS_MAP = {
    "Identity": 0,
    "PauliX": 1,
    "PauliY": 2,
    "PauliZ": 3,
}

# ==============================================================================
# Pythonic Rust State Vector Wrapper
# ==============================================================================

class RustStateVector:
    """Manages an aligned, AVX-accelerated quantum state vector in Rust."""
    def __init__(self, num_qubits: int):
        self.num_qubits = num_qubits
        self.dim = 1 << num_qubits
        self._ptr = _rust.pl_statevector_new(num_qubits)
        if not self._ptr:
            raise MemoryError("Failed to allocate AlignedStateVector in Rust")

    def __del__(self):
        if hasattr(self, "_ptr") and self._ptr:
            _rust.pl_statevector_free(self._ptr)
            self._ptr = None

    def reset(self):
        _rust.pl_statevector_reset(self._ptr)

    def apply_gate(self, name: str, wires, params=None):
        params = params or []
        gid = GATE_MAP.get(name)
        if gid is None:
            raise NotImplementedError(f"Gate {name} not supported by Rust engine")

        w0 = wires[0] if len(wires) > 0 else 0
        w1 = wires[1] if len(wires) > 1 else 0
        w2 = wires[2] if len(wires) > 2 else 0

        p0 = float(params[0]) if len(params) > 0 else 0.0
        p1 = float(params[1]) if len(params) > 1 else 0.0
        p2 = float(params[2]) if len(params) > 2 else 0.0

        res = _rust.pl_statevector_apply_gate(self._ptr, gid, w0, w1, w2, p0, p1, p2)
        if res != 0:
            raise RuntimeError(f"Error executing gate {name}: code {res}")

    def get_amplitudes(self) -> np.ndarray:
        real_arr = (ctypes.c_double * self.dim)()
        imag_arr = (ctypes.c_double * self.dim)()
        _rust.pl_statevector_get_amplitudes(self._ptr, real_arr, imag_arr)
        return np.array(real_arr) + 1j * np.array(imag_arr)

    def expval_pauli(self, pauli_name: str, wire: int) -> float:
        ptype = OBS_MAP.get(pauli_name, 0)
        return float(_rust.pl_statevector_expval_pauli(self._ptr, ptype, wire))

# ==============================================================================
# PennyLane Rust Device
# ==============================================================================

class RustQubitDevice(qml.devices.Device):
    """PennyLane execution device powered by native Rust state-vector simulation."""

    def __init__(self, wires=None, shots=None):
        super().__init__(wires=wires, shots=shots)
        self.num_qubits = len(self.wires) if self.wires else 0

    @property
    def name(self):
        return "rust.qubit"

    def execute(self, circuits, execution_config=None):
        results = []
        for circuit in (circuits if isinstance(circuits, (list, tuple)) else [circuits]):
            results.append(self._execute_circuit(circuit))
        return results[0] if not isinstance(circuits, (list, tuple)) else tuple(results)

    def _execute_circuit(self, circuit):
        # Map wire labels to 0..N-1 indices
        wire_map = {w: i for i, w in enumerate(circuit.wires)}
        num_qubits = max(len(wire_map), self.num_qubits, 1)

        sv = RustStateVector(num_qubits)
        for op in circuit.operations:
            mapped_wires = [wire_map[w] for w in op.wires]
            sv.apply_gate(op.name, mapped_wires, op.parameters)

        # Measurements
        results = []
        for m in circuit.measurements:
            if isinstance(m, qml.measurements.ExpectationMP):
                obs = m.obs
                if obs.name in OBS_MAP:
                    wire = wire_map[obs.wires[0]]
                    results.append(sv.expval_pauli(obs.name, wire))
                else:
                    raise NotImplementedError(f"Observable {obs.name} not implemented in Rust device")
            elif isinstance(m, qml.measurements.StateMP):
                results.append(sv.get_amplitudes())
            elif isinstance(m, qml.measurements.ProbabilityMP):
                amps = sv.get_amplitudes()
                results.append(np.abs(amps) ** 2)
            else:
                raise NotImplementedError(f"Measurement {type(m)} not supported")

        return results[0] if len(results) == 1 else tuple(results)

    def compute_derivatives(self, circuits, execution_config=None):
        """Analytical Adjoint Jacobian differentiation executed in native Rust."""
        derivs = []
        for circuit in (circuits if isinstance(circuits, (list, tuple)) else [circuits]):
            derivs.append(self._compute_adjoint_jacobian(circuit))
        return derivs[0] if not isinstance(circuits, (list, tuple)) else tuple(derivs)

    def _compute_adjoint_jacobian(self, circuit):
        wire_map = {w: i for i, w in enumerate(circuit.wires)}
        num_qubits = max(len(wire_map), self.num_qubits, 1)
        num_gates = len(circuit.operations)

        g_ids = (ctypes.c_uint32 * num_gates)()
        w0 = (ctypes.c_size_t * num_gates)()
        w1 = (ctypes.c_size_t * num_gates)()
        w2 = (ctypes.c_size_t * num_gates)()
        p0 = (ctypes.c_double * num_gates)()
        p1 = (ctypes.c_double * num_gates)()
        p2 = (ctypes.c_double * num_gates)()

        num_trainable = 0
        for i, op in enumerate(circuit.operations):
            gid = GATE_MAP.get(op.name, 0)
            g_ids[i] = gid
            mapped_wires = [wire_map[w] for w in op.wires]
            w0[i] = mapped_wires[0] if len(mapped_wires) > 0 else 0
            w1[i] = mapped_wires[1] if len(mapped_wires) > 1 else 0
            w2[i] = mapped_wires[2] if len(mapped_wires) > 2 else 0

            params = op.parameters
            p0[i] = float(params[0]) if len(params) > 0 else 0.0
            p1[i] = float(params[1]) if len(params) > 1 else 0.0
            p2[i] = float(params[2]) if len(params) > 2 else 0.0
            if len(params) > 0:
                num_trainable += 1

        obs = circuit.measurements[0].obs
        obs_type = OBS_MAP.get(obs.name, 0)
        obs_wire = wire_map[obs.wires[0]]

        expval = ctypes.c_double()
        out_grads = (ctypes.c_double * max(num_trainable, 1))()

        grad_count = _rust.pl_circuit_execute_and_adjoint_grad(
            num_qubits,
            g_ids, w0, w1, w2,
            p0, p1, p2,
            num_gates,
            obs_type,
            obs_wire,
            ctypes.byref(expval),
            out_grads,
        )

        return np.array([out_grads[i] for i in range(grad_count)])

    def export_photonic_gds(self, unitary: np.ndarray, filename: str = "pennylane_photonic_qpu.gds") -> dict:
        """Synthesizes a physical silicon photonic GDSII layout mask and DAC drive table from an optical unitary."""
        return synthesize_pennylane_photonic_gds(unitary, filename=filename)

# ==============================================================================
# Photonic Hardware Bridge
# ==============================================================================

def decompose_optical_unitary_to_mzi(unitary: np.ndarray, max_cells: int = 128):
    """Decomposes an m x m unitary matrix into an MZI Clements mesh using the Rust engine."""
    dim = unitary.shape[0]
    flat_u = unitary.astype(np.complex128).flatten()
    u_real = (ctypes.c_double * (dim * dim))(*flat_u.real)
    u_imag = (ctypes.c_double * (dim * dim))(*flat_u.imag)

    thetas = (ctypes.c_double * max_cells)()
    phis = (ctypes.c_double * max_cells)()
    modes_a = (ctypes.c_size_t * max_cells)()
    modes_b = (ctypes.c_size_t * max_cells)()

    count = _rust.pl_photonic_decompose_clements(
        dim, u_real, u_imag,
        thetas, phis, modes_a, modes_b, max_cells
    )

    cells = []
    for i in range(count):
        theta = thetas[i]
        phi = phis[i]
        # Calculate drive voltage for micro-heater with P_pi = 15 mW, R = 50 Ohms
        v_theta = _rust.pl_photonic_phase_to_heater_voltage(theta, 15.0, 50.0)
        v_phi = _rust.pl_photonic_phase_to_heater_voltage(phi, 15.0, 50.0)

        cells.append({
            "mode_a": int(modes_a[i]),
            "mode_b": int(modes_b[i]),
            "theta_rad": float(theta),
            "phi_rad": float(phi),
            "v_theta_volts": float(v_theta),
            "v_phi_volts": float(v_phi),
        })

    return cells

def synthesize_pennylane_photonic_gds(unitary: np.ndarray, filename: str = "pennylane_photonic_qpu.gds") -> dict:
    """
    Closed-loop compilation from PennyLane optical unitaries to silicon photonic GDSII:
    1. Decomposes arbitrary optical unitary U in U(m) into an MZI mesh via Rust Clements compiler.
    2. Calibrates 16-bit DAC register values and heater drive voltages via PhotonicHardwareCompiler.
    3. Synthesizes physical silicon photonic GDSII lithography mask via generate_photonic_qpu_gds.
    """
    from hardware_compiler import PhotonicHardwareCompiler
    from photonic_chip_layout import generate_photonic_qpu_gds

    dim = unitary.shape[0]
    cells = decompose_optical_unitary_to_mzi(unitary)

    circuit_phases = {}
    components = []
    for idx, c in enumerate(cells):
        h_theta = f"MZI_{idx+1}_THETA"
        h_phi = f"MZI_{idx+1}_PHI"
        circuit_phases[h_theta] = c["theta_rad"]
        circuit_phases[h_phi] = c["phi_rad"]

        components.append({"type": "BS", "mode": c["mode_a"]})
        components.append({"type": "PS", "mode": c["mode_a"], "phi": c["theta_rad"]})
        components.append({"type": "BS", "mode": c["mode_a"]})
        components.append({"type": "PS", "mode": c["mode_a"], "phi": c["phi_rad"]})

    compiler = PhotonicHardwareCompiler(p_pi=0.020, resistance=100.0, v_ref=5.0, dac_bits=16)
    drive_table = compiler.compile_circuit_heaters(circuit_phases)

    circuit_desc = {
        "modes": dim,
        "components": components,
    }
    gds_path = generate_photonic_qpu_gds(circuit_desc, filename=filename)
    gds_size = os.path.getsize(gds_path) if os.path.exists(gds_path) else 0

    return {
        "gds_path": os.path.abspath(gds_path),
        "gds_size_bytes": gds_size,
        "num_modes": dim,
        "num_mzis": len(cells),
        "mzi_cells": cells,
        "drive_table": drive_table,
    }

