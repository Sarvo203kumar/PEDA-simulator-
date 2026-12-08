"""
Stage 3 Test ID : S3_T2SCALE_004
Pillar          : tier2_scaling
Domain          : qubit
Scale / Tag     : t2_qubit_20q_ring_entangle
Sim Calls       : 1
Description     : 20-qubit Tier-2 entangled ring + asymmetric Hamiltonian benchmark.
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

TEST_ID = 'S3_T2SCALE_004'
PILLAR = 'tier2_scaling'
DOMAIN = 'qubit'
SCALE_TAG = 't2_qubit_20q_ring_entangle'
SIM_CALLS = 1
EXPECTED = 0.3014337035
RTOL = 0.0001
ATOL = 1e-06

N_WIRES = 20
OPS = [('RY', [0.25], [0]), ('RY', [0.28], [1]), ('RY', [0.31], [2]), ('RY', [0.34], [3]), ('RY', [0.37], [4]), ('RY', [0.4], [5]), ('RY', [0.43], [6]), ('RY', [0.46], [7]), ('RY', [0.49], [8]), ('RY', [0.52], [9]), ('RY', [0.55], [10]), ('RY', [0.58], [11]), ('RY', [0.61], [12]), ('RY', [0.64], [13]), ('RY', [0.67], [14]), ('RY', [0.7], [15]), ('RY', [0.73], [16]), ('RY', [0.76], [17]), ('RY', [0.79], [18]), ('RY', [0.82], [19]), ('CNOT', [], [0, 1]), ('CNOT', [], [2, 3]), ('CNOT', [], [4, 5]), ('CNOT', [], [6, 7]), ('CNOT', [], [8, 9]), ('CNOT', [], [10, 11]), ('CNOT', [], [12, 13]), ('CNOT', [], [14, 15]), ('CNOT', [], [16, 17]), ('CNOT', [], [18, 19]), ('CZ', [], [1, 2]), ('CZ', [], [3, 4]), ('CZ', [], [5, 6]), ('CZ', [], [7, 8]), ('CZ', [], [9, 10]), ('CZ', [], [11, 12]), ('CZ', [], [13, 14]), ('CZ', [], [15, 16]), ('CZ', [], [17, 18]), ('CRX', [0.55], [19, 0])]
MEAS = ('hamiltonian', [(0.6, [('Z', 0), ('Z', 19)]), (-0.4, [('X', 0), ('Z', 1)])])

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
