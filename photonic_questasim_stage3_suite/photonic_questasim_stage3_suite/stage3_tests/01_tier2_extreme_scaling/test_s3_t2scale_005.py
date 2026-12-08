"""
Stage 3 Test ID : S3_T2SCALE_005
Pillar          : tier2_scaling
Domain          : qubit
Scale / Tag     : t2_qubit_21q_ghz_rot
Sim Calls       : 1
Description     : 21-qubit Tier-2 GHZ + RZ/RY memory scaling benchmark (2097152 complex128 amps = 32.0 MB).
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

TEST_ID = 'S3_T2SCALE_005'
PILLAR = 'tier2_scaling'
DOMAIN = 'qubit'
SCALE_TAG = 't2_qubit_21q_ghz_rot'
SIM_CALLS = 1
EXPECTED = 0.4782722351
RTOL = 0.0001
ATOL = 1e-06

N_WIRES = 21
OPS = [('Hadamard', [], [0]), ('CNOT', [], [0, 1]), ('CNOT', [], [1, 2]), ('CNOT', [], [2, 3]), ('CNOT', [], [3, 4]), ('CNOT', [], [4, 5]), ('CNOT', [], [5, 6]), ('CNOT', [], [6, 7]), ('CNOT', [], [7, 8]), ('CNOT', [], [8, 9]), ('CNOT', [], [9, 10]), ('CNOT', [], [10, 11]), ('CNOT', [], [11, 12]), ('CNOT', [], [12, 13]), ('CNOT', [], [13, 14]), ('CNOT', [], [14, 15]), ('CNOT', [], [15, 16]), ('CNOT', [], [16, 17]), ('CNOT', [], [17, 18]), ('CNOT', [], [18, 19]), ('CNOT', [], [19, 20]), ('RZ', [0.65], [0]), ('RY', [0.42], [20])]
MEAS = ('prob_bitstring', '000000000000000000000')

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
