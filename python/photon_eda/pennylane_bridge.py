"""
Consolidated PennyLane & Native Photonic Clements Unitary Bridge for `photon_eda`.

Safely wraps `target/{release,debug}/pennylane_rust.dll` and the optional
`pennylane` Python dependency so importing `photon_eda` never fails when either
`pennylane` or the native DLL is unavailable.
"""

from __future__ import annotations

import ctypes
import importlib.util
import os
import sys
from pathlib import Path
from typing import Any, Optional

import numpy as np

_RUST_LIB: Optional[ctypes.CDLL] = None


def _candidate_dll_paths() -> list[Path]:
    env_override = os.environ.get("PHOTON_EDA_PENNYLANE_DLL")
    paths: list[Path] = []
    if env_override:
        paths.append(Path(env_override))

    repo_root = Path(__file__).resolve().parents[2]
    cwd = Path(os.getcwd())
    lib_name = "pennylane_rust.dll" if os.name == "nt" else (
        "libpennylane_rust.dylib" if sys.platform == "darwin" else "libpennylane_rust.so"
    )
    for base in (repo_root, cwd):
        for profile in ("release", "debug"):
            paths.append(base / "target" / profile / lib_name)
    return paths


def find_pennylane_rust_dll() -> Optional[str]:
    """Return path to compiled `pennylane_rust` shared library if present."""
    for candidate in _candidate_dll_paths():
        if candidate.is_file():
            return str(candidate)
    return None


def is_pennylane_rust_dll_available() -> bool:
    """Return True if the native `pennylane_rust` shared library exists on disk."""
    return find_pennylane_rust_dll() is not None


def is_pennylane_available() -> bool:
    """Return True if the `pennylane` Python package can be resolved."""
    return importlib.util.find_spec("pennylane") is not None


def _load_pennylane_rust_lib() -> ctypes.CDLL:
    global _RUST_LIB
    if _RUST_LIB is not None:
        return _RUST_LIB

    dll_path = find_pennylane_rust_dll()
    if dll_path is None:
        raise FileNotFoundError(
            "Native Rust library 'pennylane_rust' not found. "
            "Run 'cargo build --release -p pennylane_rust' first."
        )

    lib = ctypes.CDLL(dll_path)
    lib.pl_photonic_decompose_clements.argtypes = [
        ctypes.c_size_t,
        ctypes.POINTER(ctypes.c_double),
        ctypes.POINTER(ctypes.c_double),
        ctypes.POINTER(ctypes.c_double),
        ctypes.POINTER(ctypes.c_double),
        ctypes.POINTER(ctypes.c_size_t),
        ctypes.POINTER(ctypes.c_size_t),
        ctypes.c_size_t,
    ]
    lib.pl_photonic_decompose_clements.restype = ctypes.c_size_t

    lib.pl_photonic_phase_to_heater_voltage.argtypes = [
        ctypes.c_double,
        ctypes.c_double,
        ctypes.c_double,
    ]
    lib.pl_photonic_phase_to_heater_voltage.restype = ctypes.c_double

    _RUST_LIB = lib
    return lib


def decompose_optical_unitary_to_mzi(
    unitary: np.ndarray,
    max_cells: int = 128,
    p_pi_mw: float = 15.0,
    resistance_ohm: float = 50.0,
) -> list[dict[str, float | int]]:
    """Decompose an m x m unitary matrix into Clements MZI phase/voltage cells via Rust."""
    arr = np.asarray(unitary, dtype=np.complex128)
    if arr.ndim != 2 or arr.shape[0] != arr.shape[1]:
        raise ValueError(f"Expected square unitary matrix, got shape {arr.shape}")

    lib = _load_pennylane_rust_lib()
    dim = arr.shape[0]
    flat_u = arr.ravel()
    u_real = (ctypes.c_double * (dim * dim))(*flat_u.real.tolist())
    u_imag = (ctypes.c_double * (dim * dim))(*flat_u.imag.tolist())

    thetas = (ctypes.c_double * max_cells)()
    phis = (ctypes.c_double * max_cells)()
    modes_a = (ctypes.c_size_t * max_cells)()
    modes_b = (ctypes.c_size_t * max_cells)()

    count = lib.pl_photonic_decompose_clements(
        dim, u_real, u_imag, thetas, phis, modes_a, modes_b, max_cells
    )

    cells: list[dict[str, float | int]] = []
    for i in range(count):
        theta = float(thetas[i])
        phi = float(phis[i])
        v_theta = float(lib.pl_photonic_phase_to_heater_voltage(theta, p_pi_mw, resistance_ohm))
        v_phi = float(lib.pl_photonic_phase_to_heater_voltage(phi, p_pi_mw, resistance_ohm))
        cells.append(
            {
                "mode_a": int(modes_a[i]),
                "mode_b": int(modes_b[i]),
                "theta_rad": theta,
                "phi_rad": phi,
                "v_theta_volts": v_theta,
                "v_phi_volts": v_phi,
            }
        )
    return cells


def get_pennylane_device(wires: int = 2, shots: Optional[int] = None) -> Any:
    """Lazily instantiate `RustQubitDevice` when `pennylane` and `pennylane_rust.dll` exist."""
    if not is_pennylane_available():
        raise ImportError(
            "The optional 'pennylane' package is not installed. "
            "Install with: pip install -e .[pennylane]"
        )

    repo_root = str(Path(__file__).resolve().parents[2])
    if repo_root not in sys.path:
        sys.path.insert(0, repo_root)

    from pennylane_rust_device import RustQubitDevice

    return RustQubitDevice(wires=wires, shots=shots)


def synthesize_pennylane_photonic_gds(
    unitary: np.ndarray, filename: str = "pennylane_photonic_qpu.gds"
) -> dict[str, Any]:
    """Synthesize a Clements MZI mesh + DAC calibration + silicon photonic GDSII mask."""
    repo_root = str(Path(__file__).resolve().parents[2])
    if repo_root not in sys.path:
        sys.path.insert(0, repo_root)

    from hardware_compiler import PhotonicHardwareCompiler
    from photonic_chip_layout import generate_photonic_qpu_gds

    arr = np.asarray(unitary, dtype=np.complex128)
    dim = arr.shape[0]
    cells = decompose_optical_unitary_to_mzi(arr)

    circuit_phases = {}
    components = []
    for idx, c in enumerate(cells):
        circuit_phases[f"MZI_{idx+1}_THETA"] = c["theta_rad"]
        circuit_phases[f"MZI_{idx+1}_PHI"] = c["phi_rad"]
        components.append({"type": "BS", "mode": c["mode_a"]})
        components.append({"type": "PS", "mode": c["mode_a"], "phi": c["theta_rad"]})
        components.append({"type": "BS", "mode": c["mode_a"]})
        components.append({"type": "PS", "mode": c["mode_a"], "phi": c["phi_rad"]})

    compiler = PhotonicHardwareCompiler(p_pi=0.020, resistance=100.0, v_ref=5.0, dac_bits=16)
    drive_table = compiler.compile_circuit_heaters(circuit_phases)
    gds_path = generate_photonic_qpu_gds({"modes": dim, "components": components}, filename=filename)
    gds_size = os.path.getsize(gds_path) if os.path.exists(gds_path) else 0

    return {
        "gds_path": os.path.abspath(gds_path),
        "gds_size_bytes": gds_size,
        "num_modes": dim,
        "num_mzis": len(cells),
        "mzi_cells": cells,
        "drive_table": drive_table,
    }
