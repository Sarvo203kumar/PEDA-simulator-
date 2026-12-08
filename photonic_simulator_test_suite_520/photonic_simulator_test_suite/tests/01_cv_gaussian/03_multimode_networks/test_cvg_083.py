"""
Test ID: CVG_083
Domain: Continuous-Variable Gaussian (CVG) — PennyLane default.gaussian / Strawberry Fields
Subdomain: multimode_networks
Description: 3-mode CV Gaussian Clements/TMS network measuring cov_XX.
"""
import os
import sys
import numpy as np

ROOT_DIR = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", "..", ".."))
if ROOT_DIR not in sys.path:
    sys.path.insert(0, ROOT_DIR)

from simulator_adapter import get_backend

TEST_ID = 'CVG_083'
DOMAIN = "cv_gaussian"
SUBDOMAIN = 'multimode_networks'
N_MODES = 3
MODE = 'single'
OPS_A = [('Displacement', [0.656679, 1.611716], [0]), ('Squeezing', [0.219223, -0.061201], [0]), ('Displacement', [0.442105, -3.024329], [1]), ('Squeezing', [0.136736, 1.922181], [1]), ('Displacement', [0.472047, -0.348053], [2]), ('Squeezing', [0.172459, -0.939298], [2]), ('Beamsplitter', [1.368743, -0.437069], [0, 1]), ('TwoModeSqueezing', [0.099, -0.445046], [0, 2]), ('Beamsplitter', [0.503121, 2.368282], [1, 2]), ('TwoModeSqueezing', [0.139666, -0.579453], [0, 2])]
OPS_B = []
MEASUREMENT = ('cov_XX', [0, 2])
EXPECTED = 0.4047369599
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
