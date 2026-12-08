"""
Stage 2 Test ID : S2_SVA_025
Pillar          : invariants
Domain          : qubit
Scale / Tag     : qubit_involution_2
Description     : Exact multi-qubit involution identity (H^2=CNOT^2=SWAP^2=Toffoli^2=CZ^2=I).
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

TEST_ID = 'S2_SVA_025'
PILLAR = 'invariants'
DOMAIN = 'qubit'
SCALE_TAG = 'qubit_involution_2'
EXPECTED = 1.0000000000
RTOL = 1e-05
ATOL = 1e-06

N_WIRES = 4
OPS = [('RY', [0.73], [0]), ('RX', [-1.12], [1]), ('RZ', [0.45], [2]), ('RY', [1.85], [3]), ('Hadamard', [], [0]), ('Hadamard', [], [0]), ('CNOT', [], [0, 3]), ('CNOT', [], [0, 3]), ('SWAP', [], [1, 2]), ('SWAP', [], [1, 2]), ('Toffoli', [], [0, 1, 3]), ('Toffoli', [], [0, 1, 3]), ('CZ', [], [2, 3]), ('CZ', [], [2, 3]), ('RY', [-1.85], [3]), ('RZ', [-0.45], [2]), ('RX', [1.12], [1]), ('RY', [-0.73], [0])]
MEAS = ('expval', [('Z', 0), ('Z', 1), ('Z', 2), ('Z', 3)])

def evaluate(backend=None, adapter_path=None):
    be = get_backend(backend, adapter_path)
    return float(be.run_qubit(N_WIRES, OPS, MEAS))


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
