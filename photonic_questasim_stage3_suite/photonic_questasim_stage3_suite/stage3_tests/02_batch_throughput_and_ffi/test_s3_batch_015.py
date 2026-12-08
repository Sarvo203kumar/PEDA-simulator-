"""
Stage 3 Test ID : S3_BATCH_015
Pillar          : batch_throughput
Domain          : dv_loqc
Scale / Tag     : batch_loqc_clements4m_x80
Sim Calls       : 80
Description     : DV LOQC 80-call burst throughput & sweep determinism check (batch_loqc_clements4m_x80).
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

TEST_ID = 'S3_BATCH_015'
PILLAR = 'batch_throughput'
DOMAIN = 'dv_loqc'
SCALE_TAG = 'batch_loqc_clements4m_x80'
SIM_CALLS = 80
EXPECTED = 0.0544193914
RTOL = 0.0001
ATOL = 1e-06

THETAS = [0.0, 0.03927, 0.07854, 0.11781, 0.15708, 0.19635, 0.235619, 0.274889, 0.314159, 0.353429, 0.392699, 0.431969, 0.471239, 0.510509, 0.549779, 0.589049, 0.628319, 0.667588, 0.706858, 0.746128, 0.785398, 0.824668, 0.863938, 0.903208, 0.942478, 0.981748, 1.021018, 1.060288, 1.099557, 1.138827, 1.178097, 1.217367, 1.256637, 1.295907, 1.335177, 1.374447, 1.413717, 1.452987, 1.492257, 1.531526, 1.570796, 1.610066, 1.649336, 1.688606, 1.727876, 1.767146, 1.806416, 1.845686, 1.884956, 1.924226, 1.963495, 2.002765, 2.042035, 2.081305, 2.120575, 2.159845, 2.199115, 2.238385, 2.277655, 2.316925, 2.356194, 2.395464, 2.434734, 2.474004, 2.513274, 2.552544, 2.591814, 2.631084, 2.670354, 2.709624, 2.748894, 2.788163, 2.827433, 2.866703, 2.905973, 2.945243, 2.984513, 3.023783, 3.063053, 3.102323]

def evaluate(backend=None, adapter_path=None):
    be = get_backend(backend, adapter_path)
    vals = [be.run_dv_loqc(4, [("MZI", [th, 0.3], [0, 1]), ("MZI", [0.8, -0.4], [2, 3]), ("MZI", [1.1, th * 0.5], [1, 2])], [1, 0, 1, 0], [1, 1, 0, 0]) for th in THETAS]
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
