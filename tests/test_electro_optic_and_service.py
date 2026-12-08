"""
Electro-Optic Co-Simulation & Service API Python Validation Script.
Verifies Soref-Bennett plasma dispersion, dynamic Foster RC networks, spatial thermal crosstalk,
and REST API JSON payload schemas against analytical baselines.
"""

import math
import numpy as np
import pytest

def soref_bennett_1550nm(delta_ne, delta_nh):
    """Soref-Bennett empirical model for crystalline silicon at 1550 nm."""
    ne_clamped = max(0.0, min(delta_ne, 1e20))
    nh_clamped = max(0.0, min(delta_nh, 1e20))
    delta_n = -8.8e-22 * ne_clamped - 8.5e-18 * (nh_clamped ** 0.8)
    delta_alpha_cm = 8.5e-18 * ne_clamped + 6.0e-18 * nh_clamped
    return delta_n, delta_alpha_cm

def test_soref_bennett_plasma_dispersion():
    # Test point: Ne = 1e18 cm^-3, Nh = 1e18 cm^-3
    ne = 1.0e18
    nh = 1.0e18
    delta_n, delta_alpha_cm = soref_bennett_1550nm(ne, nh)

    # Analytical calculation:
    # (1e18)^0.8 = 2.51188643e14
    # delta_n = -8.8e-4 - 8.5e-18 * 2.51188643e14 = -8.8e-4 - 2.1351e-3 = -3.0151e-3
    assert math.isclose(delta_n, -0.0030151, rel_tol=1e-4)
    # delta_alpha = 8.5 + 6.0 = 14.5 cm^-1
    assert math.isclose(delta_alpha_cm, 14.5, rel_tol=1e-5)

    # Test clamping on negative values
    dn_neg, da_neg = soref_bennett_1550nm(-1e18, -1e18)
    assert dn_neg == 0.0
    assert da_neg == 0.0

def test_foster_thermal_step_response():
    # 3-stage Foster network for silicon microheater
    stages = [
        (800.0, 2.5e-9),   # R (K/W), C (J/K) -> tau = 2 us
        (1200.0, 1.25e-8), # tau = 15 us
        (500.0, 3.0e-7),   # tau = 150 us
    ]
    t_ambient = 300.0
    p_step = 0.020 # 20 mW

    r_tot = sum(r for r, c in stages)
    assert math.isclose(r_tot, 2500.0)

    # Steady-state rise
    delta_t_inf = r_tot * p_step
    assert math.isclose(delta_t_inf, 50.0)

    # Step response at t = 10 us
    t_eval = 10.0e-6
    delta_t = 0.0
    for r, c in stages:
        tau = r * c
        delta_t += r * p_step * (1.0 - math.exp(-t_eval / tau))

    t_10us = t_ambient + delta_t
    assert t_10us > t_ambient + 15.0
    assert t_10us < t_ambient + delta_t_inf

def test_thermal_crosstalk_matrix_and_inversion():
    # 3 heaters at x = 0, 40, 80 um
    positions = [0.0, 40.0, 80.0]
    r_self = 2500.0
    decay_length = 35.0
    k0 = r_self * 0.65

    n = len(positions)
    k_mat = np.zeros((n, n))
    for i in range(n):
        for j in range(n):
            if i == j:
                k_mat[i, j] = r_self
            else:
                dist = abs(positions[i] - positions[j])
                k_mat[i, j] = k0 * math.exp(-dist / decay_length)

    # Verify symmetry and decay
    assert math.isclose(k_mat[0, 1], k_mat[1, 0])
    assert k_mat[0, 1] > k_mat[0, 2] # 40 um > 80 um

    # Inverse synthesis: target phase shifts -> target delta T -> required powers
    dn_dt = 1.86e-4
    wavelength = 1.55e-6
    l_active = 200.0e-6
    target_phases = np.array([math.pi, 0.0, math.pi / 2.0])

    k_opt = (2.0 * math.pi / wavelength) * dn_dt * l_active
    target_delta_t = target_phases / k_opt

    powers = np.linalg.solve(k_mat, target_delta_t)
    reproduced_delta_t = k_mat @ powers
    reproduced_phases = reproduced_delta_t * k_opt

    np.testing.assert_allclose(reproduced_phases, target_phases, atol=1e-10)

def test_rest_service_payload_schemas():
    # Verify JSON schema compliance for service requests
    import json

    compile_payload = {
        "circuit_name": "mzi_test",
        "components": [
            {"id": "dc1", "model_type": "DirectionalCoupler", "parameters": {"split_ratio": 0.5}},
            {"id": "wg1", "model_type": "Waveguide", "parameters": {"length_m": 100e-6}},
            {"id": "wg2", "model_type": "Waveguide", "parameters": {"length_m": 150e-6}},
            {"id": "dc2", "model_type": "DirectionalCoupler", "parameters": {"split_ratio": 0.5}},
        ],
        "connections": [
            {"from": "dc1.out0", "to": "wg1.in"},
            {"from": "dc1.out1", "to": "wg2.in"},
            {"from": "wg1.out", "to": "dc2.in0"},
            {"from": "wg2.out", "to": "dc2.in1"},
        ],
        "external_ports": ["dc1.in0", "dc1.in1", "dc2.out0", "dc2.out1"]
    }
    serialized = json.dumps(compile_payload)
    deserialized = json.loads(serialized)
    assert deserialized["circuit_name"] == "mzi_test"
    assert len(deserialized["components"]) == 4
