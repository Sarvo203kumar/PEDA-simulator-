"""
Test ID: CVG_089
Domain: Continuous-Variable Gaussian (CVG) — PennyLane default.gaussian / Strawberry Fields
Subdomain: multimode_networks
Description: 4-mode CV Gaussian Clements/TMS network measuring var_P.
"""
import os
import sys
import numpy as np

ROOT_DIR = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", "..", ".."))
if ROOT_DIR not in sys.path:
    sys.path.insert(0, ROOT_DIR)

from simulator_adapter import get_backend

TEST_ID = 'CVG_089'
DOMAIN = "cv_gaussian"
SUBDOMAIN = 'multimode_networks'
N_MODES = 4
MODE = 'single'
OPS_A = [('Displacement', [0.108274, -1.797215], [0]), ('Squeezing', [0.086745, 2.026647], [0]), ('Displacement', [0.692058, 2.73208], [1]), ('Squeezing', [0.297416, -0.783344], [1]), ('Displacement', [0.547608, 2.393386], [2]), ('Squeezing', [0.289166, -0.721408], [2]), ('Displacement', [0.586178, 0.669247], [3]), ('Squeezing', [0.238938, 2.527785], [3]), ('Beamsplitter', [1.147397, -0.725903], [0, 1]), ('Beamsplitter', [1.292046, 2.596849], [2, 3]), ('TwoModeSqueezing', [0.0882, 0.865481], [0, 3]), ('Beamsplitter', [0.533858, 2.753699], [1, 2]), ('TwoModeSqueezing', [0.347689, 1.397907], [0, 3])]
OPS_B = []
MEASUREMENT = ('var_P', 2)
EXPECTED = 1.1821839483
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
