"""
Stage 2 Test ID : S2_EDGE_004
Pillar          : corners
Domain          : cv_gaussian
Scale / Tag     : edge_extreme_sq_r=3.5
Description     : Extreme CV squeezing round-trip precision stress test (r=3.5, variance dynamic range ~e^7).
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

TEST_ID = 'S2_EDGE_004'
PILLAR = 'corners'
DOMAIN = 'cv_gaussian'
SCALE_TAG = 'edge_extreme_sq_r=3.5'
EXPECTED = -0.0000000002
RTOL = 0.0001
ATOL = 1e-05

N_MODES = 2
OPS = [('Squeezing', [3.5, 0.3], [0]), ('TwoModeSqueezing', [1.75, -0.4], [0, 1]), ('Beamsplitter', [0.7, 0.5], [0, 1]), ('Beamsplitter', [-0.7, 0.5], [0, 1]), ('TwoModeSqueezing', [-1.75, -0.4], [0, 1]), ('Squeezing', [-3.5, 0.3], [0])]
MEAS = ('mean_photon', 0)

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
