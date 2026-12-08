"""
Test ID: CVG_086
Domain: Continuous-Variable Gaussian (CVG) — PennyLane default.gaussian / Strawberry Fields
Subdomain: multimode_networks
Description: 4-mode CV Gaussian Clements/TMS network measuring expval_X.
"""
import os
import sys
import numpy as np

ROOT_DIR = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", "..", ".."))
if ROOT_DIR not in sys.path:
    sys.path.insert(0, ROOT_DIR)

from simulator_adapter import get_backend

TEST_ID = 'CVG_086'
DOMAIN = "cv_gaussian"
SUBDOMAIN = 'multimode_networks'
N_MODES = 4
MODE = 'single'
OPS_A = [('Displacement', [0.163864, 2.827354], [0]), ('Squeezing', [0.185023, 0.43331], [0]), ('Displacement', [0.697077, -1.40044], [1]), ('Squeezing', [0.200827, -1.160848], [1]), ('Displacement', [0.535185, -1.604124], [2]), ('Squeezing', [0.441756, -0.293139], [2]), ('Displacement', [0.332644, -2.205216], [3]), ('Squeezing', [0.217796, -0.619123], [3]), ('Beamsplitter', [1.27992, -2.495063], [0, 1]), ('Beamsplitter', [0.786178, 0.278522], [2, 3]), ('TwoModeSqueezing', [0.069937, -2.527123], [0, 3]), ('Beamsplitter', [0.334179, -1.608891], [1, 2]), ('TwoModeSqueezing', [0.185939, -0.199456], [0, 3])]
OPS_B = []
MEASUREMENT = ('expval_X', 3)
EXPECTED = -0.0607377647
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
