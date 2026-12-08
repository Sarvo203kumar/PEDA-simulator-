"""
Test ID: CVG_082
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

TEST_ID = 'CVG_082'
DOMAIN = "cv_gaussian"
SUBDOMAIN = 'multimode_networks'
N_MODES = 3
MODE = 'single'
OPS_A = [('Displacement', [0.224596, -2.749293], [0]), ('Squeezing', [0.323143, -2.581419], [0]), ('Displacement', [0.70853, -2.044536], [1]), ('Squeezing', [0.078082, -2.634034], [1]), ('Displacement', [0.750375, 2.872239], [2]), ('Squeezing', [0.05466, 1.472564], [2]), ('Beamsplitter', [1.430064, 2.346458], [0, 1]), ('TwoModeSqueezing', [0.05473, 0.964341], [0, 2]), ('Beamsplitter', [0.540921, -0.621962], [1, 2]), ('TwoModeSqueezing', [0.263238, 0.847979], [0, 2])]
OPS_B = []
MEASUREMENT = ('mean_photon', 2)
EXPECTED = 0.7178300224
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
