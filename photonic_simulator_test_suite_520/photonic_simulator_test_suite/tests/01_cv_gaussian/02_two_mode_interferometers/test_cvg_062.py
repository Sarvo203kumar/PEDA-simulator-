"""
Test ID: CVG_062
Domain: Continuous-Variable Gaussian (CVG) — PennyLane default.gaussian / Strawberry Fields
Subdomain: two_mode_interferometers
Description: Two-mode CV Gaussian MZI interferometer measuring expval_P.
"""
import os
import sys
import numpy as np

ROOT_DIR = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", "..", ".."))
if ROOT_DIR not in sys.path:
    sys.path.insert(0, ROOT_DIR)

from simulator_adapter import get_backend

TEST_ID = 'CVG_062'
DOMAIN = "cv_gaussian"
SUBDOMAIN = 'two_mode_interferometers'
N_MODES = 2
MODE = 'single'
OPS_A = [('Displacement', [0.112238, 0.467888], [0]), ('Displacement', [0.50204, -2.152049], [1]), ('Squeezing', [0.449005, 1.289584], [0]), ('Beamsplitter', [1.278507, -1.427041], [0, 1]), ('Rotation', [-2.287276], [0]), ('Beamsplitter', [1.451053, 2.055819], [0, 1])]
OPS_B = []
MEASUREMENT = ('expval_P', 1)
EXPECTED = 0.8695996713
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
