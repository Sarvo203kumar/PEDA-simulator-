"""
Test ID: CVG_088
Domain: Continuous-Variable Gaussian (CVG) — PennyLane default.gaussian / Strawberry Fields
Subdomain: multimode_networks
Description: 4-mode CV Gaussian Clements/TMS network measuring cov_XX.
"""
import os
import sys
import numpy as np

ROOT_DIR = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", "..", ".."))
if ROOT_DIR not in sys.path:
    sys.path.insert(0, ROOT_DIR)

from simulator_adapter import get_backend

TEST_ID = 'CVG_088'
DOMAIN = "cv_gaussian"
SUBDOMAIN = 'multimode_networks'
N_MODES = 4
MODE = 'single'
OPS_A = [('Displacement', [0.787904, -2.186743], [0]), ('Squeezing', [0.203506, 2.118901], [0]), ('Displacement', [0.708944, 2.157062], [1]), ('Squeezing', [0.322708, 2.958956], [1]), ('Displacement', [0.294622, -0.435733], [2]), ('Squeezing', [0.050007, -0.195644], [2]), ('Displacement', [0.797347, -1.472774], [3]), ('Squeezing', [0.118753, -0.846637], [3]), ('Beamsplitter', [0.390151, -1.064011], [0, 1]), ('Beamsplitter', [0.962817, -0.859374], [2, 3]), ('TwoModeSqueezing', [0.115019, -1.414584], [0, 3]), ('Beamsplitter', [1.250067, -2.002592], [1, 2]), ('TwoModeSqueezing', [0.33832, 1.993474], [0, 3])]
OPS_B = []
MEASUREMENT = ('cov_XX', [0, 3])
EXPECTED = -0.3495017776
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
