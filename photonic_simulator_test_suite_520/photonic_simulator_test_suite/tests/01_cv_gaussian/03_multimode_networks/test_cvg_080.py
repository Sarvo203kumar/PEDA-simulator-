"""
Test ID: CVG_080
Domain: Continuous-Variable Gaussian (CVG) — PennyLane default.gaussian / Strawberry Fields
Subdomain: multimode_networks
Description: 3-mode CV Gaussian Clements/TMS network measuring purity.
"""
import os
import sys
import numpy as np

ROOT_DIR = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", "..", ".."))
if ROOT_DIR not in sys.path:
    sys.path.insert(0, ROOT_DIR)

from simulator_adapter import get_backend

TEST_ID = 'CVG_080'
DOMAIN = "cv_gaussian"
SUBDOMAIN = 'multimode_networks'
N_MODES = 3
MODE = 'single'
OPS_A = [('Displacement', [0.738664, 0.133826], [0]), ('Squeezing', [0.430601, 0.298263], [0]), ('Displacement', [0.637472, -2.967002], [1]), ('Squeezing', [0.424886, -2.529035], [1]), ('Displacement', [0.307371, 2.835874], [2]), ('Squeezing', [0.285038, -2.524287], [2]), ('Beamsplitter', [1.209784, -1.179446], [0, 1]), ('TwoModeSqueezing', [0.24193, -1.380294], [0, 2]), ('Beamsplitter', [1.193544, 0.518078], [1, 2]), ('TwoModeSqueezing', [0.267982, -0.314885], [0, 2])]
OPS_B = []
MEASUREMENT = ('purity', None)
EXPECTED = 1.0000000000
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
