"""
Stage 2 Test ID : S2_SCALE_002
Pillar          : scaling
Domain          : qubit
Scale / Tag     : scale_qubit_8q
Description     : 8-qubit deep QAOA/entangling scaling benchmark (28 gates, 256 amplitudes).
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

TEST_ID = 'S2_SCALE_002'
PILLAR = 'scaling'
DOMAIN = 'qubit'
SCALE_TAG = 'scale_qubit_8q'
EXPECTED = 0.0669351135
RTOL = 0.0001
ATOL = 1e-06

N_WIRES = 8
OPS = [('Hadamard', [], [0]), ('Hadamard', [], [1]), ('Hadamard', [], [2]), ('Hadamard', [], [3]), ('Hadamard', [], [4]), ('Hadamard', [], [5]), ('Hadamard', [], [6]), ('Hadamard', [], [7]), ('IsingZZ', [0.41], [0, 1]), ('IsingZZ', [0.41], [1, 2]), ('IsingZZ', [0.41], [2, 3]), ('IsingZZ', [0.41], [3, 4]), ('IsingZZ', [0.41], [4, 5]), ('IsingZZ', [0.41], [5, 6]), ('IsingZZ', [0.41], [6, 7]), ('IsingZZ', [0.41], [7, 0]), ('RY', [0.03375], [0]), ('RY', [0.0675], [1]), ('RY', [0.10125], [2]), ('RY', [0.135], [3]), ('RY', [0.16875], [4]), ('RY', [0.2025], [5]), ('RY', [0.23625000000000002], [6]), ('RY', [0.27], [7]), ('CNOT', [], [0, 1]), ('CNOT', [], [2, 3]), ('CNOT', [], [4, 5]), ('CNOT', [], [6, 7])]
MEAS = ('hamiltonian', [(0.5, [('Z', 0), ('Z', 7)]), (-0.35, [('X', 1), ('Z', 6)]), (0.25, [('Z', 0)]), (-0.2, [('Y', 2), ('Y', 7)])])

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
