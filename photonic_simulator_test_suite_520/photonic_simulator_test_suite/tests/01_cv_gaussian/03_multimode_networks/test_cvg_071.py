"""
Test ID: CVG_071
Domain: Continuous-Variable Gaussian (CVG) — PennyLane default.gaussian / Strawberry Fields
Subdomain: multimode_networks
Description: 3-mode CV Gaussian Clements/TMS network measuring expval_X.
"""
import os
import sys
import numpy as np

ROOT_DIR = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", "..", ".."))
if ROOT_DIR not in sys.path:
    sys.path.insert(0, ROOT_DIR)

from simulator_adapter import get_backend

TEST_ID = 'CVG_071'
DOMAIN = "cv_gaussian"
SUBDOMAIN = 'multimode_networks'
N_MODES = 3
MODE = 'single'
OPS_A = [('Displacement', [0.628349, 1.661514], [0]), ('Squeezing', [0.414996, -2.628386], [0]), ('Displacement', [0.267653, 2.995329], [1]), ('Squeezing', [0.232956, 0.501783], [1]), ('Displacement', [0.39476, -0.37204], [2]), ('Squeezing', [0.059922, -2.864677], [2]), ('Beamsplitter', [0.467987, 3.108267], [0, 1]), ('TwoModeSqueezing', [0.198814, -2.683996], [0, 2]), ('Beamsplitter', [0.999832, -2.546181], [1, 2]), ('TwoModeSqueezing', [0.335184, 0.676793], [0, 2])]
OPS_B = []
MEASUREMENT = ('expval_X', 0)
EXPECTED = 0.3770175429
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
