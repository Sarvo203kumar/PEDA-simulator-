"""
Unit Tests for Layout and PDK Netlist Adapter (Milestone 4).
Verifies OpticalNetlist loading, LVS checking, route interconnect generation, and JAX circuit simulation.
"""

import json
import pytest
import numpy as np
import jax
import jax.numpy as jnp

jax.config.update("jax_enable_x64", True)

from diff_photonic_eda.layout import OpticalNetlist


def test_optical_netlist_lvs_and_circuit_compilation():
    """Verifies that an optical netlist compiles and simulates accurately through JAX."""
    # Define a Mach-Zehnder Interferometer netlist with two couplers and interconnect routes
    netlist_dict = {
        "instances": {
            "dc_in": {"component": "directional_coupler", "settings": {"coupling_ratio": 0.5}},
            "dc_out": {"component": "directional_coupler", "settings": {"coupling_ratio": 0.5}},
        },
        "routes": [
            # Upper arm route: length 100 um
            {"from": "dc_in:out1", "to": "dc_out:in1", "length": 100e-6, "loss_dB_per_cm": 1.5},
            # Lower arm route: length 150 um (delta_L = 50 um)
            {"from": "dc_in:out2", "to": "dc_out:in2", "length": 150e-6, "loss_dB_per_cm": 1.5},
        ],
        "ports": {
            "in1": "dc_in:in1",
            "in2": "dc_in:in2",
            "out1": "dc_out:out1",
            "out2": "dc_out:out2",
        },
    }

    netlist = OpticalNetlist(netlist_dict)

    # LVS Check
    is_valid, errors = netlist.perform_lvs()
    assert is_valid, f"Optical LVS check failed with errors: {errors}"

    # Compile to Circuit
    ckt, default_params = netlist.compile_circuit()
    assert ckt.total_ports == 12  # 2 couplers (4+4) + 2 route waveguides (2+2) = 12 ports total
    assert len(ckt.ext_indices_list) == 4
    assert len(ckt.int_indices_list) == 8

    # Evaluate circuit at 1550 nm
    wls = jnp.linspace(1.54e-6, 1.56e-6, 101)
    S_ckt = ckt.evaluate(instance_params=default_params, wavelength=wls)

    assert S_ckt.shape == (101, 4, 4)

    # Verify passivity: sigma_max <= 1.0 across all wavelengths
    s_vals = np.linalg.svd(np.array(S_ckt), compute_uv=False)
    sigma_max = np.max(s_vals)
    assert sigma_max <= 1.0000001, f"Compiled circuit violates passivity: sigma_max = {sigma_max}"


def test_optical_netlist_lvs_error_detection():
    """Verifies that optical short circuits and dangling ports are flagged by LVS."""
    invalid_dict = {
        "instances": {
            "wg1": {"component": "waveguide", "settings": {"length": 100e-6}},
            "wg2": {"component": "waveguide", "settings": {"length": 100e-6}},
        },
        "connections": [
            ("wg1:out", "wg2:in"),
            ("wg1:out", "wg2:out"),  # Error: wg1:out connected twice!
        ],
        "ports": {
            "in": "wg1:in",
            "bad_port": "wg_unknown:port1",  # Error: unknown instance
        },
    }

    netlist = OpticalNetlist(invalid_dict)
    is_valid, errors = netlist.perform_lvs()
    assert not is_valid
    assert len(errors) >= 2
    assert any("connected multiple times" in e for e in errors)
    assert any("references unknown port" in e for e in errors)

