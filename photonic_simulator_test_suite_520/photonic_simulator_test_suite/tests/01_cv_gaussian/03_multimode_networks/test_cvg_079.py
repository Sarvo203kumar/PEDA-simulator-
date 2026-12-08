"""
Test ID: CVG_079
Domain: Continuous-Variable Gaussian (CVG) — PennyLane default.gaussian / Strawberry Fields
Subdomain: multimode_networks
Description: 3-mode CV Gaussian Clements/TMS network measuring var_P.
"""
import os
import sys
import numpy as np

ROOT_DIR = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", "..", ".."))
if ROOT_DIR not in sys.path:
    sys.path.insert(0, ROOT_DIR)

from simulator_adapter import get_backend

TEST_ID = 'CVG_079'
DOMAIN = "cv_gaussian"
SUBDOMAIN = 'multimode_networks'
N_MODES = 3
MODE = 'single'
OPS_A = [('Displacement', [0.149066, 0.407205], [0]), ('Squeezing', [0.08312, -0.165977], [0]), ('Displacement', [0.364558, 1.871353], [1]), ('Squeezing', [0.102317, 0.32233], [1]), ('Displacement', [0.689056, -0.480949], [2]), ('Squeezing', [0.229502, 1.288894], [2]), ('Beamsplitter', [1.089161, -2.794377], [0, 1]), ('TwoModeSqueezing', [0.211648, -0.798842], [0, 2]), ('Beamsplitter', [1.446565, 2.604016], [1, 2]), ('TwoModeSqueezing', [0.103664, -0.9904], [0, 2])]
OPS_B = []
MEASUREMENT = ('var_P', 2)
EXPECTED = 1.1668806421
RTOL = 1e-4
ATOL = 1e-6


def evaluate(backend=None):
    be = get_backend(backend)
    val_a = be.run_cv_gaussian(N_MODES, OPS_A, MEASUREMENT)
    if MODE == "single":
        return float(val_a)
    val_b = be.run_cv_gaussian(N_MODES, OPS_B, MEASUREMENT)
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
