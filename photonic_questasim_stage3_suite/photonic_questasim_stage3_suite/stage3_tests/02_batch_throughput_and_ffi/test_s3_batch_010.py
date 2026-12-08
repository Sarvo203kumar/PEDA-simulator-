"""
Stage 3 Test ID : S3_BATCH_010
Pillar          : batch_throughput
Domain          : cv_fock
Scale / Tag     : batch_fock_2m_hom_x30
Sim Calls       : 30
Description     : CV Fock 30-call burst sweep throughput & determinism check (batch_fock_2m_hom_x30).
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

TEST_ID = 'S3_BATCH_010'
PILLAR = 'batch_throughput'
DOMAIN = 'cv_fock'
SCALE_TAG = 'batch_fock_2m_hom_x30'
SIM_CALLS = 30
EXPECTED = 0.2500000094
RTOL = 0.0001
ATOL = 1e-06

THETAS = [0.0, 0.05236, 0.10472, 0.15708, 0.20944, 0.261799, 0.314159, 0.366519, 0.418879, 0.471239, 0.523599, 0.575959, 0.628319, 0.680678, 0.733038, 0.785398, 0.837758, 0.890118, 0.942478, 0.994838, 1.047198, 1.099557, 1.151917, 1.204277, 1.256637, 1.308997, 1.361357, 1.413717, 1.466077, 1.518436]

def evaluate(backend=None, adapter_path=None):
    be = get_backend(backend, adapter_path)
    vals = [be.run_cv_fock(2, 6, [1, 1], [("Beamsplitter", [th, 0.0], [0, 1])], ("fock_prob", [2, 0])) for th in THETAS]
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
