"""
Test ID: CVG_095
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

TEST_ID = 'CVG_095'
DOMAIN = "cv_gaussian"
SUBDOMAIN = 'multimode_networks'
N_MODES = 4
MODE = 'single'
OPS_A = [('Displacement', [0.775241, 0.992139], [0]), ('Squeezing', [0.056522, 2.482773], [0]), ('Displacement', [0.352726, 0.08368], [1]), ('Squeezing', [0.4115, 1.080224], [1]), ('Displacement', [0.169876, 1.745113], [2]), ('Squeezing', [0.403682, 2.48591], [2]), ('Displacement', [0.723981, -1.288225], [3]), ('Squeezing', [0.236797, 1.423516], [3]), ('Beamsplitter', [1.352281, -0.323925], [0, 1]), ('Beamsplitter', [0.360977, 1.715778], [2, 3]), ('TwoModeSqueezing', [0.114154, 1.318353], [0, 3]), ('Beamsplitter', [0.861003, -0.773539], [1, 2]), ('TwoModeSqueezing', [0.1144, -0.714102], [0, 3])]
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
