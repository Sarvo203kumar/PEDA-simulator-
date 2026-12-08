"""
Stage 2 Test ID : S2_GRAD_023
Pillar          : gradients
Domain          : qubit
Scale / Tag     : qubit_hessian_6q_1
Description     : 6-qubit 2nd-order analytic diagonal Hessian d^2f/dtheta^2 vs 2nd-order finite difference.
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

TEST_ID = 'S2_GRAD_023'
PILLAR = 'gradients'
DOMAIN = 'qubit'
SCALE_TAG = 'qubit_hessian_6q_1'
EXPECTED = -0.2880365929
RTOL = 0.0001
ATOL = 1e-05

N_WIRES = 6
THETA = -0.742368
MEAS = ('hamiltonian', [(0.6, [('Z', 0), ('Z', 5)]), (-0.4, [('X', 1), ('Z', 2)]), (0.3, [('Y', 0), ('Y', 2)])])

def build_ops(p):
    return [("RY", [-1.803834], [0]), ("RY", [p], [1]), ("RZ", [-0.788254], [2]), ("RX", [0.020981], [5]), ("CNOT", [], [0, 1]), ("CNOT", [], [1, 2]), ("CNOT", [], [2, 5]), ("CRX", [-1.2626837999999998], [5, 0])]

def evaluate(backend=None, adapter_path=None):
    be = get_backend(backend, adapter_path)
    h_exact = 0.5 * (be.run_qubit(N_WIRES, build_ops(THETA + math.pi), MEAS) - be.run_qubit(N_WIRES, build_ops(THETA), MEAS))
    h = 1e-4
    h_fd = (be.run_qubit(N_WIRES, build_ops(THETA + h), MEAS) - 2.0 * be.run_qubit(N_WIRES, build_ops(THETA), MEAS) + be.run_qubit(N_WIRES, build_ops(THETA - h), MEAS)) / (h * h)
    assert abs(h_exact - h_fd) < 1e-4, f"2nd-order Hessian mismatch: {h_exact} vs {h_fd}"
    return float(h_exact)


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
