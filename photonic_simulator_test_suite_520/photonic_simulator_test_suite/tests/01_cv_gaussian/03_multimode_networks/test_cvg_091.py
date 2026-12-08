"""
Test ID: CVG_091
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

TEST_ID = 'CVG_091'
DOMAIN = "cv_gaussian"
SUBDOMAIN = 'multimode_networks'
N_MODES = 4
MODE = 'single'
OPS_A = [('Displacement', [0.640991, 0.520397], [0]), ('Squeezing', [0.101275, 2.812805], [0]), ('Displacement', [0.547574, 2.981191], [1]), ('Squeezing', [0.413992, 2.041703], [1]), ('Displacement', [0.610758, 2.269233], [2]), ('Squeezing', [0.262048, -3.053417], [2]), ('Displacement', [0.743224, 1.014365], [3]), ('Squeezing', [0.227504, 0.793232], [3]), ('Beamsplitter', [0.632014, -3.022529], [0, 1]), ('Beamsplitter', [0.670962, -0.392563], [2, 3]), ('TwoModeSqueezing', [0.096022, -2.731859], [0, 3]), ('Beamsplitter', [1.080865, -1.770952], [1, 2]), ('TwoModeSqueezing', [0.261218, -1.647953], [0, 3])]
OPS_B = []
MEASUREMENT = ('expval_X', 0)
EXPECTED = 1.5521819645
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
