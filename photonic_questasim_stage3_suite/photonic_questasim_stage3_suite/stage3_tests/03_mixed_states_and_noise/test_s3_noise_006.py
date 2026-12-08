"""
Stage 3 Test ID : S3_NOISE_006
Pillar          : noise_and_mixed
Domain          : qubit
Scale / Tag     : noise_qubit_depolarizing_bell_p=0.24
Sim Calls       : 4
Description     : Single-qubit Depolarizing Kraus ensemble (p=0.24) on Bell state |Phi+>; exact fidelity = 1 - p = 0.76.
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

TEST_ID = 'S3_NOISE_006'
PILLAR = 'noise_and_mixed'
DOMAIN = 'qubit'
SCALE_TAG = 'noise_qubit_depolarizing_bell_p=0.24'
SIM_CALLS = 4
EXPECTED = 0.7600000000
RTOL = 0.0001
ATOL = 1e-06

P_DEP = 0.24
BASE = [('Hadamard', [], [0]), ('CNOT', [], [0, 1])]
BELL_PROJ = [(0.25, [('I', 0)]), (0.25, [('X', 0), ('X', 1)]), (-0.25, [('Y', 0), ('Y', 1)]), (0.25, [('Z', 0), ('Z', 1)])]

def evaluate(backend=None, adapter_path=None):
    be = get_backend(backend, adapter_path)
    f0 = be.run_qubit(2, BASE, ("hamiltonian", BELL_PROJ))
    fx = be.run_qubit(2, BASE + [("PauliX", [], [0])], ("hamiltonian", BELL_PROJ))
    fy = be.run_qubit(2, BASE + [("PauliY", [], [0])], ("hamiltonian", BELL_PROJ))
    fz = be.run_qubit(2, BASE + [("PauliZ", [], [0])], ("hamiltonian", BELL_PROJ))
    return float((1.0 - P_DEP) * f0 + (P_DEP / 3.0) * (fx + fy + fz))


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
