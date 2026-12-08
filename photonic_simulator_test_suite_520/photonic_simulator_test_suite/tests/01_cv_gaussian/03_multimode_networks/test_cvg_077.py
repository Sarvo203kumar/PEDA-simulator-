"""
Test ID: CVG_077
Domain: Continuous-Variable Gaussian (CVG) — PennyLane default.gaussian / Strawberry Fields
Subdomain: multimode_networks
Description: 3-mode CV Gaussian Clements/TMS network measuring mean_photon.
"""
import os
import sys
import numpy as np

ROOT_DIR = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", "..", ".."))
if ROOT_DIR not in sys.path:
    sys.path.insert(0, ROOT_DIR)

from simulator_adapter import get_backend

TEST_ID = 'CVG_077'
DOMAIN = "cv_gaussian"
SUBDOMAIN = 'multimode_networks'
N_MODES = 3
MODE = 'single'
OPS_A = [('Displacement', [0.667798, -0.299815], [0]), ('Squeezing', [0.233191, 3.061467], [0]), ('Displacement', [0.498266, -0.304059], [1]), ('Squeezing', [0.149316, -0.444265], [1]), ('Displacement', [0.23319, -2.074926], [2]), ('Squeezing', [0.347276, 0.858627], [2]), ('Beamsplitter', [1.038146, 0.057227], [0, 1]), ('TwoModeSqueezing', [0.349413, 3.003742], [0, 2]), ('Beamsplitter', [0.183847, -2.377842], [1, 2]), ('TwoModeSqueezing', [0.333611, 1.349714], [0, 2])]
OPS_B = []
MEASUREMENT = ('mean_photon', 0)
EXPECTED = 1.0948972560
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
