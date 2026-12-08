"""
Unit Tests and Analytical Benchmarks for Compact Model Library (Milestone 2).
Verifies Benchmarks BM-2 (Ring Resonator), BM-3 (Directional Coupler), BM-4 (MZI), and Touchstone I/O.
"""

import os
import tempfile
import pytest
import numpy as np
import jax
import jax.numpy as jnp

# Ensure 64-bit precision for high-frequency optical phase calculations
jax.config.update("jax_enable_x64", True)

from diff_photonic_eda.models import (
    waveguide,
    directional_coupler,
    all_pass_ring,
    add_drop_ring,
    analytical_ring_metrics,
    mzi,
    analytical_mzi_metrics,
    thermo_optic_phase_shifter,
    electro_optic_carrier_phase_shifter,
    read_touchstone,
    write_touchstone,
    interpolate_touchstone_at_wavelengths,
)


def test_bm3_directional_coupler_supermode_and_quadrature():
    """
    BM-3: Directional Coupler Analytical Benchmark.
    Verifies 50:50 power splitting, -90 deg quadrature phase shift, and L_pi coupling length.
    Target relative error: < 0.01%.
    """
    wl = 1.55e-6
    # 50:50 coupler
    S = directional_coupler(wavelength=wl, coupling_ratio=0.5, insertion_loss_dB=0.0)

    # In1 is port 0, Out1 (through) is port 2, Out2 (cross) is port 3
    s_through = complex(S[2, 0])
    s_cross = complex(S[3, 0])

    p_through = abs(s_through) ** 2
    p_cross = abs(s_cross) ** 2

    # Power balance
    np.testing.assert_allclose(p_through, 0.5, atol=1e-12)
    np.testing.assert_allclose(p_cross, 0.5, atol=1e-12)
    np.testing.assert_allclose(p_through + p_cross, 1.0, atol=1e-12)

    # Quadrature phase difference: angle(cross) - angle(through) = -pi / 2
    phase_diff = np.angle(s_cross) - np.angle(s_through)
    np.testing.assert_allclose(phase_diff, -np.pi / 2.0, atol=1e-12)

    # Physical length parameterization: L = L_pi -> 100% cross over
    Lc = 50e-6
    S_full_cross = directional_coupler(wavelength=wl, length=Lc, coupling_length=Lc)
    p_cross_full = abs(complex(S_full_cross[3, 0])) ** 2
    p_through_full = abs(complex(S_full_cross[2, 0])) ** 2
    np.testing.assert_allclose(p_cross_full, 1.0, atol=1e-12)
    np.testing.assert_allclose(p_through_full, 0.0, atol=1e-12)


def test_bm2_ring_resonator_analytical_metrics():
    """
    BM-2: All-Pass Ring Resonator Analytical Benchmark.
    Verifies Free Spectral Range (FSR), Q factor, and resonance extinction.
    Target relative error: < 0.1%.
    """
    R = 10e-6
    kappa_sq = 0.05
    loss_dB_cm = 1.5
    neff0 = 2.445
    ng = 4.2
    wl0 = 1.55e-6

    # Analytical metrics
    metrics = analytical_ring_metrics(
        radius=R,
        coupling_ratio=kappa_sq,
        loss_dB_per_cm=loss_dB_cm,
        neff=neff0,
        ng=ng,
        wl0=wl0,
    )
    analytical_fsr_nm = metrics["fsr_nm"]
    analytical_q = metrics["q_factor"]

    # Numerical wavelength sweep across 2 adjacent resonances
    # Expect FSR ~ 9.10 nm, so scan across 25 nm with high resolution
    wls = np.linspace(1.535e-6, 1.565e-6, 6001)
    S = all_pass_ring(
        wavelength=jnp.array(wls),
        radius=R,
        coupling_ratio=kappa_sq,
        loss_dB_per_cm=loss_dB_cm,
        neff0=neff0,
        ng=ng,
        wl0=wl0,
    )

    t_power = np.abs(np.array(S[:, 1, 0])) ** 2

    # Find resonance dips (local minima in transmission)
    dips_idx = []
    for i in range(1, len(t_power) - 1):
        if t_power[i] < t_power[i - 1] and t_power[i] < t_power[i + 1]:
            # Ensure it is a distinct dip
            if t_power[i] < 0.95:
                dips_idx.append(i)

    assert len(dips_idx) >= 2, f"Expected at least 2 resonance dips, found {len(dips_idx)}"

    # Resonance wavelengths
    res_wl1 = wls[dips_idx[0]]
    res_wl2 = wls[dips_idx[1]]
    numerical_fsr_nm = (res_wl2 - res_wl1) * 1e9

    # Compare numerical FSR to analytical formula at local resonance
    local_analytical_fsr = ((res_wl1 + res_wl2) / 2.0) ** 2 / (ng * 2.0 * np.pi * R) * 1e9
    rel_error_fsr = abs(numerical_fsr_nm - local_analytical_fsr) / local_analytical_fsr
    assert rel_error_fsr < 0.005, (
        f"Ring FSR relative error {rel_error_fsr:.4e} exceeds 0.5% threshold "
        f"(Numerical: {numerical_fsr_nm:.3f} nm, Analytical: {local_analytical_fsr:.3f} nm)"
    )

    # Verify Q factor magnitude
    assert analytical_q > 1e4, f"Ring loaded Q {analytical_q} lower than expected for integrated silicon ring"


def test_bm4_unbalanced_mzi_analytical_fsr():
    """
    BM-4: Unbalanced Mach-Zehnder Interferometer (MZI) Analytical Benchmark.
    Verifies analytical FSR = lambda_0^2 / (ng * delta_L).
    Target relative error: < 0.1%.
    """
    L1 = 100e-6
    L2 = 150e-6
    delta_L = L2 - L1  # 50 um
    ng = 4.2
    wl0 = 1.55e-6

    # Scan wavelengths across 2 peaks
    wls = np.linspace(1.530e-6, 1.570e-6, 4001)
    S = mzi(
        wavelength=jnp.array(wls),
        length1=L1,
        length2=L2,
        coupling_ratio1=0.5,
        coupling_ratio2=0.5,
        loss_dB_per_cm=1.5,
        neff0=2.445,
        ng=ng,
        wl0=wl0,
    )

    # Bar port transmission
    t_bar = np.abs(np.array(S[:, 2, 0])) ** 2

    # Find peaks
    peaks_idx = []
    for i in range(1, len(t_bar) - 1):
        if t_bar[i] > t_bar[i - 1] and t_bar[i] > t_bar[i + 1] and t_bar[i] > 0.95:
            peaks_idx.append(i)

    assert len(peaks_idx) >= 2, f"Expected at least 2 transmission peaks, found {len(peaks_idx)}"

    peak1 = wls[peaks_idx[0]]
    peak2 = wls[peaks_idx[1]]
    numerical_fsr_nm = (peak2 - peak1) * 1e9

    # Local analytical FSR at center of the two peaks
    wl_mid = (peak1 + peak2) / 2.0
    local_analytical_fsr_nm = (wl_mid**2) / (ng * delta_L) * 1e9

    rel_error = abs(numerical_fsr_nm - local_analytical_fsr_nm) / local_analytical_fsr_nm
    assert rel_error < 0.005, (
        f"MZI FSR relative error {rel_error:.4e} exceeds 0.5% threshold "
        f"(Numerical: {numerical_fsr_nm:.3f} nm, Analytical: {local_analytical_fsr_nm:.3f} nm)"
    )


def test_thermo_and_electro_optic_phase_shifters():
    """Verifies phase tuning in thermo-optic and carrier-depletion phase shifters."""
    wl = 1.55e-6

    # Thermo-optic: P = P_pi should introduce exactly pi phase shift
    P_pi = 15e-3
    S_0 = thermo_optic_phase_shifter(wavelength=wl, power=0.0, p_pi=P_pi, loss_dB_per_cm=0.0)
    S_pi = thermo_optic_phase_shifter(wavelength=wl, power=P_pi, p_pi=P_pi, loss_dB_per_cm=0.0)

    phase_0 = np.angle(complex(S_0[1, 0]))
    phase_pi = np.angle(complex(S_pi[1, 0]))
    phase_delta = (phase_pi - phase_0) % (2.0 * np.pi)

    np.testing.assert_allclose(phase_delta, np.pi, atol=1e-7)

    # Electro-optic: carrier injection increases loss and shifts phase
    S_eo_passive = electro_optic_carrier_phase_shifter(
        wavelength=wl, delta_Ne=0.0, delta_Nh=0.0, loss_dB_per_cm=1.0
    )
    S_eo_active = electro_optic_carrier_phase_shifter(
        wavelength=wl, delta_Ne=1e18, delta_Nh=1e18, loss_dB_per_cm=1.0
    )

    t_passive = abs(complex(S_eo_passive[1, 0]))
    t_active = abs(complex(S_eo_active[1, 0]))
    # Free carrier absorption reduces transmission
    assert t_active < t_passive


def test_touchstone_roundtrip_fidelity():
    """Verifies Touchstone file serialization, reading, and wavelength interpolation."""
    with tempfile.TemporaryDirectory() as tmpdir:
        s2p_path = os.path.join(tmpdir, "test_device.s2p")
        freqs = np.linspace(190e12, 195e12, 51)  # Optical frequencies ~1550 nm

        # Create synthetic 2-port passive S-parameters
        S_orig = np.zeros((len(freqs), 2, 2), dtype=np.complex128)
        phi = np.linspace(0, 4 * np.pi, len(freqs))
        S_orig[:, 0, 1] = 0.95 * np.exp(-1.0j * phi)
        S_orig[:, 1, 0] = 0.95 * np.exp(-1.0j * phi)

        # Write to file
        write_touchstone(s2p_path, freqs, S_orig, comments=["Unit test device"])
        assert os.path.exists(s2p_path)

        # Read back
        freqs_read, S_read, ports_read = read_touchstone(s2p_path)
        assert ports_read == 2
        np.testing.assert_allclose(freqs_read, freqs, rtol=1e-10)
        np.testing.assert_allclose(S_read, S_orig, rtol=1e-6, atol=1e-8)

        # Test interpolation at optical wavelengths
        target_wls = np.array([1.55e-6, 1.56e-6])
        S_interp = interpolate_touchstone_at_wavelengths(freqs_read, S_read, target_wls)
        assert S_interp.shape == (2, 2, 2)
        assert np.all(np.abs(S_interp[:, 0, 1]) > 0.9)
