"""
Stage 3 Test ID : S3_NOISE_015
Pillar          : noise_and_mixed
Domain          : dv_loqc
Scale / Tag     : noise_loqc_det_eta=0.85_dark=0.001
Sim Calls       : 6
Description     : 3-mode tritter threshold detector model (efficiency eta=0.85, dark-count rate=0.001).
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

TEST_ID = 'S3_NOISE_015'
PILLAR = 'noise_and_mixed'
DOMAIN = 'dv_loqc'
SCALE_TAG = 'noise_loqc_det_eta=0.85_dark=0.001'
SIM_CALLS = 6
EXPECTED = 0.4067050000
RTOL = 0.0001
ATOL = 1e-06

COMPS = [('Unitary', [[[0.5773502692, 0.5773502692, 0.5773502692], [0.5773502692, -0.2886751346, -0.2886751346], [0.5773502692, -0.2886751346, -0.2886751346]], [[0.0, 0.0, 0.0], [0.0, 0.5, -0.5], [0.0, -0.5, 0.5]]], [0, 1, 2])]
ALL_STATES = [[0, 0, 2], [0, 1, 1], [0, 2, 0], [1, 0, 1], [1, 1, 0], [2, 0, 0]]
ETA_D = 0.85
P_DARK = 0.001

def evaluate(backend=None, adapter_path=None):
    be = get_backend(backend, adapter_path)
    p_click = 0.0
    for st in ALL_STATES:
        p = be.run_dv_loqc(3, COMPS, [1, 1, 0], st)
        p_click += p * (1.0 - (1.0 - P_DARK) * ((1.0 - ETA_D) ** st[0]))
    return float(p_click)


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
