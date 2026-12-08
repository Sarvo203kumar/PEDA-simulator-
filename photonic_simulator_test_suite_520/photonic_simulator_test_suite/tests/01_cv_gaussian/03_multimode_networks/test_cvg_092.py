"""
Test ID: CVG_092
Domain: Continuous-Variable Gaussian (CVG) — PennyLane default.gaussian / Strawberry Fields
Subdomain: multimode_networks
Description: 4-mode CV Gaussian Clements/TMS network measuring mean_photon.
"""
import os
import sys
import numpy as np

ROOT_DIR = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", "..", ".."))
if ROOT_DIR not in sys.path:
    sys.path.insert(0, ROOT_DIR)

from simulator_adapter import get_backend

TEST_ID = 'CVG_092'
DOMAIN = "cv_gaussian"
SUBDOMAIN = 'multimode_networks'
N_MODES = 4
MODE = 'single'
OPS_A = [('Displacement', [0.35447, 2.437682], [0]), ('Squeezing', [0.215974, 2.98697], [0]), ('Displacement', [0.507194, -2.750905], [1]), ('Squeezing', [0.189189, -3.096857], [1]), ('Displacement', [0.709277, -1.890428], [2]), ('Squeezing', [0.434055, 2.467006], [2]), ('Displacement', [0.689784, -2.369082], [3]), ('Squeezing', [0.138114, -2.104583], [3]), ('Beamsplitter', [1.361376, 2.931673], [0, 1]), ('Beamsplitter', [1.150894, -1.41983], [2, 3]), ('TwoModeSqueezing', [0.230295, -1.822579], [0, 3]), ('Beamsplitter', [1.437867, 1.855902], [1, 2]), ('TwoModeSqueezing', [0.287926, -1.787047], [0, 3])]
OPS_B = []
MEASUREMENT = ('mean_photon', 1)
EXPECTED = 0.4821551415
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
