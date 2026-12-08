"""
Test ID: CVG_093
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

TEST_ID = 'CVG_093'
DOMAIN = "cv_gaussian"
SUBDOMAIN = 'multimode_networks'
N_MODES = 4
MODE = 'single'
OPS_A = [('Displacement', [0.53561, 2.877608], [0]), ('Squeezing', [0.171778, -1.29343], [0]), ('Displacement', [0.222467, -0.537706], [1]), ('Squeezing', [0.153467, -2.170516], [1]), ('Displacement', [0.300856, 0.277023], [2]), ('Squeezing', [0.214021, -1.364431], [2]), ('Displacement', [0.2008, -0.377125], [3]), ('Squeezing', [0.079699, -0.251747], [3]), ('Beamsplitter', [0.265359, 1.811819], [0, 1]), ('Beamsplitter', [0.935324, 0.131082], [2, 3]), ('TwoModeSqueezing', [0.066709, -2.796461], [0, 3]), ('Beamsplitter', [0.920879, 0.639225], [1, 2]), ('TwoModeSqueezing', [0.198864, -2.591492], [0, 3])]
OPS_B = []
MEASUREMENT = ('cov_XX', [0, 3])
EXPECTED = -0.5622323092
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
