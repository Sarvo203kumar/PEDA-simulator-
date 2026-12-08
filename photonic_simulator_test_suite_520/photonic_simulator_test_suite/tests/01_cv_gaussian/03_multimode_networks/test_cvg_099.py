"""
Test ID: CVG_099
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

TEST_ID = 'CVG_099'
DOMAIN = "cv_gaussian"
SUBDOMAIN = 'multimode_networks'
N_MODES = 4
MODE = 'single'
OPS_A = [('Displacement', [0.737587, 0.130434], [0]), ('Squeezing', [0.422087, 2.868413], [0]), ('Displacement', [0.402438, -1.682486], [1]), ('Squeezing', [0.386479, 1.73929], [1]), ('Displacement', [0.508396, -0.171047], [2]), ('Squeezing', [0.289522, -2.366497], [2]), ('Displacement', [0.533579, -2.29286], [3]), ('Squeezing', [0.10526, 0.021035], [3]), ('Beamsplitter', [1.073455, 0.002046], [0, 1]), ('Beamsplitter', [0.700176, 0.321273], [2, 3]), ('TwoModeSqueezing', [0.146325, -0.796357], [0, 3]), ('Beamsplitter', [0.773277, -0.898556], [1, 2]), ('TwoModeSqueezing', [0.100555, -0.946227], [0, 3])]
OPS_B = []
MEASUREMENT = ('var_P', 0)
EXPECTED = 1.1433319080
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
