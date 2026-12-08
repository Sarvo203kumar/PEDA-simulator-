"""
Test ID: CVG_094
Domain: Continuous-Variable Gaussian (CVG) — PennyLane default.gaussian / Strawberry Fields
Subdomain: multimode_networks
Description: 4-mode CV Gaussian Clements/TMS network measuring var_P.
"""
import os
import sys
import numpy as np

ROOT_DIR = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", "..", ".."))
if ROOT_DIR not in sys.path:
    sys.path.insert(0, ROOT_DIR)

from simulator_adapter import get_backend

TEST_ID = 'CVG_094'
DOMAIN = "cv_gaussian"
SUBDOMAIN = 'multimode_networks'
N_MODES = 4
MODE = 'single'
OPS_A = [('Displacement', [0.778233, -2.401915], [0]), ('Squeezing', [0.435504, -0.38491], [0]), ('Displacement', [0.244603, 0.250683], [1]), ('Squeezing', [0.416512, 1.293481], [1]), ('Displacement', [0.759908, 0.056938], [2]), ('Squeezing', [0.165762, -0.54005], [2]), ('Displacement', [0.409992, 0.51608], [3]), ('Squeezing', [0.398852, 2.203296], [3]), ('Beamsplitter', [0.728509, -2.809385], [0, 1]), ('Beamsplitter', [0.682697, 2.25587], [2, 3]), ('TwoModeSqueezing', [0.155514, -2.750253], [0, 3]), ('Beamsplitter', [0.542754, 2.405298], [1, 2]), ('TwoModeSqueezing', [0.117819, -1.875379], [0, 3])]
OPS_B = []
MEASUREMENT = ('var_P', 3)
EXPECTED = 1.0974355326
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
