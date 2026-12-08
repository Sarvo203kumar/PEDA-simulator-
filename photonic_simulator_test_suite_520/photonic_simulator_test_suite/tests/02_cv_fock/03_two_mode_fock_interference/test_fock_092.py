"""
Test ID: FOCK_092
Domain: Continuous-Variable Fock Space — Strawberry Fields Fock / Truncated Bosonic Backend
Subdomain: two_mode_fock_interference
Description: Two-mode Fock PNR readout circuit measuring fock_prob.
"""
import os
import sys
import numpy as np

ROOT_DIR = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", "..", ".."))
if ROOT_DIR not in sys.path:
    sys.path.insert(0, ROOT_DIR)

from simulator_adapter import get_backend

TEST_ID = 'FOCK_092'
DOMAIN = "cv_fock"
SUBDOMAIN = 'two_mode_fock_interference'
N_MODES = 2
CUTOFF = 6
INIT_FOCK = [1, 0]
MODE = 'single'
OPS_A = [('Displacement', [0.176181, -1.074328], [1]), ('Beamsplitter', [1.283918, -2.038459], [0, 1])]
OPS_B = []
MEASUREMENT = ('fock_prob', [0, 1])
EXPECTED = 0.8918180130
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
