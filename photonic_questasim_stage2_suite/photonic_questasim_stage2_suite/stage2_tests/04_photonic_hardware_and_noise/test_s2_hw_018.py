"""
Stage 2 Test ID : S2_HW_018
Pillar          : hardware
Domain          : dv_loqc
Scale / Tag     : hw_ralph_cnot_phase_err_0.05
Description     : Ralph 6-mode LOQC CNOT gate fidelity under 0.05 rad arm phase mismatch.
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

TEST_ID = 'S2_HW_018'
PILLAR = 'hardware'
DOMAIN = 'dv_loqc'
SCALE_TAG = 'hw_ralph_cnot_phase_err_0.05'
EXPECTED = 0.1110416817
RTOL = 0.0001
ATOL = 1e-06

N_MODES = 6
COMPONENTS = [('BS_H', [1.57079633], [3, 4]), ('BS_H', [1.91063324], [0, 1]), ('BS_H', [1.91063324], [2, 3]), ('BS_H', [1.91063324], [4, 5]), ('PS', [3.19159265], [4]), ('BS_H', [1.57079633], [3, 4])]

def evaluate(backend=None, adapter_path=None):
    be = get_backend(backend, adapter_path)
    return float(be.run_dv_loqc(N_MODES, COMPONENTS, [0, 0, 1, 1, 0, 0], [0, 0, 1, 0, 1, 0]))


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
