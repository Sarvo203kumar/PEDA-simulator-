"""
Stage 2 Test ID : S2_SCALE_009
Pillar          : scaling
Domain          : cv_gaussian
Scale / Tag     : scale_cvg_8m
Description     : 8-mode photonic Gaussian Clements mesh scaling benchmark (31 optical ops, 16x16 covariance).
"""
import math
import os
import sys
import time
import numpy as np

ROOT_DIR = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", ".."))
if ROOT_DIR not in sys.path:
    sys.path.insert(0, ROOT_DIR)

from stage2_adapter_loader import get_backend

TEST_ID = 'S2_SCALE_009'
PILLAR = 'scaling'
DOMAIN = 'cv_gaussian'
SCALE_TAG = 'scale_cvg_8m'
EXPECTED = 0.1946370017
RTOL = 0.0001
ATOL = 1e-06

N_MODES = 8
OPS = [('Displacement', [0.3324, 1.3837], [0]), ('Squeezing', [0.1965, 2.8954], [0]), ('Displacement', [0.2042, -1.902], [1]), ('Squeezing', [0.0646, 1.7064], [1]), ('Displacement', [0.2878, 1.1871], [2]), ('Squeezing', [0.1758, -0.7089], [2]), ('Displacement', [0.1587, -0.4172], [3]), ('Squeezing', [0.0707, -2.3575], [3]), ('Displacement', [0.452, 1.2764], [4]), ('Squeezing', [0.0928, -1.4742], [4]), ('Displacement', [0.4432, -0.2578], [5]), ('Squeezing', [0.1187, -1.3824], [5]), ('Displacement', [0.2747, -3.136], [6]), ('Squeezing', [0.0873, -1.4591], [6]), ('Displacement', [0.361, 1.9946], [7]), ('Squeezing', [0.0603, 1.0886], [7]), ('Beamsplitter', [1.0639, 2.1051], [0, 1]), ('Beamsplitter', [0.6532, 3.038], [2, 3]), ('Beamsplitter', [0.407, 1.8911], [4, 5]), ('Beamsplitter', [0.4359, -2.8493], [6, 7]), ('Beamsplitter', [0.1212, -1.5989], [1, 2]), ('Beamsplitter', [0.3935, 1.3741], [3, 4]), ('Beamsplitter', [0.2783, 0.6919], [5, 6]), ('Beamsplitter', [1.1148, -1.1807], [0, 1]), ('Beamsplitter', [0.5127, -1.7291], [2, 3]), ('Beamsplitter', [0.3654, -1.4863], [4, 5]), ('Beamsplitter', [0.3979, 2.9775], [6, 7]), ('Beamsplitter', [1.2497, -2.5027], [1, 2]), ('Beamsplitter', [1.0894, 2.0797], [3, 4]), ('Beamsplitter', [0.6014, 2.9426], [5, 6]), ('TwoModeSqueezing', [0.25, 0.4], [0, 7])]
MEAS = ('mean_photon', 7)

def evaluate(backend=None, adapter_path=None):
    be = get_backend(backend, adapter_path)
    return float(be.run_cv_gaussian(N_MODES, OPS, MEAS))


def test_case(backend=None, adapter_path=None):
    actual = evaluate(backend=backend, adapter_path=adapter_path)
    assert np.isfinite(actual), f"{TEST_ID}: non-finite output {actual}"
    assert np.isclose(actual, EXPECTED, rtol=RTOL, atol=ATOL), (
        f"{TEST_ID} failed: actual={actual:.10f}, expected={EXPECTED:.10f}, err={abs(actual-EXPECTED):.3e}"
    )


if __name__ == "__main__":
    be_name = sys.argv[1] if len(sys.argv) > 1 else None
    t_s = time.perf_counter()
    actual = evaluate(backend=be_name)
    dt_ms = (time.perf_counter() - t_s) * 1000.0
    ok = bool(np.isfinite(actual) and np.isclose(actual, EXPECTED, rtol=RTOL, atol=ATOL))
    print(f"[{'PASS' if ok else 'FAIL'}] {TEST_ID} ({SCALE_TAG}) | actual={actual:.8f} | expected={EXPECTED:.8f} | {dt_ms:.2f} ms")
    sys.exit(0 if ok else 1)
