"""
Test ID: QUBIT_103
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

TEST_ID = 'QUBIT_103'
DOMAIN = "qubit"
SUBDOMAIN = 'variational_and_qaoa'
N_WIRES = 4
MODE = 'single'
OPS_A = [('RY', [2.797749], [0]), ('RZ', [0.529607], [0]), ('RY', [-0.039817], [1]), ('RZ', [-2.338803], [1]), ('RY', [0.303987], [2]), ('RZ', [-2.24452], [2]), ('RY', [0.900473], [3]), ('RZ', [1.69084], [3]), ('CNOT', [], [0, 1]), ('CNOT', [], [1, 2]), ('CNOT', [], [2, 3]), ('RY', [-0.124876], [0]), ('RZ', [0.77853], [0]), ('RY', [3.09266], [1]), ('RZ', [-0.127212], [1]), ('RY', [0.693717], [2]), ('RZ', [0.995018], [2]), ('RY', [-1.331482], [3]), ('RZ', [-1.286036], [3]), ('CNOT', [], [0, 1]), ('CNOT', [], [1, 2]), ('CNOT', [], [2, 3])]
OPS_B = []
MEASUREMENT = ('hamiltonian', [(0.17766, [('Z', 0)]), (-0.31719, [('Z', 1), ('Z', 2)]), (0.472557, [('X', 0), ('X', 1)]), (0.29335, [('Y', 0), ('Y', 3)])])
EXPECTED = 0.0409093996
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
