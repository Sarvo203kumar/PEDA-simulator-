"""
Test ID: CVG_078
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

TEST_ID = 'CVG_078'
DOMAIN = "cv_gaussian"
SUBDOMAIN = 'multimode_networks'
N_MODES = 3
MODE = 'single'
OPS_A = [('Displacement', [0.134058, 2.223948], [0]), ('Squeezing', [0.243726, 0.105664], [0]), ('Displacement', [0.460338, -1.527628], [1]), ('Squeezing', [0.286973, 2.702313], [1]), ('Displacement', [0.265207, 2.572034], [2]), ('Squeezing', [0.101126, 1.612274], [2]), ('Beamsplitter', [1.089526, 1.834992], [0, 1]), ('TwoModeSqueezing', [0.214316, 0.605314], [0, 2]), ('Beamsplitter', [0.871089, -0.086671], [1, 2]), ('TwoModeSqueezing', [0.164248, -2.503746], [0, 2])]
OPS_B = []
MEASUREMENT = ('cov_XX', [0, 2])
EXPECTED = -0.0822084146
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
