"""
Test ID: CVG_096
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

TEST_ID = 'CVG_096'
DOMAIN = "cv_gaussian"
SUBDOMAIN = 'multimode_networks'
N_MODES = 4
MODE = 'single'
OPS_A = [('Displacement', [0.661739, 1.81338], [0]), ('Squeezing', [0.07447, 0.400999], [0]), ('Displacement', [0.417766, 1.73615], [1]), ('Squeezing', [0.274109, -0.944527], [1]), ('Displacement', [0.274209, 1.834234], [2]), ('Squeezing', [0.367293, 2.224003], [2]), ('Displacement', [0.683568, 2.234978], [3]), ('Squeezing', [0.413227, -2.048127], [3]), ('Beamsplitter', [1.170536, -0.55708], [0, 1]), ('Beamsplitter', [0.939238, -1.541889], [2, 3]), ('TwoModeSqueezing', [0.208852, 0.074436], [0, 3]), ('Beamsplitter', [1.075747, -2.437951], [1, 2]), ('TwoModeSqueezing', [0.121775, 0.408376], [0, 3])]
OPS_B = []
MEASUREMENT = ('expval_X', 1)
EXPECTED = 0.7378771548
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
