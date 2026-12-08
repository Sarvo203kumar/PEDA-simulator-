"""
Test ID: CVG_097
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

TEST_ID = 'CVG_097'
DOMAIN = "cv_gaussian"
SUBDOMAIN = 'multimode_networks'
N_MODES = 4
MODE = 'single'
OPS_A = [('Displacement', [0.482026, 1.108046], [0]), ('Squeezing', [0.244973, 1.725905], [0]), ('Displacement', [0.535026, 2.292631], [1]), ('Squeezing', [0.210242, -1.278998], [1]), ('Displacement', [0.54387, -1.403305], [2]), ('Squeezing', [0.319431, -2.05372], [2]), ('Displacement', [0.433722, 1.046338], [3]), ('Squeezing', [0.058437, -2.815089], [3]), ('Beamsplitter', [0.12395, 0.049844], [0, 1]), ('Beamsplitter', [0.527356, 1.271062], [2, 3]), ('TwoModeSqueezing', [0.162178, -0.930281], [0, 3]), ('Beamsplitter', [1.054893, -2.094999], [1, 2]), ('TwoModeSqueezing', [0.063524, -3.094222], [0, 3])]
OPS_B = []
MEASUREMENT = ('mean_photon', 2)
EXPECTED = 0.1079107385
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
