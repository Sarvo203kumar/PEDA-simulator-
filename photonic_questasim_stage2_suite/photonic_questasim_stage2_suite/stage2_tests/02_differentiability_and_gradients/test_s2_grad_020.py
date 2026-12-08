"""
Stage 2 Test ID : S2_GRAD_020
Pillar          : gradients
Domain          : qubit
Scale / Tag     : qubit_ps_grad_4q_1
Description     : 4-qubit 1st-order parameter-shift gradient vs central FD on multi-term Hamiltonian.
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

TEST_ID = 'S2_GRAD_020'
PILLAR = 'gradients'
DOMAIN = 'qubit'
SCALE_TAG = 'qubit_ps_grad_4q_1'
EXPECTED = -0.0518979492
RTOL = 0.0001
ATOL = 1e-05

N_WIRES = 4
THETA = 1.318814
MEAS = ('hamiltonian', [(0.6, [('Z', 0), ('Z', 3)]), (-0.4, [('X', 1), ('Z', 2)]), (0.3, [('Y', 0), ('Y', 2)])])

def build_ops(p):
    return [("RY", [0.945958], [0]), ("RY", [p], [1]), ("RZ", [0.407703], [2]), ("RX", [-1.470759], [3]), ("CNOT", [], [0, 1]), ("CNOT", [], [1, 2]), ("CNOT", [], [2, 3]), ("CRX", [0.6621705999999999], [3, 0])]

def evaluate(backend=None, adapter_path=None):
    be = get_backend(backend, adapter_path)
    s = math.pi / 2.0
    g_ps = 0.5 * (be.run_qubit(N_WIRES, build_ops(THETA + s), MEAS) - be.run_qubit(N_WIRES, build_ops(THETA - s), MEAS))
    h = 1e-5
    g_fd = (be.run_qubit(N_WIRES, build_ops(THETA + h), MEAS) - be.run_qubit(N_WIRES, build_ops(THETA - h), MEAS)) / (2.0 * h)
    assert abs(g_ps - g_fd) < 1e-5, f"Param-shift vs FD mismatch: {g_ps} vs {g_fd}"
    return float(g_ps)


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
