"""
Stage 2 Test ID : S2_EDGE_011
Pillar          : corners
Domain          : qubit
Scale / Tag     : edge_tiny_angle_1e-7
Description     : Qubit ultra-small angle (1e-7 rad) precision check.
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

TEST_ID = 'S2_EDGE_011'
PILLAR = 'corners'
DOMAIN = 'qubit'
SCALE_TAG = 'edge_tiny_angle_1e-7'
EXPECTED = 1.0000000000
RTOL = 0.0001
ATOL = 1e-06
def evaluate(backend=None, adapter_path=None):
    return float(get_backend(backend, adapter_path).run_qubit(2, [('RX', [1e-07], [0]), ('RY', [1e-07], [1]), ('CNOT', [], [0, 1])], ('expval', [('Z', 0), ('Z', 1)])))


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
