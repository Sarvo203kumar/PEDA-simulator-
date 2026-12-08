"""
Stage 3 Test ID : S3_NOISE_014
Pillar          : noise_and_mixed
Domain          : dv_loqc
Scale / Tag     : noise_loqc_hom_indist=0.85
Sim Calls       : 5
Description     : HOM interference with partial photon distinguishability I=0.85; exact P(1,1) = 0.5*(1 - I^2).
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

TEST_ID = 'S3_NOISE_014'
PILLAR = 'noise_and_mixed'
DOMAIN = 'dv_loqc'
SCALE_TAG = 'noise_loqc_hom_indist=0.85'
SIM_CALLS = 5
EXPECTED = 0.1387500000
RTOL = 0.0001
ATOL = 1e-06

INDIST = 0.85
COMPS = [('BS', [1.57079633], [0, 1])]

def evaluate(backend=None, adapter_path=None):
    be = get_backend(backend, adapter_path)
    p_ind = be.run_dv_loqc(2, COMPS, [1, 1], [1, 1])
    p_dist = (be.run_dv_loqc(2, COMPS, [1, 0], [1, 0]) * be.run_dv_loqc(2, COMPS, [0, 1], [0, 1]) +
              be.run_dv_loqc(2, COMPS, [1, 0], [0, 1]) * be.run_dv_loqc(2, COMPS, [0, 1], [1, 0]))
    return float((INDIST ** 2) * p_ind + (1.0 - INDIST ** 2) * p_dist)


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
