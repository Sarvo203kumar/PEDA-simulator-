"""
Stage 3 Test ID : S3_TRAIN_006
Pillar          : variational_training
Domain          : dv_loqc
Scale / Tag     : gradvec_loqc_6m_24p
Sim Calls       : 48
Description     : 6-mode photonic Clements mesh full 24-parameter phase gradient vector L2 norm.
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

TEST_ID = 'S3_TRAIN_006'
PILLAR = 'variational_training'
DOMAIN = 'dv_loqc'
SCALE_TAG = 'gradvec_loqc_6m_24p'
SIM_CALLS = 48
EXPECTED = 0.1297216274
RTOL = 0.0001
ATOL = 1e-05

N_MODES = 6
PAIRS = [(0, 1), (1, 2), (2, 3), (3, 4), (4, 5), (0, 1), (1, 2), (2, 3), (3, 4), (4, 5), (0, 1), (1, 2)]
THETA = [2.2045, 0.4909, 1.1405, 1.0133, 1.718, 1.8691, 0.941, 2.6166, 0.416, 2.7155, 1.8971, 1.7309, 2.6351, 2.1506, 1.5938, 2.6605, 1.7525, 2.1305, 1.7703, 0.6737, 2.037, 2.541, 1.372, 1.7323]
IN_S = [1, 0, 1, 0, 0, 0]
OUT_S = [1, 1, 0, 0, 0, 0]

def build_comps(th):
    return [("MZI", [th[2*j], th[2*j+1]], [PAIRS[j][0], PAIRS[j][1]]) for j in range(len(PAIRS))]

def evaluate(backend=None, adapter_path=None):
    be = get_backend(backend, adapter_path)
    h = 1e-5
    grads = []
    for j in range(len(THETA)):
        tp = list(THETA); tp[j] += h
        tm = list(THETA); tm[j] -= h
        grads.append((be.run_dv_loqc(N_MODES, build_comps(tp), IN_S, OUT_S) - be.run_dv_loqc(N_MODES, build_comps(tm), IN_S, OUT_S)) / (2.0 * h))
    return float(np.linalg.norm(grads))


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
