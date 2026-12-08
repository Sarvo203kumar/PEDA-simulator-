"""
Test ID: FOCK_009
Domain: Continuous-Variable Fock Space — Strawberry Fields Fock / Truncated Bosonic Backend
Subdomain: fock_prep_and_gaussian_gates
Description: Single-mode Fock |2> + Gaussian gates (cutoff=10) measuring mean_photon.
"""
import os
import sys
import numpy as np

ROOT_DIR = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", "..", ".."))
if ROOT_DIR not in sys.path:
    sys.path.insert(0, ROOT_DIR)

from simulator_adapter import get_backend

TEST_ID = 'FOCK_009'
DOMAIN = "cv_fock"
SUBDOMAIN = 'fock_prep_and_gaussian_gates'
N_MODES = 1
CUTOFF = 10
INIT_FOCK = [2]
MODE = 'single'
OPS_A = [('Displacement', [0.406345, -0.203853], [0]), ('Rotation', [-1.603775], [0]), ('Squeezing', [0.333459, -1.21966], [0])]
OPS_B = []
MEASUREMENT = ('mean_photon', 0)
EXPECTED = 2.8522188468
RTOL = 1e-4
ATOL = 1e-6


def evaluate(backend=None):
    be = get_backend(backend)
    val_a = be.run_cv_fock(N_MODES, CUTOFF, INIT_FOCK, OPS_A, MEASUREMENT)
    if MODE == "single":
        return float(val_a)
    val_b = be.run_cv_fock(N_MODES, CUTOFF, INIT_FOCK, OPS_B, MEASUREMENT)
    return float(abs(val_a - val_b))


def test_case(backend=None):
    actual = evaluate(backend)
    assert np.isclose(actual, EXPECTED, rtol=RTOL, atol=ATOL), (
        f"{TEST_ID} failed: actual={actual:.8f}, expected={EXPECTED:.8f}"
    )


if __name__ == "__main__":
    be_name = sys.argv[1] if len(sys.argv) > 1 else None
    actual = evaluate(be_name)
    ok = np.isclose(actual, EXPECTED, rtol=RTOL, atol=ATOL)
    print(f"[{'PASS' if ok else 'FAIL'}] {TEST_ID} | actual={actual:.8f} | expected={EXPECTED:.8f}")
    sys.exit(0 if ok else 1)
