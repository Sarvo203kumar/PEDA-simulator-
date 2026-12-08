"""
High-Performance Zero-Copy Python Wrapper for diff_photonic_native (Milestone 4.5).
Direct C-ABI bindings to Rust solvers with NumPy buffer interoperability:
- PyModeSolver: 2D Semi-Vectorial Finite-Difference optical waveguide mode solver
- PyQuantumQpu: Clements unitary decomposition, gradient ascent calibration, and Boson sampling
- PyPdk: Multi-foundry GDSII layout synthesis, DRC, and Optical LVS
- PyThermal: Foster RC dynamic thermal network integration
"""

import ctypes
import os
from typing import Any, Dict, List, Optional, Tuple, Union
import numpy as np


def _load_native_library() -> ctypes.CDLL:
    """Locates and loads diff_photonic_native shared library (.dll / .so)."""
    candidates = [
        os.path.join(os.getcwd(), "target", "release", "diff_photonic_native.dll"),
        os.path.join(os.getcwd(), "target", "debug", "diff_photonic_native.dll"),
        os.path.join(os.getcwd(), "target", "release", "libdiff_photonic_native.so"),
        os.path.join(os.getcwd(), "target", "debug", "libdiff_photonic_native.so"),
        os.path.join(os.getcwd(), "target", "release", "libdiff_photonic_native.dylib"),
        os.path.join(os.getcwd(), "target", "debug", "libdiff_photonic_native.dylib"),
    ]
    for p in candidates:
        if os.path.exists(p):
            return ctypes.CDLL(p)
    raise FileNotFoundError("diff_photonic_native shared library not found. Run 'cargo build -p diff_photonic_pyo3'")


_LIB = _load_native_library()

# Setup C function signatures
_LIB.diff_photonic_version.restype = ctypes.c_char_p

_LIB.diff_photonic_mode_solver_2d.argtypes = [
    ctypes.c_double, ctypes.c_double, ctypes.c_double, ctypes.c_double, ctypes.c_double,
    ctypes.c_size_t, ctypes.c_size_t,
    ctypes.POINTER(ctypes.c_double), ctypes.POINTER(ctypes.c_double), ctypes.POINTER(ctypes.c_double)
]
_LIB.diff_photonic_mode_solver_2d.restype = ctypes.c_int32

_LIB.diff_photonic_clements_decompose.argtypes = [
    ctypes.c_size_t,
    ctypes.POINTER(ctypes.c_double), ctypes.POINTER(ctypes.c_double),
    ctypes.POINTER(ctypes.c_size_t),
    ctypes.POINTER(ctypes.c_size_t), ctypes.POINTER(ctypes.c_size_t),
    ctypes.POINTER(ctypes.c_double), ctypes.POINTER(ctypes.c_double),
    ctypes.POINTER(ctypes.c_double), ctypes.POINTER(ctypes.c_double)
]
_LIB.diff_photonic_clements_decompose.restype = ctypes.c_int32

_LIB.diff_photonic_clements_calibrate.argtypes = [
    ctypes.c_size_t,
    ctypes.POINTER(ctypes.c_double), ctypes.POINTER(ctypes.c_double),
    ctypes.c_size_t,
    ctypes.POINTER(ctypes.c_size_t), ctypes.POINTER(ctypes.c_size_t),
    ctypes.POINTER(ctypes.c_double), ctypes.POINTER(ctypes.c_double),
    ctypes.POINTER(ctypes.c_double), ctypes.POINTER(ctypes.c_double),
    ctypes.POINTER(ctypes.c_double),
    ctypes.c_size_t, ctypes.c_double,
    ctypes.POINTER(ctypes.c_double)
]
_LIB.diff_photonic_clements_calibrate.restype = ctypes.c_int32

_LIB.diff_photonic_boson_sampling.argtypes = [
    ctypes.c_size_t,
    ctypes.POINTER(ctypes.c_double), ctypes.POINTER(ctypes.c_double),
    ctypes.POINTER(ctypes.c_size_t), ctypes.POINTER(ctypes.c_size_t),
    ctypes.c_double,
    ctypes.POINTER(ctypes.c_double), ctypes.POINTER(ctypes.c_double), ctypes.POINTER(ctypes.c_double)
]
_LIB.diff_photonic_boson_sampling.restype = ctypes.c_int32

_LIB.diff_photonic_pdk_synthesize.argtypes = [
    ctypes.c_int32, ctypes.c_size_t,
    ctypes.POINTER(ctypes.c_double), ctypes.POINTER(ctypes.c_double),
    ctypes.POINTER(ctypes.c_size_t),
    ctypes.POINTER(ctypes.c_int32), ctypes.POINTER(ctypes.c_size_t),
    ctypes.POINTER(ctypes.c_int32)
]
_LIB.diff_photonic_pdk_synthesize.restype = ctypes.c_int32

_LIB.diff_photonic_thermal_foster_step.argtypes = [
    ctypes.c_size_t,
    ctypes.POINTER(ctypes.c_double), ctypes.POINTER(ctypes.c_double),
    ctypes.POINTER(ctypes.c_double),
    ctypes.c_double, ctypes.c_double,
    ctypes.POINTER(ctypes.c_double)
]
_LIB.diff_photonic_thermal_foster_step.restype = ctypes.c_int32

# Setup Phase 5 function signatures
_LIB.diff_photonic_sfwm_ring_jsa.argtypes = [
    ctypes.c_double, ctypes.c_double, ctypes.c_double, ctypes.c_double,
    ctypes.c_size_t, ctypes.c_double,
    ctypes.POINTER(ctypes.c_double), ctypes.POINTER(ctypes.c_double),
    ctypes.POINTER(ctypes.c_double), ctypes.POINTER(ctypes.c_double),
    ctypes.POINTER(ctypes.c_double)
]
_LIB.diff_photonic_sfwm_ring_jsa.restype = ctypes.c_int32

_LIB.diff_photonic_gaussian_state_create.argtypes = [ctypes.c_size_t]
_LIB.diff_photonic_gaussian_state_create.restype = ctypes.c_void_p

_LIB.diff_photonic_gaussian_state_free.argtypes = [ctypes.c_void_p]
_LIB.diff_photonic_gaussian_state_free.restype = None

_LIB.diff_photonic_gaussian_state_squeeze.argtypes = [ctypes.c_void_p, ctypes.c_size_t, ctypes.c_double, ctypes.c_double]
_LIB.diff_photonic_gaussian_state_squeeze.restype = ctypes.c_int32

_LIB.diff_photonic_gaussian_state_two_mode_squeeze.argtypes = [ctypes.c_void_p, ctypes.c_size_t, ctypes.c_size_t, ctypes.c_double, ctypes.c_double]
_LIB.diff_photonic_gaussian_state_two_mode_squeeze.restype = ctypes.c_int32

_LIB.diff_photonic_gaussian_state_loss.argtypes = [ctypes.c_void_p, ctypes.c_size_t, ctypes.c_double]
_LIB.diff_photonic_gaussian_state_loss.restype = ctypes.c_int32

_LIB.diff_photonic_gaussian_state_passive_unitary.argtypes = [ctypes.c_void_p, ctypes.c_size_t, ctypes.POINTER(ctypes.c_double), ctypes.POINTER(ctypes.c_double)]
_LIB.diff_photonic_gaussian_state_passive_unitary.restype = ctypes.c_int32

_LIB.diff_photonic_gaussian_state_get_cov.argtypes = [ctypes.c_void_p, ctypes.POINTER(ctypes.c_double), ctypes.POINTER(ctypes.c_double)]
_LIB.diff_photonic_gaussian_state_get_cov.restype = ctypes.c_int32

_LIB.diff_photonic_gbs_hafnian_prob.argtypes = [ctypes.c_void_p, ctypes.POINTER(ctypes.c_size_t), ctypes.POINTER(ctypes.c_double)]
_LIB.diff_photonic_gbs_hafnian_prob.restype = ctypes.c_int32

_LIB.diff_photonic_gbs_threshold_prob.argtypes = [ctypes.c_void_p, ctypes.POINTER(ctypes.c_uint8), ctypes.POINTER(ctypes.c_double)]
_LIB.diff_photonic_gbs_threshold_prob.restype = ctypes.c_int32

_LIB.diff_photonic_wigner_fock.argtypes = [
    ctypes.c_size_t,
    ctypes.c_double, ctypes.c_double, ctypes.c_double, ctypes.c_double,
    ctypes.c_size_t,
    ctypes.POINTER(ctypes.c_double), ctypes.POINTER(ctypes.c_double),
    ctypes.POINTER(ctypes.c_double), ctypes.POINTER(ctypes.c_double)
]
_LIB.diff_photonic_wigner_fock.restype = ctypes.c_int32

_LIB.diff_photonic_wigner_gaussian.argtypes = [
    ctypes.c_void_p, ctypes.c_size_t,
    ctypes.c_double, ctypes.c_double, ctypes.c_double, ctypes.c_double,
    ctypes.c_size_t,
    ctypes.POINTER(ctypes.c_double), ctypes.POINTER(ctypes.c_double),
    ctypes.POINTER(ctypes.c_double), ctypes.POINTER(ctypes.c_double)
]
_LIB.diff_photonic_wigner_gaussian.restype = ctypes.c_int32

# Setup Phase 6 function signatures
_LIB.diff_photonic_gaussian_state_displace.argtypes = [
    ctypes.c_void_p, ctypes.c_size_t, ctypes.c_double, ctypes.c_double
]
_LIB.diff_photonic_gaussian_state_displace.restype = ctypes.c_int32

_LIB.diff_photonic_spdc_ppln_jsa.argtypes = [
    ctypes.c_double, ctypes.c_double, ctypes.c_double,
    ctypes.c_size_t, ctypes.c_double,
    ctypes.POINTER(ctypes.c_double), ctypes.POINTER(ctypes.c_double),
    ctypes.POINTER(ctypes.c_double), ctypes.POINTER(ctypes.c_double),
]
_LIB.diff_photonic_spdc_ppln_jsa.restype = ctypes.c_int32

_LIB.diff_photonic_eme_taper.argtypes = [
    ctypes.c_double, ctypes.c_double, ctypes.c_double, ctypes.c_double,
    ctypes.c_double, ctypes.c_double, ctypes.c_size_t, ctypes.c_size_t,
    ctypes.POINTER(ctypes.c_double), ctypes.POINTER(ctypes.c_double),
    ctypes.POINTER(ctypes.c_double), ctypes.POINTER(ctypes.c_double),
]
_LIB.diff_photonic_eme_taper.restype = ctypes.c_int32

_LIB.diff_photonic_fdtd_straight_wg.argtypes = [
    ctypes.c_size_t, ctypes.c_size_t, ctypes.c_double, ctypes.c_size_t,
    ctypes.c_double, ctypes.c_double, ctypes.c_double, ctypes.c_double,
    ctypes.POINTER(ctypes.c_double), ctypes.POINTER(ctypes.c_double),
    ctypes.POINTER(ctypes.c_double),
]
_LIB.diff_photonic_fdtd_straight_wg.restype = ctypes.c_int32

_LIB.diff_photonic_inverse_design_bend.argtypes = [
    ctypes.c_double, ctypes.c_size_t, ctypes.c_double,
    ctypes.POINTER(ctypes.c_double), ctypes.POINTER(ctypes.c_double),
    ctypes.POINTER(ctypes.c_double), ctypes.POINTER(ctypes.c_double),
    ctypes.POINTER(ctypes.c_double), ctypes.POINTER(ctypes.c_size_t),
]
_LIB.diff_photonic_inverse_design_bend.restype = ctypes.c_int32

# Setup Phase 7 function signatures
_LIB.diff_photonic_euler_bend_compare.argtypes = [
    ctypes.c_double, ctypes.c_double, ctypes.c_double,
    ctypes.c_double, ctypes.c_double, ctypes.c_size_t, ctypes.c_size_t,
    ctypes.POINTER(ctypes.c_double), ctypes.POINTER(ctypes.c_double),
    ctypes.POINTER(ctypes.c_double), ctypes.POINTER(ctypes.c_double),
    ctypes.POINTER(ctypes.c_double), ctypes.POINTER(ctypes.c_double),
]
_LIB.diff_photonic_euler_bend_compare.restype = ctypes.c_int32

_LIB.diff_photonic_heralded_wigner.argtypes = [
    ctypes.c_double, ctypes.c_double, ctypes.c_double,
    ctypes.c_size_t, ctypes.c_size_t,
    ctypes.c_double, ctypes.c_double, ctypes.c_double, ctypes.c_double,
    ctypes.c_size_t,
    ctypes.POINTER(ctypes.c_double), ctypes.POINTER(ctypes.c_double),
    ctypes.POINTER(ctypes.c_double), ctypes.POINTER(ctypes.c_double),
]
_LIB.diff_photonic_heralded_wigner.restype = ctypes.c_int32

_LIB.diff_photonic_kerr_bistability.argtypes = [
    ctypes.c_double, ctypes.c_double, ctypes.c_double, ctypes.c_double,
    ctypes.c_double, ctypes.c_double, ctypes.c_size_t, ctypes.c_double, ctypes.c_size_t,
    ctypes.POINTER(ctypes.c_double), ctypes.POINTER(ctypes.c_double),
    ctypes.POINTER(ctypes.c_double), ctypes.POINTER(ctypes.c_double),
    ctypes.POINTER(ctypes.c_double),
]
_LIB.diff_photonic_kerr_bistability.restype = ctypes.c_int32

_LIB.diff_photonic_robust_splitter.argtypes = [
    ctypes.c_double, ctypes.POINTER(ctypes.c_double), ctypes.c_size_t,
    ctypes.c_size_t, ctypes.c_double,
    ctypes.POINTER(ctypes.c_double), ctypes.POINTER(ctypes.c_double),
    ctypes.POINTER(ctypes.c_double), ctypes.POINTER(ctypes.c_double),
    ctypes.POINTER(ctypes.c_double), ctypes.POINTER(ctypes.c_double),
    ctypes.POINTER(ctypes.c_size_t),
]
_LIB.diff_photonic_robust_splitter.restype = ctypes.c_int32


def native_version() -> str:
    """Returns the compiled native Rust library version string."""
    return _LIB.diff_photonic_version().decode("utf-8")


class PyModeSolver:
    """2D Semi-Vectorial Finite-Difference Waveguide Mode Solver."""

    @staticmethod
    def solve(
        wavelength_m: float = 1.55e-6,
        width_um: float = 0.45,
        height_um: float = 0.22,
        n_core: float = 3.476,
        n_clad: float = 1.444,
        nx: int = 50,
        ny: int = 40,
    ) -> Dict[str, float]:
        neff = ctypes.c_double(0.0)
        conf = ctypes.c_double(0.0)
        ng = ctypes.c_double(0.0)

        err = _LIB.diff_photonic_mode_solver_2d(
            wavelength_m, width_um, height_um, n_core, n_clad, nx, ny,
            ctypes.byref(neff), ctypes.byref(conf), ctypes.byref(ng)
        )
        if err != 0:
            raise RuntimeError(f"Mode solver failed with code {err}")

        return {
            "effective_index": neff.value,
            "confinement_factor": conf.value,
            "group_index": ng.value,
        }


class PyQuantumQpu:
    """Quantum Photonic Processor (QPU) compilation and Boson sampling."""

    @staticmethod
    def decompose_clements(unitary: np.ndarray) -> Dict[str, Any]:
        """Decomposes an M x M unitary into an MZI optical mesh."""
        arr = np.ascontiguousarray(unitary, dtype=complex)
        m = arr.shape[0]
        max_cells = m * (m - 1) // 2

        u_re = np.ascontiguousarray(arr.real, dtype=np.float64)
        u_im = np.ascontiguousarray(arr.imag, dtype=np.float64)

        num_cells = ctypes.c_size_t(0)
        cell_ma = (ctypes.c_size_t * max_cells)()
        cell_mb = (ctypes.c_size_t * max_cells)()
        cell_th = (ctypes.c_double * max_cells)()
        cell_ph = (ctypes.c_double * max_cells)()
        diag_ph = (ctypes.c_double * m)()
        init_fid = ctypes.c_double(0.0)

        err = _LIB.diff_photonic_clements_decompose(
            m,
            u_re.ctypes.data_as(ctypes.POINTER(ctypes.c_double)),
            u_im.ctypes.data_as(ctypes.POINTER(ctypes.c_double)),
            ctypes.byref(num_cells),
            cell_ma, cell_mb, cell_th, cell_ph, diag_ph,
            ctypes.byref(init_fid)
        )
        if err != 0:
            raise RuntimeError(f"Clements decomposition failed with code {err}")

        n_c = num_cells.value
        cells = []
        for i in range(n_c):
            cells.append({
                "mode_a": cell_ma[i],
                "mode_b": cell_mb[i],
                "theta_rad": cell_th[i],
                "phi_rad": cell_ph[i],
                "kappa1": 0.5,
                "kappa2": 0.5,
            })

        return {
            "num_modes": m,
            "num_cells": n_c,
            "initial_fidelity": init_fid.value,
            "cells": cells,
            "diagonal_phases": [diag_ph[i] for i in range(m)],
        }

    @staticmethod
    def calibrate_clements(
        unitary: np.ndarray,
        cells: List[Dict[str, Any]],
        diagonal_phases: List[float],
        iterations: int = 100,
        learning_rate: float = 0.05,
    ) -> Tuple[float, List[Dict[str, Any]], List[float]]:
        """Calibrates phase shifter angles under coupler imperfections via gradient ascent."""
        arr = np.ascontiguousarray(unitary, dtype=complex)
        m = arr.shape[0]
        n_c = len(cells)

        u_re = np.ascontiguousarray(arr.real, dtype=np.float64)
        u_im = np.ascontiguousarray(arr.imag, dtype=np.float64)

        cell_ma = (ctypes.c_size_t * n_c)(*[c["mode_a"] for c in cells])
        cell_mb = (ctypes.c_size_t * n_c)(*[c["mode_b"] for c in cells])
        cell_th = (ctypes.c_double * n_c)(*[c["theta_rad"] for c in cells])
        cell_ph = (ctypes.c_double * n_c)(*[c["phi_rad"] for c in cells])
        cell_k1 = (ctypes.c_double * n_c)(*[c.get("kappa1", 0.5) for c in cells])
        cell_k2 = (ctypes.c_double * n_c)(*[c.get("kappa2", 0.5) for c in cells])
        diag_ph = (ctypes.c_double * m)(*diagonal_phases)
        cal_fid = ctypes.c_double(0.0)

        err = _LIB.diff_photonic_clements_calibrate(
            m,
            u_re.ctypes.data_as(ctypes.POINTER(ctypes.c_double)),
            u_im.ctypes.data_as(ctypes.POINTER(ctypes.c_double)),
            n_c,
            cell_ma, cell_mb, cell_th, cell_ph, cell_k1, cell_k2,
            diag_ph, iterations, learning_rate,
            ctypes.byref(cal_fid)
        )
        if err != 0:
            raise RuntimeError(f"Clements calibration failed with code {err}")

        opt_cells = []
        for i in range(n_c):
            opt_cells.append({
                "mode_a": cell_ma[i],
                "mode_b": cell_mb[i],
                "theta_rad": cell_th[i],
                "phi_rad": cell_ph[i],
                "kappa1": cell_k1[i],
                "kappa2": cell_k2[i],
            })

        return cal_fid.value, opt_cells, [diag_ph[i] for i in range(m)]

    @staticmethod
    def sample_bosons(
        unitary: np.ndarray,
        input_fock: List[int],
        output_fock: List[int],
        distinguishability: float = 0.0,
    ) -> Dict[str, float]:
        """Computes transition probability via Ryser's algorithm matrix permanents."""
        arr = np.ascontiguousarray(unitary, dtype=complex)
        m = arr.shape[0]

        u_re = np.ascontiguousarray(arr.real, dtype=np.float64)
        u_im = np.ascontiguousarray(arr.imag, dtype=np.float64)

        in_c = (ctypes.c_size_t * m)(*input_fock)
        out_c = (ctypes.c_size_t * m)(*output_fock)

        p_q = ctypes.c_double(0.0)
        p_c = ctypes.c_double(0.0)
        p_act = ctypes.c_double(0.0)

        err = _LIB.diff_photonic_boson_sampling(
            m,
            u_re.ctypes.data_as(ctypes.POINTER(ctypes.c_double)),
            u_im.ctypes.data_as(ctypes.POINTER(ctypes.c_double)),
            in_c, out_c, distinguishability,
            ctypes.byref(p_q), ctypes.byref(p_c), ctypes.byref(p_act)
        )
        if err != 0:
            raise RuntimeError(f"Boson sampling failed with code {err}")

        bunching_ratio = p_q.value / max(p_c.value, 1e-15)
        return {
            "quantum_probability": p_q.value,
            "classical_probability": p_c.value,
            "actual_probability": p_act.value,
            "bunching_enhancement": bunching_ratio,
        }


class PyPdk:
    """Foundry PDK physical layout synthesis, GDSII mask, DRC, and Optical LVS."""

    FOUNDRIES = {
        "siepicubc": 0,
        "siepic": 0,
        "ubc": 0,
        "aimphotonics": 1,
        "aim": 1,
        "gffotonix": 2,
        "gf": 2,
    }

    @classmethod
    def synthesize(cls, foundry: str, unitary: np.ndarray) -> Dict[str, Any]:
        fid = cls.FOUNDRIES.get(foundry.lower(), 0)
        arr = np.ascontiguousarray(unitary, dtype=complex)
        m = arr.shape[0]

        u_re = np.ascontiguousarray(arr.real, dtype=np.float64)
        u_im = np.ascontiguousarray(arr.imag, dtype=np.float64)

        gds_size = ctypes.c_size_t(0)
        drc_clean = ctypes.c_int32(0)
        drc_violations = ctypes.c_size_t(0)
        lvs_clean = ctypes.c_int32(0)

        err = _LIB.diff_photonic_pdk_synthesize(
            fid, m,
            u_re.ctypes.data_as(ctypes.POINTER(ctypes.c_double)),
            u_im.ctypes.data_as(ctypes.POINTER(ctypes.c_double)),
            ctypes.byref(gds_size),
            ctypes.byref(drc_clean),
            ctypes.byref(drc_violations),
            ctypes.byref(lvs_clean)
        )
        if err != 0:
            raise RuntimeError(f"PDK synthesis failed with code {err}")

        return {
            "foundry": foundry,
            "gds_num_bytes": gds_size.value,
            "drc_clean": bool(drc_clean.value == 1),
            "drc_violations": drc_violations.value,
            "lvs_clean": bool(lvs_clean.value == 1),
        }


class PyThermal:
    """Foster RC dynamic thermal network integration."""

    @staticmethod
    def step(
        r_stages: List[float],
        c_stages: List[float],
        delta_t_stages: List[float],
        power_watts: float,
        dt_seconds: float,
    ) -> Tuple[List[float], float]:
        n = len(r_stages)
        r_c = (ctypes.c_double * n)(*r_stages)
        c_c = (ctypes.c_double * n)(*c_stages)
        dt_c = (ctypes.c_double * n)(*delta_t_stages)
        tot_rise = ctypes.c_double(0.0)

        err = _LIB.diff_photonic_thermal_foster_step(
            n, r_c, c_c, dt_c, power_watts, dt_seconds, ctypes.byref(tot_rise)
        )
        if err != 0:
            raise RuntimeError(f"Foster thermal step failed with code {err}")

        return [dt_c[i] for i in range(n)], tot_rise.value


class PySfwmRingSource:
    """Spontaneous Four-Wave Mixing (SFWM) Micro-Ring Resonator Source."""

    @staticmethod
    def compute_jsa(
        radius_m: float,
        pump_wavelength_m: float = 1550e-9,
        q_factor: float = 30000.0,
        pulse_duration_s: float = 0.8e-12,
        num_points: int = 32,
        span_linewidths: float = 4.0,
    ) -> Dict[str, Any]:
        omega_s = np.zeros(num_points, dtype=np.float64)
        omega_i = np.zeros(num_points, dtype=np.float64)
        jsi = np.zeros((num_points, num_points), dtype=np.float64)
        purity = ctypes.c_double(0.0)
        schmidt_k = ctypes.c_double(0.0)

        err = _LIB.diff_photonic_sfwm_ring_jsa(
            radius_m, pump_wavelength_m, q_factor, pulse_duration_s,
            num_points, span_linewidths,
            omega_s.ctypes.data_as(ctypes.POINTER(ctypes.c_double)),
            omega_i.ctypes.data_as(ctypes.POINTER(ctypes.c_double)),
            jsi.ctypes.data_as(ctypes.POINTER(ctypes.c_double)),
            ctypes.byref(purity),
            ctypes.byref(schmidt_k),
        )
        if err != 0:
            raise RuntimeError(f"SFWM ring JSA calculation failed with code {err}")

        return {
            "omega_s": omega_s,
            "omega_i": omega_i,
            "jsi": jsi,
            "spectral_purity": purity.value,
            "schmidt_number_k": schmidt_k.value,
        }


class PyGaussianState:
    """Continuous-Variable Multi-Mode Gaussian State."""

    def __init__(self, num_modes: int):
        self.num_modes = num_modes
        self._ptr = _LIB.diff_photonic_gaussian_state_create(num_modes)
        if not self._ptr:
            raise MemoryError("Failed to allocate GaussianState in Rust")

    def __del__(self):
        if hasattr(self, "_ptr") and self._ptr:
            _LIB.diff_photonic_gaussian_state_free(self._ptr)
            self._ptr = None

    def squeeze(self, mode: int, r: float, theta: float = 0.0) -> None:
        err = _LIB.diff_photonic_gaussian_state_squeeze(self._ptr, mode, r, theta)
        if err != 0:
            raise ValueError(f"Squeezing mode {mode} failed with code {err}")

    def two_mode_squeeze(self, mode_a: int, mode_b: int, r: float, theta: float = 0.0) -> None:
        err = _LIB.diff_photonic_gaussian_state_two_mode_squeeze(self._ptr, mode_a, mode_b, r, theta)
        if err != 0:
            raise ValueError(f"Two-mode squeezing between {mode_a} and {mode_b} failed with code {err}")

    def loss(self, mode: int, eta: float) -> None:
        err = _LIB.diff_photonic_gaussian_state_loss(self._ptr, mode, eta)
        if err != 0:
            raise ValueError(f"Applying loss on mode {mode} failed with code {err}")

    def displace(self, mode: int, alpha: complex) -> None:
        err = _LIB.diff_photonic_gaussian_state_displace(
            self._ptr, mode, float(alpha.real), float(alpha.imag)
        )
        if err != 0:
            raise ValueError(f"Displacing mode {mode} failed with code {err}")

    def passive_unitary(self, u: Union[List[List[complex]], np.ndarray]) -> None:
        arr = np.asarray(u, dtype=np.complex128)
        if arr.shape != (self.num_modes, self.num_modes):
            raise ValueError(f"Unitary dimension mismatch: expected ({self.num_modes}, {self.num_modes}), got {arr.shape}")
        u_re = np.ascontiguousarray(arr.real, dtype=np.float64)
        u_im = np.ascontiguousarray(arr.imag, dtype=np.float64)

        err = _LIB.diff_photonic_gaussian_state_passive_unitary(
            self._ptr, self.num_modes,
            u_re.ctypes.data_as(ctypes.POINTER(ctypes.c_double)),
            u_im.ctypes.data_as(ctypes.POINTER(ctypes.c_double)),
        )
        if err != 0:
            raise RuntimeError(f"Passive unitary transformation failed with code {err}")

    def covariance_matrix(self) -> np.ndarray:
        dim = 2 * self.num_modes
        cov = np.zeros((dim, dim), dtype=np.float64)
        err = _LIB.diff_photonic_gaussian_state_get_cov(
            self._ptr,
            cov.ctypes.data_as(ctypes.POINTER(ctypes.c_double)),
            None,
        )
        if err != 0:
            raise RuntimeError(f"Failed to get covariance matrix, code {err}")
        return cov

    def displacement(self) -> np.ndarray:
        dim = 2 * self.num_modes
        d = np.zeros(dim, dtype=np.float64)
        err = _LIB.diff_photonic_gaussian_state_get_cov(
            self._ptr,
            None,
            d.ctypes.data_as(ctypes.POINTER(ctypes.c_double)),
        )
        if err != 0:
            raise RuntimeError(f"Failed to get displacement vector, code {err}")
        return d

    def hafnian_probability(self, fock_counts: List[int]) -> float:
        if len(fock_counts) != self.num_modes:
            raise ValueError(f"Fock counts length {len(fock_counts)} != num_modes {self.num_modes}")
        fock_arr = (ctypes.c_size_t * self.num_modes)(*fock_counts)
        prob = ctypes.c_double(0.0)
        err = _LIB.diff_photonic_gbs_hafnian_prob(self._ptr, fock_arr, ctypes.byref(prob))
        if err != 0:
            raise RuntimeError(f"Hafnian probability calculation failed with code {err}")
        return prob.value

    def threshold_probability(self, clicks: List[bool]) -> float:
        if len(clicks) != self.num_modes:
            raise ValueError(f"Clicks length {len(clicks)} != num_modes {self.num_modes}")
        clicks_arr = (ctypes.c_uint8 * self.num_modes)(*[1 if c else 0 for c in clicks])
        prob = ctypes.c_double(0.0)
        err = _LIB.diff_photonic_gbs_threshold_prob(self._ptr, clicks_arr, ctypes.byref(prob))
        if err != 0:
            raise RuntimeError(f"Threshold probability calculation failed with code {err}")
        return prob.value


class PyWigner:
    """Wigner quasi-probability distribution evaluator."""

    @staticmethod
    def fock(
        n: int,
        x_min: float = -3.0,
        x_max: float = 3.0,
        p_min: float = -3.0,
        p_max: float = 3.0,
        num_points: int = 50,
    ) -> Dict[str, Any]:
        grid = np.zeros((num_points, num_points), dtype=np.float64)
        min_val = ctypes.c_double(0.0)
        max_val = ctypes.c_double(0.0)
        neg_vol = ctypes.c_double(0.0)

        err = _LIB.diff_photonic_wigner_fock(
            n, x_min, x_max, p_min, p_max, num_points,
            grid.ctypes.data_as(ctypes.POINTER(ctypes.c_double)),
            ctypes.byref(min_val),
            ctypes.byref(max_val),
            ctypes.byref(neg_vol),
        )
        if err != 0:
            raise RuntimeError(f"Wigner Fock evaluation failed with code {err}")

        return {
            "grid": grid,
            "min_value": min_val.value,
            "max_value": max_val.value,
            "negativity_volume": neg_vol.value,
            "x": np.linspace(x_min, x_max, num_points),
            "p": np.linspace(p_min, p_max, num_points),
        }

    @staticmethod
    def gaussian_mode(
        state: PyGaussianState,
        mode: int,
        x_min: float = -3.0,
        x_max: float = 3.0,
        p_min: float = -3.0,
        p_max: float = 3.0,
        num_points: int = 50,
    ) -> Dict[str, Any]:
        grid = np.zeros((num_points, num_points), dtype=np.float64)
        min_val = ctypes.c_double(0.0)
        max_val = ctypes.c_double(0.0)
        neg_vol = ctypes.c_double(0.0)

        err = _LIB.diff_photonic_wigner_gaussian(
            state._ptr, mode, x_min, x_max, p_min, p_max, num_points,
            grid.ctypes.data_as(ctypes.POINTER(ctypes.c_double)),
            ctypes.byref(min_val),
            ctypes.byref(max_val),
            ctypes.byref(neg_vol),
        )
        if err != 0:
            raise RuntimeError(f"Wigner Gaussian mode evaluation failed with code {err}")

        return {
            "grid": grid,
            "min_value": min_val.value,
            "max_value": max_val.value,
            "negativity_volume": neg_vol.value,
            "x": np.linspace(x_min, x_max, num_points),
            "p": np.linspace(p_min, p_max, num_points),
        }

    @staticmethod
    def heralded_tmsv(
        r_squeeze: float = 0.25,
        eta_signal: float = 0.85,
        eta_idler: float = 0.85,
        herald_photons: int = 1,
        n_cutoff: int = 14,
        x_min: float = -3.5,
        x_max: float = 3.5,
        p_min: float = -3.5,
        p_max: float = 3.5,
        num_points: int = 51,
    ) -> Dict[str, Any]:
        grid = np.zeros((num_points, num_points), dtype=np.float64)
        origin_val = ctypes.c_double(0.0)
        neg_vol = ctypes.c_double(0.0)
        herald_prob = ctypes.c_double(0.0)

        err = _LIB.diff_photonic_heralded_wigner(
            r_squeeze,
            eta_signal,
            eta_idler,
            herald_photons,
            n_cutoff,
            x_min,
            x_max,
            p_min,
            p_max,
            num_points,
            grid.ctypes.data_as(ctypes.POINTER(ctypes.c_double)),
            ctypes.byref(origin_val),
            ctypes.byref(neg_vol),
            ctypes.byref(herald_prob),
        )
        if err != 0:
            raise RuntimeError(f"Heralded TMSV Wigner evaluation failed with code {err}")

        return {
            "grid": grid,
            "origin_value": origin_val.value,
            "negativity_volume": neg_vol.value,
            "heralding_probability": herald_prob.value,
            "x": np.linspace(x_min, x_max, num_points),
            "p": np.linspace(p_min, p_max, num_points),
        }


class PySpdcSource:
    """chi(2) Quasi-Phase-Matched PPLN Waveguide SPDC Source."""

    @staticmethod
    def compute_jsa(
        length_m: float = 10e-3,
        pump_wavelength_m: float = 775e-9,
        pulse_duration_s: float = 1.2e-12,
        num_points: int = 32,
        bandwidth_rad_s: float = 8.0e12,
    ) -> Dict[str, Any]:
        poling = ctypes.c_double(0.0)
        jsi = np.zeros((num_points, num_points), dtype=np.float64)
        purity = ctypes.c_double(0.0)
        schmidt_k = ctypes.c_double(0.0)

        err = _LIB.diff_photonic_spdc_ppln_jsa(
            length_m, pump_wavelength_m, pulse_duration_s,
            num_points, bandwidth_rad_s,
            ctypes.byref(poling),
            jsi.ctypes.data_as(ctypes.POINTER(ctypes.c_double)),
            ctypes.byref(purity),
            ctypes.byref(schmidt_k),
        )
        if err != 0:
            raise RuntimeError(f"SPDC PPLN JSA calculation failed with code {err}")

        return {
            "poling_period_m": poling.value,
            "jsi": jsi,
            "spectral_purity": purity.value,
            "schmidt_number_k": schmidt_k.value,
        }


class PyEmeSolver:
    """Eigenmode Expansion (EME) Solver with Redheffer Star Products."""

    @staticmethod
    def solve_taper(
        wavelength_m: float = 1.55e-6,
        total_length_m: float = 15.0e-6,
        width_start_m: float = 0.45e-6,
        width_end_m: float = 1.10e-6,
        n_core: float = 2.80,
        n_clad: float = 1.444,
        num_slices: int = 10,
        num_modes: int = 12,
    ) -> Dict[str, float]:
        trans = ctypes.c_double(0.0)
        refl = ctypes.c_double(0.0)
        phase = ctypes.c_double(0.0)
        uerr = ctypes.c_double(0.0)

        err = _LIB.diff_photonic_eme_taper(
            wavelength_m, total_length_m, width_start_m, width_end_m,
            n_core, n_clad, num_slices, num_modes,
            ctypes.byref(trans), ctypes.byref(refl), ctypes.byref(phase), ctypes.byref(uerr),
        )
        if err != 0:
            raise RuntimeError(f"EME taper solve failed with code {err}")

        return {
            "fundamental_transmission": trans.value,
            "fundamental_reflection": refl.value,
            "fundamental_phase_rad": phase.value,
            "unitarity_error": uerr.value,
        }


class PyFdtdSolver:
    """2D TMz Yee-Grid FDTD Solver with CPML & DFT Monitors."""

    @staticmethod
    def solve_straight_waveguide(
        nx: int = 64,
        ny: int = 56,
        dx_m: float = 0.035e-6,
        num_steps: int = 300,
        wavelength_m: float = 1.55e-6,
        core_width_m: float = 0.45e-6,
        n_core: float = 2.80,
        n_clad: float = 1.444,
    ) -> Dict[str, float]:
        dt_s = ctypes.c_double(0.0)
        max_abs = ctypes.c_double(0.0)
        flux = ctypes.c_double(0.0)

        err = _LIB.diff_photonic_fdtd_straight_wg(
            nx, ny, dx_m, num_steps, wavelength_m, core_width_m, n_core, n_clad,
            ctypes.byref(dt_s), ctypes.byref(max_abs), ctypes.byref(flux),
        )
        if err != 0:
            raise RuntimeError(f"FDTD simulation failed with code {err}")

        return {
            "dt_s": dt_s.value,
            "max_field_abs": max_abs.value,
            "guided_flux": flux.value,
        }


class PyInverseDesigner:
    """Maxwell Adjoint Electromagnetic Topology Optimizer."""

    @staticmethod
    def optimize_90deg_bend(
        wavelength_m: float = 1.55e-6,
        max_iters: int = 35,
        learning_rate: float = 0.14,
    ) -> Dict[str, Any]:
        init_t = ctypes.c_double(0.0)
        final_t = ctypes.c_double(0.0)
        init_obj = ctypes.c_double(0.0)
        final_obj = ctypes.c_double(0.0)
        bin_frac = ctypes.c_double(0.0)
        poly_count = ctypes.c_size_t(0)

        err = _LIB.diff_photonic_inverse_design_bend(
            wavelength_m, max_iters, learning_rate,
            ctypes.byref(init_t), ctypes.byref(final_t),
            ctypes.byref(init_obj), ctypes.byref(final_obj),
            ctypes.byref(bin_frac), ctypes.byref(poly_count),
        )
        if err != 0:
            raise RuntimeError(f"Adjoint inverse design failed with code {err}")

        return {
            "initial_transmission": init_t.value,
            "final_transmission": final_t.value,
            "initial_objective": init_obj.value,
            "final_objective": final_obj.value,
            "binary_fraction": bin_frac.value,
            "polygon_count": poly_count.value,
        }

    @staticmethod
    def optimize_robust_1x2_splitter(
        wavelength_m: float = 1.55e-6,
        extra_wavelengths_m: Optional[List[float]] = None,
        max_iters: int = 22,
        learning_rate: float = 0.14,
    ) -> Dict[str, Any]:
        extras = extra_wavelengths_m if extra_wavelengths_m is not None else [1.53e-6, 1.57e-6]
        extra_arr = np.asarray(extras, dtype=np.float64)
        extra_ptr = extra_arr.ctypes.data_as(ctypes.POINTER(ctypes.c_double)) if len(extra_arr) > 0 else None

        nom_t = ctypes.c_double(0.0)
        ero_t = ctypes.c_double(0.0)
        dil_t = ctypes.c_double(0.0)
        worst_t = ctypes.c_double(0.0)
        imbal = ctypes.c_double(0.0)
        bin_frac = ctypes.c_double(0.0)
        poly_count = ctypes.c_size_t(0)

        err = _LIB.diff_photonic_robust_splitter(
            wavelength_m,
            extra_ptr,
            len(extra_arr),
            max_iters,
            learning_rate,
            ctypes.byref(nom_t),
            ctypes.byref(ero_t),
            ctypes.byref(dil_t),
            ctypes.byref(worst_t),
            ctypes.byref(imbal),
            ctypes.byref(bin_frac),
            ctypes.byref(poly_count),
        )
        if err != 0:
            raise RuntimeError(f"Robust 1x2 splitter optimization failed with code {err}")

        return {
            "nominal_total_transmission": nom_t.value,
            "eroded_total_transmission": ero_t.value,
            "dilated_total_transmission": dil_t.value,
            "worst_corner_transmission": worst_t.value,
            "channel_imbalance_pct": imbal.value,
            "binary_fraction": bin_frac.value,
            "polygon_count": poly_count.value,
        }


class PyBendAnalyzer:
    """Conformal Mapping EME Comparison for Circular vs Clothoid Euler Bends."""

    @staticmethod
    def compare_circular_vs_euler(
        wavelength_m: float = 1.55e-6,
        eff_radius_um: float = 2.2,
        core_width_m: float = 0.45e-6,
        n_core: float = 2.80,
        n_clad: float = 1.444,
        num_bend_slices: int = 24,
        num_modes: int = 10,
    ) -> Dict[str, float]:
        ct = ctypes.c_double(0.0)
        et = ctypes.c_double(0.0)
        cl = ctypes.c_double(0.0)
        el = ctypes.c_double(0.0)
        cx = ctypes.c_double(0.0)
        ex = ctypes.c_double(0.0)

        err = _LIB.diff_photonic_euler_bend_compare(
            wavelength_m,
            eff_radius_um,
            core_width_m,
            n_core,
            n_clad,
            num_bend_slices,
            num_modes,
            ctypes.byref(ct),
            ctypes.byref(et),
            ctypes.byref(cl),
            ctypes.byref(el),
            ctypes.byref(cx),
            ctypes.byref(ex),
        )
        if err != 0:
            raise RuntimeError(f"Conformal EME bend compare failed with code {err}")

        return {
            "circular_transmission": ct.value,
            "euler_transmission": et.value,
            "circular_loss_db": cl.value,
            "euler_loss_db": el.value,
            "circular_higher_order_crosstalk": cx.value,
            "euler_higher_order_crosstalk": ex.value,
        }


class PyKerrCavity:
    """chi(3) Kerr Nonlinear Optical Cavity SVEA Bistability Hysteresis Solver."""

    @staticmethod
    def evaluate_bistability(
        gamma_tot: float = 1.0,
        gamma_in: float = 0.5,
        detuning: float = 2.5,
        g_kerr: float = 1.0,
        p_min: float = 0.0,
        p_max: float = 7.0,
        num_steps_per_direction: int = 41,
        dt: float = 0.05,
        settle_steps: int = 2000,
    ) -> Dict[str, Any]:
        n_total = 2 * num_steps_per_direction
        powers = np.zeros(n_total, dtype=np.float64)
        energies = np.zeros(n_total, dtype=np.float64)
        lower_mid = ctypes.c_double(0.0)
        upper_mid = ctypes.c_double(0.0)
        max_res = ctypes.c_double(0.0)

        err = _LIB.diff_photonic_kerr_bistability(
            gamma_tot,
            gamma_in,
            detuning,
            g_kerr,
            p_min,
            p_max,
            num_steps_per_direction,
            dt,
            settle_steps,
            powers.ctypes.data_as(ctypes.POINTER(ctypes.c_double)),
            energies.ctypes.data_as(ctypes.POINTER(ctypes.c_double)),
            ctypes.byref(lower_mid),
            ctypes.byref(upper_mid),
            ctypes.byref(max_res),
        )
        if err != 0:
            raise RuntimeError(f"Kerr cavity bistability sweep failed with code {err}")

        return {
            "input_powers": powers,
            "intracavity_energies": energies,
            "lower_branch_energy_at_mid": lower_mid.value,
            "upper_branch_energy_at_mid": upper_mid.value,
            "max_steady_residual": max_res.value,
        }


