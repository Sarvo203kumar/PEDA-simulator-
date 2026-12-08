"""
Stage 3 Test ID : S3_TRAIN_016
Pillar          : variational_training
Domain          : dv_loqc
Scale / Tag     : train_loop_loqc_hom_bunch
Sim Calls       : 22
Description     : DV LOQC 2-photon HOM bunching 10-step gradient ascent to peak P(2,0)=0.5.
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

TEST_ID = 'S3_TRAIN_016'
PILLAR = 'variational_training'
DOMAIN = 'dv_loqc'
SCALE_TAG = 'train_loop_loqc_hom_bunch'
SIM_CALLS = 22
EXPECTED = 0.4999991628
RTOL = 0.0001
ATOL = 1e-05

IN_S = [1, 1]
OUT_S = [2, 0]

def evaluate(backend=None, adapter_path=None):
    be = get_backend(backend, adapter_path)
    th = 0.8
    h = 1e-5
    mk = lambda t: [("BS", [t], [0, 1])]
    p0 = be.run_dv_loqc(2, mk(th), IN_S, OUT_S)
    for _ in range(10):
        g = (be.run_dv_loqc(2, mk(th + h), IN_S, OUT_S) - be.run_dv_loqc(2, mk(th - h), IN_S, OUT_S)) / (2.0 * h)
        th += 0.5 * g
    pf = be.run_dv_loqc(2, mk(th), IN_S, OUT_S)
    assert pf > p0 + 0.05, f"LOQC optimization did not improve: {p0} -> {pf}"
    return float(pf)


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
