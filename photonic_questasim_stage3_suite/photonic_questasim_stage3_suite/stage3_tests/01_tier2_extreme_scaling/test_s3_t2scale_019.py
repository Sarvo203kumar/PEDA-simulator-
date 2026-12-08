"""
Stage 3 Test ID : S3_T2SCALE_019
Pillar          : tier2_scaling
Domain          : cv_fock
Scale / Tag     : t2_fock_2m_c11
Sim Calls       : 1
Description     : Tier-2 CV Fock high-cutoff benchmark: 2 mode(s), cutoff=11 (dim=121).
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

TEST_ID = 'S3_T2SCALE_019'
PILLAR = 'tier2_scaling'
DOMAIN = 'cv_fock'
SCALE_TAG = 't2_fock_2m_c11'
SIM_CALLS = 1
EXPECTED = 0.0378275688
RTOL = 0.0001
ATOL = 1e-06

N_MODES = 2
CUTOFF = 11
INIT_FOCK = [2, 1]
OPS = [('Beamsplitter', [0.72, 0.35], [0, 1]), ('CrossKerr', [0.65], [0, 1]), ('Displacement', [0.25, -0.2], [0])]
MEAS = ('fock_prob', [2, 1])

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
