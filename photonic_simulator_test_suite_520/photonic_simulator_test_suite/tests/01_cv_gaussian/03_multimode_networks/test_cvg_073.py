"""
Test ID: CVG_073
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

TEST_ID = 'CVG_073'
DOMAIN = "cv_gaussian"
SUBDOMAIN = 'multimode_networks'
N_MODES = 3
MODE = 'single'
OPS_A = [('Displacement', [0.47065, -0.027723], [0]), ('Squeezing', [0.442723, 1.160392], [0]), ('Displacement', [0.707618, -2.724547], [1]), ('Squeezing', [0.399137, -1.329451], [1]), ('Displacement', [0.109203, -2.763963], [2]), ('Squeezing', [0.306828, 2.463077], [2]), ('Beamsplitter', [0.281503, -2.865129], [0, 1]), ('TwoModeSqueezing', [0.191669, 1.110812], [0, 2]), ('Beamsplitter', [0.488759, -0.086205], [1, 2]), ('TwoModeSqueezing', [0.231245, -1.605094], [0, 2])]
OPS_B = []
MEASUREMENT = ('cov_XX', [0, 2])
EXPECTED = 0.2231576441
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
