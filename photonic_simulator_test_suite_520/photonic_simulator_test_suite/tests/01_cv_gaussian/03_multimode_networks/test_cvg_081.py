"""
Test ID: CVG_081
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

TEST_ID = 'CVG_081'
DOMAIN = "cv_gaussian"
SUBDOMAIN = 'multimode_networks'
N_MODES = 3
MODE = 'single'
OPS_A = [('Displacement', [0.368283, 2.914231], [0]), ('Squeezing', [0.090019, -1.762608], [0]), ('Displacement', [0.560876, 0.704871], [1]), ('Squeezing', [0.099198, -1.409543], [1]), ('Displacement', [0.287053, 2.980296], [2]), ('Squeezing', [0.325144, 1.349469], [2]), ('Beamsplitter', [1.336238, 1.150358], [0, 1]), ('TwoModeSqueezing', [0.183244, 1.418174], [0, 2]), ('Beamsplitter', [1.198916, 1.839686], [1, 2]), ('TwoModeSqueezing', [0.178915, -2.723899], [0, 2])]
OPS_B = []
MEASUREMENT = ('expval_X', 1)
EXPECTED = 0.1023296086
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
