"""
Test ID: CVG_087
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

TEST_ID = 'CVG_087'
DOMAIN = "cv_gaussian"
SUBDOMAIN = 'multimode_networks'
N_MODES = 4
MODE = 'single'
OPS_A = [('Displacement', [0.738057, -2.865227], [0]), ('Squeezing', [0.218017, -0.948841], [0]), ('Displacement', [0.210151, 1.058995], [1]), ('Squeezing', [0.27884, -3.052329], [1]), ('Displacement', [0.399601, -1.477324], [2]), ('Squeezing', [0.403199, -3.106522], [2]), ('Displacement', [0.279102, 2.479681], [3]), ('Squeezing', [0.330868, 1.320438], [3]), ('Beamsplitter', [1.187069, 2.927362], [0, 1]), ('Beamsplitter', [0.637236, -2.266938], [2, 3]), ('TwoModeSqueezing', [0.267106, -0.863767], [0, 3]), ('Beamsplitter', [0.579989, 0.851073], [1, 2]), ('TwoModeSqueezing', [0.309815, -0.009937], [0, 3])]
OPS_B = []
MEASUREMENT = ('mean_photon', 0)
EXPECTED = 0.9207301372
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
