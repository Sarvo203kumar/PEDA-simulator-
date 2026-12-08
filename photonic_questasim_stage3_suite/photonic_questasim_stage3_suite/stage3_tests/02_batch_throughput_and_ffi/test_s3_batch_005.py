"""
Stage 3 Test ID : S3_BATCH_005
Pillar          : batch_throughput
Domain          : cv_gaussian
Scale / Tag     : batch_cvg_8m_x100
Sim Calls       : 100
Description     : CV Gaussian 100-call burst throughput & zero-leakage determinism check (batch_cvg_8m_x100).
"""
import math
import os
import sys
import time
import numpy as np

ROOT_DIR = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", ".."))
if ROOT_DIR not in sys.path:
    sys.path.insert(0, ROOT_DIR)

from stage3_adapter_loader import get_backend

TEST_ID = 'S3_BATCH_005'
PILLAR = 'batch_throughput'
DOMAIN = 'cv_gaussian'
SCALE_TAG = 'batch_cvg_8m_x100'
SIM_CALLS = 100
EXPECTED = 0.0464850649
RTOL = 0.0001
ATOL = 1e-06

OPS = [('Displacement', [0.4, 0.2], [0]), ('Displacement', [0.4, 0.2], [1]), ('Displacement', [0.4, 0.2], [2]), ('Displacement', [0.4, 0.2], [3]), ('Displacement', [0.4, 0.2], [4]), ('Displacement', [0.4, 0.2], [5]), ('Displacement', [0.4, 0.2], [6]), ('Displacement', [0.4, 0.2], [7]), ('Beamsplitter', [0.6, 0.3], [0, 1]), ('Beamsplitter', [0.6, 0.3], [1, 2]), ('Beamsplitter', [0.6, 0.3], [2, 3]), ('Beamsplitter', [0.6, 0.3], [3, 4]), ('Beamsplitter', [0.6, 0.3], [4, 5]), ('Beamsplitter', [0.6, 0.3], [5, 6]), ('Beamsplitter', [0.6, 0.3], [6, 7])]

def evaluate(backend=None, adapter_path=None):
    be = get_backend(backend, adapter_path)
    vals = [be.run_cv_gaussian(8, OPS, ("mean_photon", 7)) for _ in range(100)]
    assert max(vals) - min(vals) < 1e-12, "Non-deterministic drift across repeated 8-mode CVG burst!"
    return float(sum(vals) / len(vals))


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
