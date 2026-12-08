"""
Unit Tests and Analytical Benchmarks for Quantum Photonic Bridge (Milestone 6).
Verifies Stinespring Unitary Dilation, Bosonic Commutation Preservation, Benchmark BM-8 (HOM Dip V=1.000),
and POVM Single-Photon Detector Models.
"""

import pytest
import numpy as np
import jax
import jax.numpy as jnp

jax.config.update("jax_enable_x64", True)

from diff_photonic_eda.quantum import (
    stinespring_unitary_dilation,
    verify_bosonic_commutation,
    compute_two_photon_state,
    hom_interference_dip,
    SNSPDDetector,
    PNRDDetector,
)
from diff_photonic_eda.models.directional_coupler import directional_coupler


def test_stinespring_unitary_dilation_preserves_bosonic_commutation():
    """
    Verifies that Halmos-Stinespring dilation maps an arbitrary lossy S-matrix
    into an exact unitary matrix U in U(2M) preserving [b_i, b_j^H] = delta_ij.
    """
    # Create lossy 4-port directional coupler with 3 dB insertion loss
    S_lossy = directional_coupler(wavelength=1.55e-6, coupling_ratio=0.5, insertion_loss_dB=3.0)

    # Dilate 4x4 lossy matrix to 8x8 unitary
    U_dilated = stinespring_unitary_dilation(S_lossy)
    assert U_dilated.shape == (8, 8)

    # Verify strict unitarity U @ U^H = I_8
    is_unitary, max_dev = verify_bosonic_commutation(U_dilated)
    assert is_unitary, f"Dilated matrix violates unitarity: max deviation = {max_dev:.4e}"
    assert max_dev < 1e-12


def test_bm8_hom_two_photon_interference_visibility():
    """
    BM-8: Hong-Ou-Mandel (HOM) Quantum Interference Benchmark.
    Target: Visibility V = 1.000 for ideal 50:50 directional coupler beamsplitter.
    """
    # 50:50 lossless beamsplitter transfer matrix from input (in1, in2) to output (out1, out2)
    # Through: 1/sqrt(2), Cross: -j/sqrt(2)
    U_bs = np.array(
        [[1.0 / np.sqrt(2.0), -1.0j / np.sqrt(2.0)], [-1.0j / np.sqrt(2.0), 1.0 / np.sqrt(2.0)]],
        dtype=np.complex128,
    )

    # Compute two-photon state
    state = compute_two_photon_state(U_bs)
    # Zero coincidence amplitude
    np.testing.assert_allclose(state["p_11"], 0.0, atol=1e-15)
    # Bunching into |2, 0> and |0, 2> with equal 50% probability
    np.testing.assert_allclose(state["p_20"], 0.5, atol=1e-15)
    np.testing.assert_allclose(state["p_02"], 0.5, atol=1e-15)
    np.testing.assert_allclose(state["p_total"], 1.0, atol=1e-15)

    # Sweep optical time delay
    delays_ps = np.linspace(-5.0, 5.0, 201)
    hom_res = hom_interference_dip(U_bs, delays_ps, coherence_time_ps=1.0)

    # BM-8 Verification: HOM Visibility must equal exactly 1.000
    v = hom_res["visibility"]
    np.testing.assert_allclose(v, 1.000, atol=1e-12)
    assert hom_res["min_coincidence"] < 1e-15
    np.testing.assert_allclose(hom_res["max_coincidence"], 0.5, atol=1e-12)

    # With 20% distinguishability, visibility must drop to 0.800
    hom_res_dist = hom_interference_dip(
        U_bs, delays_ps, coherence_time_ps=1.0, distinguishability=0.20
    )
    np.testing.assert_allclose(hom_res_dist["visibility"], 0.800, atol=1e-12)


def test_snspd_and_pnrd_detector_models():
    """Verifies threshold SNSPD click probability and PNRD POVM transition matrix normalization."""
    # SNSPD
    snspd = SNSPDDetector(efficiency=0.90, dark_count_rate_hz=50.0, gate_window_ns=1.0)
    p_click_0 = snspd.detection_probability(0)
    p_click_1 = snspd.detection_probability(1)
    p_click_2 = snspd.detection_probability(2)

    assert p_click_0 < 1e-6  # Only dark count click for vacuum
    np.testing.assert_allclose(p_click_1, 0.90, atol=1e-4)  # ~90% for single photon
    np.testing.assert_allclose(p_click_2, 1.0 - 0.1**2, atol=1e-4)  # 99% for two photons

    # PNRD
    pnrd = PNRDDetector(efficiency=0.85, max_photons=4)
    P = pnrd.povm_matrix()
    assert P.shape == (5, 5)

    # Columns must sum to 1.0 (probability conservation for each input photon number n)
    col_sums = np.sum(P, axis=0)
    np.testing.assert_allclose(col_sums, 1.0, atol=1e-12)

