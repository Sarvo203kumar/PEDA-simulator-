"""
Test ID: CVG_098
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

TEST_ID = 'CVG_098'
DOMAIN = "cv_gaussian"
SUBDOMAIN = 'multimode_networks'
N_MODES = 4
MODE = 'single'
OPS_A = [('Displacement', [0.548534, -0.975966], [0]), ('Squeezing', [0.369695, 1.394453], [0]), ('Displacement', [0.399458, 1.808747], [1]), ('Squeezing', [0.053366, -1.848777], [1]), ('Displacement', [0.105272, -3.026638], [2]), ('Squeezing', [0.404243, 1.343065], [2]), ('Displacement', [0.559797, 0.476631], [3]), ('Squeezing', [0.1835, 2.346723], [3]), ('Beamsplitter', [0.240342, -0.422407], [0, 1]), ('Beamsplitter', [0.196228, 2.614391], [2, 3]), ('TwoModeSqueezing', [0.090815, -1.691221], [0, 3]), ('Beamsplitter', [0.235148, -1.318525], [1, 2]), ('TwoModeSqueezing', [0.136166, -0.215814], [0, 3])]
OPS_B = []
MEASUREMENT = ('cov_XX', [0, 3])
EXPECTED = 0.4423225395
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
