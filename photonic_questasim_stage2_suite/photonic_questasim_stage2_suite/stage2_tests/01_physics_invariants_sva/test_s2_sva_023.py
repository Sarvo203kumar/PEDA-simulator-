"""
Stage 2 Test ID : S2_SVA_023
Pillar          : invariants
Domain          : qubit
Scale / Tag     : qubit_prob_sum1_5q
Description     : 5-qubit exhaustive bitstring probability normalization sum(P) = 1.0 across 32 basis states.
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

TEST_ID = 'S2_SVA_023'
PILLAR = 'invariants'
DOMAIN = 'qubit'
SCALE_TAG = 'qubit_prob_sum1_5q'
EXPECTED = 1.0000000000
RTOL = 1e-05
ATOL = 1e-06

N_WIRES = 5
OPS = [('RY', [-1.941126], [0]), ('RY', [-2.003754], [1]), ('RY', [1.828808], [2]), ('RY', [1.982671], [3]), ('RY', [-1.230688], [4]), ('CNOT', [], [0, 1]), ('CNOT', [], [1, 2]), ('CNOT', [], [2, 3]), ('CNOT', [], [3, 4]), ('CRX', [0.787305], [4, 0]), ('Toffoli', [], [0, 1, 2])]

def evaluate(backend=None, adapter_path=None):
    be = get_backend(backend, adapter_path)
    total = 0.0
    for idx in range(1 << N_WIRES):
        bs = format(idx, f"0{N_WIRES}b")
        p = be.run_qubit(N_WIRES, OPS, ("prob_bitstring", bs))
        assert p >= -1e-12, f"Negative probability {p} for {bs}"
        total += p
    return float(total)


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
