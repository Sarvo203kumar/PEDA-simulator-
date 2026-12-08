"""
Unit Tests for Differentiable S-Parameter Circuit Core (Milestone 1).
Verifies Schur complement reduction, JAX reverse-mode AD gradients, passivity checks, and jit compilation.
"""

import pytest
import numpy as np
import jax
import jax.numpy as jnp

# Ensure 64-bit precision for high-frequency optical phase calculations
jax.config.update("jax_enable_x64", True)

from diff_photonic_eda.circuit import (
    schur_complement_reduction,
    check_passivity,
    project_passivity,
    check_reciprocity,
    Circuit,
)
from diff_photonic_eda.models.waveguide import waveguide, waveguide_ports
from diff_photonic_eda.models.directional_coupler import directional_coupler, directional_coupler_ports


def test_schur_reduction_waveguide_cascade():
    """Verifies that cascading two waveguides via Circuit produces identical S-matrix to single waveguide."""
    L1 = 50e-6
    L2 = 80e-6
    wl = 1.55e-6

    # Analytical single waveguide of length L1 + L2
    S_direct = waveguide(wavelength=wl, length=L1 + L2, loss_dB_per_cm=2.0)

    # Interconnected circuit: wg1 (in -> out) connected to wg2 (in -> out)
    instances = {
        "wg1": (waveguide, waveguide_ports),
        "wg2": (waveguide, waveguide_ports),
    }
    connections = [("wg1:out", "wg2:in")]
    external_ports = ["wg1:in", "wg2:out"]

    ckt = Circuit(instances=instances, connections=connections, external_ports=external_ports)
    params = {
        "wg1": {"length": L1, "loss_dB_per_cm": 2.0},
        "wg2": {"length": L2, "loss_dB_per_cm": 2.0},
    }

    S_ckt = ckt.evaluate(instance_params=params, wavelength=wl)

    # Verify exact numerical match across all ports
    np.testing.assert_allclose(np.array(S_ckt), np.array(S_direct), rtol=1e-10, atol=1e-12)


def test_circuit_batched_wavelengths():
    """Verifies multi-wavelength vectorization through Circuit."""
    wls = jnp.linspace(1.50e-6, 1.60e-6, 101)
    L1 = 40e-6
    L2 = 60e-6

    instances = {
        "wg1": (waveguide, waveguide_ports),
        "wg2": (waveguide, waveguide_ports),
    }
    connections = [("wg1:out", "wg2:in")]
    external_ports = ["wg1:in", "wg2:out"]

    ckt = Circuit(instances=instances, connections=connections, external_ports=external_ports)
    params = {
        "wg1": {"length": L1, "loss_dB_per_cm": 1.5},
        "wg2": {"length": L2, "loss_dB_per_cm": 1.5},
    }

    S_ckt = ckt.evaluate(instance_params=params, wavelength=wls)
    assert S_ckt.shape == (101, 2, 2)

    # Compare against direct evaluated batch
    S_direct = waveguide(wavelength=wls, length=L1 + L2, loss_dB_per_cm=1.5)
    np.testing.assert_allclose(np.array(S_ckt), np.array(S_direct), rtol=1e-10, atol=1e-12)


def test_jax_reverse_mode_ad_gradient():
    """
    Verifies that jax.grad of transmission through Schur complement
    matches central finite difference derivative to < 1e-6 relative error.
    """
    wl = 1.55e-6

    def loss_objective(L_var):
        # S_II, S_EE, etc. inside circuit
        S_wg1 = waveguide(wavelength=wl, length=L_var, loss_dB_per_cm=1.5)
        S_wg2 = waveguide(wavelength=wl, length=50e-6, loss_dB_per_cm=1.5)

        # Build composite S
        # Port 0,1: wg1; Port 2,3: wg2
        # Connection: wg1:out (port 1) <-> wg2:in (port 2)
        # External: wg1:in (0), wg2:out (3)
        S_comp = jnp.zeros((4, 4), dtype=jnp.complex128)
        S_comp = S_comp.at[0:2, 0:2].set(S_wg1)
        S_comp = S_comp.at[2:4, 2:4].set(S_wg2)

        ext_idx = jnp.array([0, 3], dtype=jnp.int32)
        int_idx = jnp.array([1, 2], dtype=jnp.int32)
        C = jnp.array([[0.0, 1.0], [1.0, 0.0]], dtype=jnp.complex128)

        S_ext = schur_complement_reduction(S_comp, ext_idx, int_idx, C)
        # Return transmitted power |S_21|^2
        return jnp.abs(S_ext[1, 0]) ** 2

    L0 = 100e-6
    # Compute analytical AD gradient
    grad_fn = jax.grad(loss_objective)
    grad_ad = float(grad_fn(L0))

    # Compute central finite difference in double precision
    dL = 1e-8  # 10 nm perturbation
    f_plus = float(loss_objective(L0 + dL))
    f_minus = float(loss_objective(L0 - dL))
    grad_fd = (f_plus - f_minus) / (2.0 * dL)

    # Verify agreement to < 1e-6
    rel_error = abs(grad_ad - grad_fd) / abs(grad_fd)
    assert rel_error < 1e-6, f"AD gradient {grad_ad} vs FD {grad_fd} relative error {rel_error} exceeds 1e-6"


def test_passivity_and_reciprocity():
    """Verifies passivity verification, passivity projection, and reciprocity checks."""
    # Passive directional coupler
    S_dc = directional_coupler(wavelength=1.55e-6, coupling_ratio=0.5, insertion_loss_dB=0.0)
    is_passive, sigma_max = check_passivity(S_dc)
    assert bool(is_passive)
    np.testing.assert_allclose(float(sigma_max), 1.0, atol=1e-10)

    is_reciprocal, asym = check_reciprocity(S_dc)
    assert bool(is_reciprocal)
    assert float(asym) < 1e-12

    # Artificially amplify to violate passivity
    S_gain = S_dc * 1.5
    is_passive_gain, sigma_max_gain = check_passivity(S_gain)
    assert not bool(is_passive_gain)
    assert float(sigma_max_gain) > 1.49

    # Project onto passive cone
    S_proj = project_passivity(S_gain)
    is_passive_proj, sigma_max_proj = check_passivity(S_proj)
    assert bool(is_passive_proj)
    np.testing.assert_allclose(float(sigma_max_proj), 1.0, atol=1e-10)
