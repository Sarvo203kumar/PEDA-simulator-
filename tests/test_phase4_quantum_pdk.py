"""
Phase 4 Integration Test: Quantum Hardware Co-Design & Foundry PDK via Python SDK.
Verifies Clements unitary decomposition, multi-photon Boson Sampling with Ryser's permanent,
automated physical GDSII mask synthesis with DRC and Optical LVS cleanliness,
and high-performance zero-copy native C-ABI bridges (PyModeSolver, PyQuantumQpu, PyPdk, PyThermal).
"""

import math
import os
import sys
import numpy as np
import pytest

# Ensure python directory is in path
sys.path.insert(0, os.path.abspath(os.path.join(os.path.dirname(__file__), "..", "python")))

from diff_photonic import (
    PhotonicClient,
    PyModeSolver,
    PyQuantumQpu,
    PyPdk,
    PyThermal,
    native_version,
)


def build_qft_4x4():
    """Constructs 4-point Discrete Fourier Transform (QFT) unitary matrix."""
    f4 = np.zeros((4, 4), dtype=complex)
    for j in range(4):
        for k in range(4):
            angle = 2.0 * math.pi * (j * k) / 4.0
            f4[j, k] = 0.5 * (math.cos(angle) + 1j * math.sin(angle))
    return f4


def test_phase4_clements_decomposition_via_sdk():
    """Verifies that an arbitrary 4x4 unitary decomposes into 6 MZI cells with fidelity > 0.9999."""
    f4 = build_qft_4x4()

    with PhotonicClient.spawn() as client:
        # Check daemon health
        health = client.health()
        assert health["status"] == "healthy"
        assert health["service_name"] == "diff-photonic-service"

        # Decompose target unitary
        resp = client.decompose_clements(f4)
        assert resp["num_modes"] == 4
        assert resp["num_cells"] == 6
        assert resp["initial_fidelity"] > 0.9999
        assert len(resp["cells"]) == 6
        assert len(resp["diagonal_phases"]) == 4


def test_phase4_boson_sampling_and_bunching_via_sdk():
    """Verifies Ryser matrix permanent and 2x quantum bunching enhancement on 4-port QFT."""
    f4 = build_qft_4x4()

    with PhotonicClient.spawn() as client:
        # Input |1, 1, 0, 0> -> Output |2, 0, 0, 0>
        resp = client.sample_bosons(
            matrix=f4,
            input_fock=[1, 1, 0, 0],
            output_fock=[2, 0, 0, 0],
            distinguishability=0.0,
        )

        p_quantum = resp["quantum_probability"]
        p_classical = resp["classical_probability"]
        enhancement = resp["quantum_bunching_enhancement"]

        # BM-11 analytical benchmarks:
        assert math.isclose(p_quantum, 0.1250, abs_tol=1e-4)
        assert math.isclose(p_classical, 0.0625, abs_tol=1e-4)
        assert math.isclose(enhancement, 2.0, abs_tol=1e-4)


def test_phase4_pdk_synthesis_and_drc_lvs_via_sdk():
    """Verifies GDSII mask synthesis, 100% DRC clean, and 100% Optical LVS clean tapeout."""
    f4 = build_qft_4x4()

    with PhotonicClient.spawn() as client:
        # Synthesize on SiEPIC UBC PDK
        resp = client.synthesize_pdk(foundry="SiEpicUbc", matrix=f4)

        assert resp["foundry"] == "SiEpicUbc"
        assert resp["num_cells"] == 6
        assert resp["gds_num_bytes"] > 2048
        assert resp["drc_clean"] is True
        assert resp["drc_violations"] == 0
        assert resp["lvs_clean"] is True


def test_phase4_native_c_abi_version():
    """Verifies native C-ABI shared library loading and version string."""
    ver = native_version()
    assert ver == "0.1.0"


def test_phase4_native_mode_solver():
    """Verifies 2D mode solver directly via high-speed C-ABI bridge."""
    mode = PyModeSolver.solve(
        wavelength_m=1.55e-6,
        width_um=0.45,
        height_um=0.22,
        n_core=3.476,
        n_clad=1.444,
    )
    assert 2.0 < mode["effective_index"] < 3.5
    assert mode["confinement_factor"] > 0.50
    assert mode["group_index"] > 2.0


def test_phase4_native_qpu_decomposition_and_calibration():
    """Verifies Clements decomposition and gradient calibration via C-ABI bridge."""
    f4 = build_qft_4x4()

    decomp = PyQuantumQpu.decompose_clements(f4)
    assert decomp["num_modes"] == 4
    assert decomp["num_cells"] == 6
    assert decomp["initial_fidelity"] > 0.9999

    # Introduce 5% fabrication coupler errors
    for c in decomp["cells"]:
        c["kappa1"] = 0.525
        c["kappa2"] = 0.485

    # Gradient calibration to restore fidelity > 0.9999
    cal_fid, opt_cells, opt_diag = PyQuantumQpu.calibrate_clements(
        f4, decomp["cells"], decomp["diagonal_phases"], iterations=60, learning_rate=0.08
    )
    assert cal_fid > 0.9999


def test_phase4_native_boson_sampling():
    """Verifies multi-photon Boson Sampling directly through C-ABI Ryser permanents."""
    f4 = build_qft_4x4()

    res = PyQuantumQpu.sample_bosons(
        f4,
        input_fock=[1, 1, 0, 0],
        output_fock=[2, 0, 0, 0],
        distinguishability=0.0,
    )
    assert math.isclose(res["quantum_probability"], 0.1250, abs_tol=1e-4)
    assert math.isclose(res["classical_probability"], 0.0625, abs_tol=1e-4)
    assert math.isclose(res["bunching_enhancement"], 2.0, abs_tol=1e-4)


def test_phase4_native_pdk_synthesis():
    """Verifies physical GDSII mask, DRC, and Optical LVS directly through C-ABI."""
    f4 = build_qft_4x4()

    pdk_res = PyPdk.synthesize("SiEpicUbc", f4)
    assert pdk_res["gds_num_bytes"] > 2048
    assert pdk_res["drc_clean"] is True
    assert pdk_res["drc_violations"] == 0
    assert pdk_res["lvs_clean"] is True


def test_phase4_native_thermal_foster_step():
    """Verifies Foster RC exponential state transition via C-ABI."""
    r_stages = [800.0, 1200.0, 500.0]
    c_stages = [2.5e-9, 1.25e-8, 3.0e-7]
    dt_stages = [0.0, 0.0, 0.0]
    power = 0.020  # 20 mW
    dt = 10.0e-6

    new_dt, tot_rise = PyThermal.step(r_stages, c_stages, dt_stages, power, dt)
    assert len(new_dt) == 3
    assert tot_rise > 0.0
    assert tot_rise < sum(r_stages) * power
