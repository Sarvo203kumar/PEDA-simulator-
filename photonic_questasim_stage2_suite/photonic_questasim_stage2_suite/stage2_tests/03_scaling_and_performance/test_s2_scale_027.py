"""
Stage 2 Test ID : S2_SCALE_027
Pillar          : scaling
Domain          : cv_fock
Scale / Tag     : scale_fock_1m_c32
Description     : CV Fock Hilbert-space scaling benchmark: 1 mode(s), cutoff=32 (dim=32).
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

TEST_ID = 'S2_SCALE_027'
PILLAR = 'scaling'
DOMAIN = 'cv_fock'
SCALE_TAG = 'scale_fock_1m_c32'
EXPECTED = 0.0346365790
RTOL = 0.0001
ATOL = 1e-06

N_MODES = 1
CUTOFF = 32
INIT_FOCK = [0]
OPS = [('Squeezing', [0.55, 0.2], [0]), ('Displacement', [0.8, 0.4], [0]), ('Kerr', [0.5], [0])]
MEAS = ('fock_prob', [4])

def evaluate(backend=None, adapter_path=None):
    be = get_backend(backend, adapter_path)
    return float(be.run_cv_fock(N_MODES, CUTOFF, INIT_FOCK, OPS, MEAS))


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
