"""
Test ID: QUBIT_100
Domain: Qubit-Level PennyLane Drop-In — default.qubit Compatible
Subdomain: variational_and_qaoa
Description: 4-qubit VQE hardware-efficient ansatz Pauli Hamiltonian expectation.
"""
import os
import sys
import numpy as np

ROOT_DIR = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", "..", ".."))
if ROOT_DIR not in sys.path:
    sys.path.insert(0, ROOT_DIR)

from simulator_adapter import get_backend

TEST_ID = 'QUBIT_100'
DOMAIN = "qubit"
SUBDOMAIN = 'variational_and_qaoa'
N_WIRES = 4
MODE = 'single'
OPS_A = [('RY', [-0.244106], [0]), ('RZ', [-0.442515], [0]), ('RY', [-2.79923], [1]), ('RZ', [1.980912], [1]), ('RY', [1.269754], [2]), ('RZ', [-2.288435], [2]), ('RY', [0.731346], [3]), ('RZ', [-2.742175], [3]), ('CNOT', [], [0, 1]), ('CNOT', [], [1, 2]), ('CNOT', [], [2, 3]), ('RY', [-3.123271], [0]), ('RZ', [1.744366], [0]), ('RY', [0.891835], [1]), ('RZ', [-1.925958], [1]), ('RY', [-2.451831], [2]), ('RZ', [1.0416], [2]), ('RY', [1.465808], [3]), ('RZ', [2.654915], [3]), ('CNOT', [], [0, 1]), ('CNOT', [], [1, 2]), ('CNOT', [], [2, 3])]
OPS_B = []
MEASUREMENT = ('hamiltonian', [(0.757715, [('Z', 0)]), (0.033673, [('Z', 1), ('Z', 2)]), (0.100982, [('X', 0), ('X', 1)]), (0.343712, [('Y', 0), ('Y', 3)])])
EXPECTED = -0.7168635252
RTOL = 1e-4
ATOL = 1e-6


def evaluate(backend=None):
    be = get_backend(backend)
    val_a = be.run_qubit(N_WIRES, OPS_A, MEASUREMENT)
    if MODE == "single":
        return float(val_a)
    val_b = be.run_qubit(N_WIRES, OPS_B, MEASUREMENT)
    if MODE == "diff":
        return float(abs(val_a - val_b))
    if MODE == "param_shift_grad":
        # Parameter-shift rule: 0.5 * (f(theta + pi/2) - f(theta - pi/2))
        return float(0.5 * (val_a - val_b))
    raise ValueError(f"Unknown mode: {MODE}")


def test_case(backend=None):
    actual = evaluate(backend)
    assert np.isclose(actual, EXPECTED, rtol=RTOL, atol=ATOL), (
        f"{TEST_ID} failed: actual={actual:.8f}, expected={EXPECTED:.8f}"
    )


if __name__ == "__main__":
    be_name = sys.argv[1] if len(sys.argv) > 1 else None
    actual = evaluate(be_name)
    ok = np.isclose(actual, EXPECTED, rtol=RTOL, atol=ATOL)
    print(f"[{'PASS' if ok else 'FAIL'}] {TEST_ID} | actual={actual:.8f} | expected={EXPECTED:.8f}")
    sys.exit(0 if ok else 1)
