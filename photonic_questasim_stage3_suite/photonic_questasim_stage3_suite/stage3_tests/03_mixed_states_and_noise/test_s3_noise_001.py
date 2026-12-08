"""
Stage 3 Test ID : S3_NOISE_001
Pillar          : noise_and_mixed
Domain          : qubit
Scale / Tag     : noise_qubit_ampdamp_g=0.2
Sim Calls       : 1
Description     : Qubit Amplitude Damping (T1 decay, gamma=0.2) via exact Stinespring dilation; analytic <Z>=0.018238.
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

TEST_ID = 'S3_NOISE_001'
PILLAR = 'noise_and_mixed'
DOMAIN = 'qubit'
SCALE_TAG = 'noise_qubit_ampdamp_g=0.2'
SIM_CALLS = 1
EXPECTED = 0.0182383252
RTOL = 0.0001
ATOL = 1e-06

OPS = [('RY', [1.8], [0]), ('CRY', [0.92729522], [0, 1]), ('CNOT', [], [1, 0])]

def evaluate(backend=None, adapter_path=None):
    return float(get_backend(backend, adapter_path).run_qubit(2, OPS, ("expval", [("Z", 0)])))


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
