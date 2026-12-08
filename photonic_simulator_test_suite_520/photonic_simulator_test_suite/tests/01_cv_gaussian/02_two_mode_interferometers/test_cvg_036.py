"""
Test ID: CVG_036
Domain: Continuous-Variable Gaussian (CVG) — PennyLane default.gaussian / Strawberry Fields
Subdomain: two_mode_interferometers
Description: Two-mode CV Gaussian MZI interferometer measuring expval_X.
"""
import os
import sys
import numpy as np

ROOT_DIR = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", "..", ".."))
if ROOT_DIR not in sys.path:
    sys.path.insert(0, ROOT_DIR)

from simulator_adapter import get_backend

TEST_ID = 'CVG_036'
DOMAIN = "cv_gaussian"
SUBDOMAIN = 'two_mode_interferometers'
N_MODES = 2
MODE = 'single'
OPS_A = [('Displacement', [0.257725, -0.977188], [0]), ('Displacement', [0.57255, 0.100262], [1]), ('Squeezing', [0.279526, 0.337406], [0]), ('Beamsplitter', [0.412552, -1.456128], [0, 1]), ('Rotation', [-2.204504], [0]), ('Beamsplitter', [1.42906, 1.328208], [0, 1])]
OPS_B = []
MEASUREMENT = ('expval_X', 0)
EXPECTED = 0.0233302570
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
