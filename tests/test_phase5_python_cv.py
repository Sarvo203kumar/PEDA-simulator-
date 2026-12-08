"""
Phase 5 Python Validation Suite:
Continuous-Variable Gaussian Quantum Photonics, Nonlinear Sources, Hafnians, and Wigner Negativity.

Validates Golden Benchmark Gates:
- BM-14: Ring SFWM JSA & Schmidt Spectral Purity P = 1/K
- BM-15: Canonical Symplectic Invariance & Covariance Mechanics
- BM-16: Exact Hafnian Multi-Mode TMSV Photon Statistics
- BM-17: Heralded Single-Photon Wigner Origin Negativity W(0, 0) = -1/pi and delta > 0
"""

import math
import os
import sys
import numpy as np
import pytest

# Ensure python directory is in path
sys.path.insert(0, os.path.abspath(os.path.join(os.path.dirname(__file__), "..", "python")))

from diff_photonic.native import (
    PySfwmRingSource,
    PyGaussianState,
    PyWigner,
    native_version,
)


def test_native_version_loaded():
    ver = native_version()
    assert ver == "0.1.0"


def test_bm14_ring_sfwm_jsa():
    """Validates Milestone 5.1 & BM-14: Ring SFWM JSA and Schmidt purity."""
    res = PySfwmRingSource.compute_jsa(
        radius_m=10.0e-6,
        pump_wavelength_m=1550e-9,
        q_factor=30_000.0,
        pulse_duration_s=0.8e-12,
        num_points=32,
        span_linewidths=4.0,
    )

    assert "omega_s" in res
    assert "omega_i" in res
    assert "jsi" in res
    assert res["omega_s"].shape == (32,)
    assert res["omega_i"].shape == (32,)
    assert res["jsi"].shape == (32, 32)

    purity = res["spectral_purity"]
    schmidt_k = res["schmidt_number_k"]

    print(f"\n[BM-14 Python] Purity = {purity:.4f}, Schmidt K = {schmidt_k:.4f}")
    assert purity > 0.80, f"Expected high purity for pulsed ring SFWM, got {purity}"
    assert 1.0 <= schmidt_k < 1.30, f"Schmidt number out of range: {schmidt_k}"

    total_jsi = float(np.sum(res["jsi"]))
    assert abs(total_jsi - 1.0) < 0.05, f"JSI total intensity must sum to ~1.0, got {total_jsi}"


def test_bm15_and_bm16_gaussian_state_and_hafnian():
    """Validates Milestones 5.2 & 5.3: Symplectic TMSV and Hafnian photon statistics."""
    r = 0.65
    ch = math.cosh(r)
    sh = math.sinh(r)
    th = math.tanh(r)

    state = PyGaussianState(num_modes=2)

    # Initial vacuum state
    cov_vac = state.covariance_matrix()
    np.testing.assert_allclose(cov_vac, 0.5 * np.eye(4), atol=1e-12)

    # Apply Two-Mode Squeezing
    state.two_mode_squeeze(0, 1, r=r, theta=0.0)
    cov_tmsv = state.covariance_matrix()

    # Diagonal elements must equal 0.5 * cosh(2r)
    expected_diag = 0.5 * math.cosh(2 * r)
    for i in range(4):
        assert abs(cov_tmsv[i, i] - expected_diag) < 1e-10

    # Test Hafnian photon probabilities
    p00_exact = 1.0 / (ch * ch)
    p11_exact = (th ** 2) / (ch * ch)
    p22_exact = (th ** 4) / (ch * ch)

    p00_haf = state.hafnian_probability([0, 0])
    p11_haf = state.hafnian_probability([1, 1])
    p22_haf = state.hafnian_probability([2, 2])
    p10_haf = state.hafnian_probability([1, 0])
    p01_haf = state.hafnian_probability([0, 1])

    print(f"\n[BM-16 Python] TMSV r={r}:")
    print(f"  P(0, 0): exact={p00_exact:.6f}, hafnian={p00_haf:.6f}")
    print(f"  P(1, 1): exact={p11_exact:.6f}, hafnian={p11_haf:.6f}")
    print(f"  P(2, 2): exact={p22_exact:.6f}, hafnian={p22_haf:.6f}")

    assert abs(p00_haf - p00_exact) < 1e-4
    assert abs(p11_haf - p11_exact) < 1e-4
    assert abs(p22_haf - p22_exact) < 1e-4
    assert p10_haf < 1e-10
    assert p01_haf < 1e-10

    # Test threshold click probabilities
    p_unclicked = state.threshold_probability([False, False])
    assert abs(p_unclicked - p00_exact) < 1e-4

    p_both_click = state.threshold_probability([True, True])
    p_both_click_exact = th ** 2
    assert abs(p_both_click - p_both_click_exact) < 1e-4


def test_bm17_wigner_fock_and_negativity():
    """Validates Milestone 5.4 & BM-17: Non-Gaussian Wigner function and negativity."""
    # Fock state |1>
    num_pts = 61
    fock1 = PyWigner.fock(n=1, x_min=-3.0, x_max=3.0, p_min=-3.0, p_max=3.0, num_points=num_pts)

    assert fock1["grid"].shape == (num_pts, num_pts)
    mid = num_pts // 2
    w_origin = fock1["grid"][mid, mid]
    expected_origin = -1.0 / math.pi

    print(f"\n[BM-17 Python] Single-photon W(0,0): {w_origin:.6f}, expected: {expected_origin:.6f}")
    print(f"  Min value: {fock1['min_value']:.6f}")
    print(f"  Negativity volume delta: {fock1['negativity_volume']:.6f}")

    assert abs(w_origin - expected_origin) < 1e-4
    assert fock1["min_value"] < -0.31
    assert fock1["negativity_volume"] > 0.20

    # Vacuum state via PyWigner.gaussian_mode
    vac_state = PyGaussianState(num_modes=1)
    vac_wig = PyWigner.gaussian_mode(vac_state, mode=0, x_min=-3.0, x_max=3.0, p_min=-3.0, p_max=3.0, num_points=num_pts)
    w_vac_origin = vac_wig["grid"][mid, mid]
    assert abs(w_vac_origin - 1.0 / math.pi) < 1e-4
    assert vac_wig["min_value"] >= 0.0
    assert vac_wig["negativity_volume"] == 0.0


def test_passive_unitary_and_optical_loss():
    """Validates passive unitary embedding and optical attenuation on Gaussian states."""
    state = PyGaussianState(num_modes=2)
    state.two_mode_squeeze(0, 1, r=0.5)

    # 50:50 Beamsplitter unitary
    inv_sqrt2 = 1.0 / math.sqrt(2.0)
    bs = np.array([
        [inv_sqrt2, inv_sqrt2],
        [inv_sqrt2, -inv_sqrt2],
    ], dtype=np.complex128)

    state.passive_unitary(bs)
    cov_after_bs = state.covariance_matrix()
    assert cov_after_bs.shape == (4, 4)

    # Apply 100% loss (eta = 0.0) -> must thermalize fully to vacuum
    state.loss(0, eta=0.0)
    cov_loss = state.covariance_matrix()
    assert abs(cov_loss[0, 0] - 0.5) < 1e-10
    assert abs(cov_loss[1, 1] - 0.5) < 1e-10
