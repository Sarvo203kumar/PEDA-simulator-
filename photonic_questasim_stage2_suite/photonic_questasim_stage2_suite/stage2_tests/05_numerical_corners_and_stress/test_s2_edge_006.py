"""
Stage 2 Test ID : S2_EDGE_006
Pillar          : corners
Domain          : qubit
Scale / Tag     : edge_deep100_qubit_1
Description     : 100-gate deep 4-qubit U^dag U = I floating-point drift accumulation test.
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

TEST_ID = 'S2_EDGE_006'
PILLAR = 'corners'
DOMAIN = 'qubit'
SCALE_TAG = 'edge_deep100_qubit_1'
EXPECTED = 1.0000000000
RTOL = 0.0001
ATOL = 1e-05

N_WIRES = 4
OPS = [('RX', [-0.28301], [0]), ('RY', [0.16643], [1]), ('CNOT', [], [2, 3]), ('RX', [-0.03219], [3]), ('RY', [1.66479], [0]), ('CNOT', [], [1, 2]), ('RX', [-1.51196], [2]), ('RY', [-1.53372], [3]), ('CNOT', [], [0, 1]), ('RX', [-1.15064], [1]), ('RY', [-0.21845], [2]), ('CNOT', [], [3, 0]), ('RX', [-1.35966], [0]), ('RY', [1.48215], [1]), ('CNOT', [], [2, 3]), ('RX', [-1.67678], [3]), ('RY', [-1.09127], [0]), ('CNOT', [], [1, 2]), ('RX', [0.20377], [2]), ('RY', [-0.11775], [3]), ('CNOT', [], [0, 1]), ('RX', [0.12512], [1]), ('RY', [1.2836], [2]), ('CNOT', [], [3, 0]), ('RX', [1.50879], [0]), ('RY', [1.19584], [1]), ('CNOT', [], [2, 3]), ('RX', [-1.05491], [3]), ('RY', [0.29882], [0]), ('CNOT', [], [1, 2]), ('RX', [-0.76116], [2]), ('RY', [-1.69114], [3]), ('CNOT', [], [0, 1]), ('RX', [-1.94378], [1]), ('RY', [-1.15519], [2]), ('CNOT', [], [3, 0]), ('RX', [-0.10987], [0]), ('RY', [0.02829], [1]), ('CNOT', [], [2, 3]), ('RX', [0.60205], [3]), ('RY', [1.72262], [0]), ('CNOT', [], [1, 2]), ('RX', [0.68904], [2]), ('RY', [-1.38613], [3]), ('CNOT', [], [0, 1]), ('RX', [0.01217], [1]), ('RY', [1.48971], [2]), ('CNOT', [], [3, 0]), ('RX', [0.28659], [0]), ('RY', [-1.74033], [1]), ('RY', [1.74033], [1]), ('RX', [-0.28659], [0]), ('CNOT', [], [3, 0]), ('RY', [-1.48971], [2]), ('RX', [-0.01217], [1]), ('CNOT', [], [0, 1]), ('RY', [1.38613], [3]), ('RX', [-0.68904], [2]), ('CNOT', [], [1, 2]), ('RY', [-1.72262], [0]), ('RX', [-0.60205], [3]), ('CNOT', [], [2, 3]), ('RY', [-0.02829], [1]), ('RX', [0.10987], [0]), ('CNOT', [], [3, 0]), ('RY', [1.15519], [2]), ('RX', [1.94378], [1]), ('CNOT', [], [0, 1]), ('RY', [1.69114], [3]), ('RX', [0.76116], [2]), ('CNOT', [], [1, 2]), ('RY', [-0.29882], [0]), ('RX', [1.05491], [3]), ('CNOT', [], [2, 3]), ('RY', [-1.19584], [1]), ('RX', [-1.50879], [0]), ('CNOT', [], [3, 0]), ('RY', [-1.2836], [2]), ('RX', [-0.12512], [1]), ('CNOT', [], [0, 1]), ('RY', [0.11775], [3]), ('RX', [-0.20377], [2]), ('CNOT', [], [1, 2]), ('RY', [1.09127], [0]), ('RX', [1.67678], [3]), ('CNOT', [], [2, 3]), ('RY', [-1.48215], [1]), ('RX', [1.35966], [0]), ('CNOT', [], [3, 0]), ('RY', [0.21845], [2]), ('RX', [1.15064], [1]), ('CNOT', [], [0, 1]), ('RY', [1.53372], [3]), ('RX', [1.51196], [2]), ('CNOT', [], [1, 2]), ('RY', [-1.66479], [0]), ('RX', [0.03219], [3]), ('CNOT', [], [2, 3]), ('RY', [-0.16643], [1]), ('RX', [0.28301], [0])]
MEAS = ('prob_bitstring', '0000')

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
