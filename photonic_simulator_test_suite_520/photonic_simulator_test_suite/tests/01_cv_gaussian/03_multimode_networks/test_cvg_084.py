"""
Test ID: CVG_084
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

TEST_ID = 'CVG_084'
DOMAIN = "cv_gaussian"
SUBDOMAIN = 'multimode_networks'
N_MODES = 3
MODE = 'single'
OPS_A = [('Displacement', [0.103334, 1.136619], [0]), ('Squeezing', [0.430819, -1.468984], [0]), ('Displacement', [0.733906, 0.406567], [1]), ('Squeezing', [0.054655, 0.605365], [1]), ('Displacement', [0.630952, -0.633518], [2]), ('Squeezing', [0.050393, 2.867239], [2]), ('Beamsplitter', [0.169245, -0.129389], [0, 1]), ('TwoModeSqueezing', [0.199015, -0.885688], [0, 2]), ('Beamsplitter', [1.066184, 2.503538], [1, 2]), ('TwoModeSqueezing', [0.050522, -2.85301], [0, 2])]
OPS_B = []
MEASUREMENT = ('var_P', 1)
EXPECTED = 1.0719951093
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
