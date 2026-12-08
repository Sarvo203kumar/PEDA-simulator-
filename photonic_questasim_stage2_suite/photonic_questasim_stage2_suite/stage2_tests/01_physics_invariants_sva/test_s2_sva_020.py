"""
Stage 2 Test ID : S2_SVA_020
Pillar          : invariants
Domain          : qubit
Scale / Tag     : qubit_chsh_tsirelson_bound
Description     : CHSH Bell inequality Tsirelson bound S = 2*sqrt(2) = 2.8284271247 on |Phi+>.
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

TEST_ID = 'S2_SVA_020'
PILLAR = 'invariants'
DOMAIN = 'qubit'
SCALE_TAG = 'qubit_chsh_tsirelson_bound'
EXPECTED = 2.8284271247
RTOL = 1e-05
ATOL = 1e-06

N_WIRES = 2
OPS = [('Hadamard', [], [0]), ('CNOT', [], [0, 1])]
CHSH_HAM = [(0.7071067811865475, [('Z', 0), ('Z', 1)]), (0.7071067811865475, [('Z', 0), ('X', 1)]), (0.7071067811865475, [('Z', 0), ('Z', 1)]), (-0.7071067811865475, [('Z', 0), ('X', 1)]), (0.7071067811865475, [('X', 0), ('Z', 1)]), (0.7071067811865475, [('X', 0), ('X', 1)]), (-0.7071067811865475, [('X', 0), ('Z', 1)]), (0.7071067811865475, [('X', 0), ('X', 1)])]

def evaluate(backend=None, adapter_path=None):
    be = get_backend(backend, adapter_path)
    return float(be.run_qubit(N_WIRES, OPS, ("hamiltonian", CHSH_HAM)))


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
