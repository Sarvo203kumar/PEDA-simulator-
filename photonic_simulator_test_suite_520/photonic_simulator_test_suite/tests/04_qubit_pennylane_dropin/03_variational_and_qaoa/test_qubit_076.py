"""
Test ID: QUBIT_076
Domain: Qubit-Level PennyLane Drop-In — default.qubit Compatible
Subdomain: variational_and_qaoa
Description: 3-qubit QAOA (p=2) MaxCut Hamiltonian expectation value.
"""
import os
import sys
import numpy as np

ROOT_DIR = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", "..", ".."))
if ROOT_DIR not in sys.path:
    sys.path.insert(0, ROOT_DIR)

from simulator_adapter import get_backend

TEST_ID = 'QUBIT_076'
DOMAIN = "qubit"
SUBDOMAIN = 'variational_and_qaoa'
N_WIRES = 3
MODE = 'single'
OPS_A = [('Hadamard', [], [0]), ('Hadamard', [], [1]), ('Hadamard', [], [2]), ('IsingZZ', [1.720287], [0, 1]), ('IsingZZ', [1.720287], [1, 2]), ('IsingZZ', [1.720287], [0, 2]), ('RX', [5.309582], [0]), ('RX', [5.309582], [1]), ('RX', [5.309582], [2]), ('IsingZZ', [2.02722], [0, 1]), ('IsingZZ', [2.02722], [1, 2]), ('IsingZZ', [2.02722], [0, 2]), ('RX', [4.101724], [0]), ('RX', [4.101724], [1]), ('RX', [4.101724], [2])]
OPS_B = []
MEASUREMENT = ('hamiltonian', [(0.5, [('I', 0)]), (-0.5, [('Z', 0), ('Z', 1)]), (-0.5, [('Z', 1), ('Z', 2)]), (-0.5, [('Z', 0), ('Z', 2)])])
EXPECTED = -0.6969335770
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
