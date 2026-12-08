"""
Test ID: CVG_100
Domain: Continuous-Variable Gaussian (CVG) — PennyLane default.gaussian / Strawberry Fields
Subdomain: multimode_networks
Description: 4-mode CV Gaussian Clements/TMS network measuring purity.
"""
import os
import sys
import numpy as np

ROOT_DIR = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", "..", ".."))
if ROOT_DIR not in sys.path:
    sys.path.insert(0, ROOT_DIR)

from simulator_adapter import get_backend

TEST_ID = 'CVG_100'
DOMAIN = "cv_gaussian"
SUBDOMAIN = 'multimode_networks'
N_MODES = 4
MODE = 'single'
OPS_A = [('Displacement', [0.370598, -2.674644], [0]), ('Squeezing', [0.439812, 1.836517], [0]), ('Displacement', [0.776837, -1.779142], [1]), ('Squeezing', [0.066403, -2.513607], [1]), ('Displacement', [0.658329, 0.627281], [2]), ('Squeezing', [0.273408, 1.520803], [2]), ('Displacement', [0.24965, -0.123043], [3]), ('Squeezing', [0.286717, 3.111164], [3]), ('Beamsplitter', [0.675187, 1.659164], [0, 1]), ('Beamsplitter', [1.233163, 2.475529], [2, 3]), ('TwoModeSqueezing', [0.293358, -2.376415], [0, 3]), ('Beamsplitter', [1.188382, 2.4324], [1, 2]), ('TwoModeSqueezing', [0.101696, -0.614684], [0, 3])]
OPS_B = []
MEASUREMENT = ('purity', None)
EXPECTED = 1.0000000000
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
