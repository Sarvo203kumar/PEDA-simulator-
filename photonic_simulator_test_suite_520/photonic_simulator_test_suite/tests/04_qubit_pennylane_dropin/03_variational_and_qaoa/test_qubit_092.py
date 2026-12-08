"""
Test ID: QUBIT_092
Domain: Qubit-Level PennyLane Drop-In — default.qubit Compatible
Subdomain: variational_and_qaoa
Description: 3-qubit VQE hardware-efficient ansatz Pauli Hamiltonian expectation.
"""
import os
import sys
import numpy as np

ROOT_DIR = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", "..", ".."))
if ROOT_DIR not in sys.path:
    sys.path.insert(0, ROOT_DIR)

from simulator_adapter import get_backend

TEST_ID = 'QUBIT_092'
DOMAIN = "qubit"
SUBDOMAIN = 'variational_and_qaoa'
N_WIRES = 3
MODE = 'single'
OPS_A = [('RY', [2.999684], [0]), ('RZ', [-1.172273], [0]), ('RY', [1.429908], [1]), ('RZ', [1.43318], [1]), ('RY', [2.265825], [2]), ('RZ', [-0.644373], [2]), ('CNOT', [], [0, 1]), ('CNOT', [], [1, 2]), ('RY', [-1.697028], [0]), ('RZ', [0.97387], [0]), ('RY', [-2.448684], [1]), ('RZ', [2.588107], [1]), ('RY', [-0.667107], [2]), ('RZ', [2.216454], [2]), ('CNOT', [], [0, 1]), ('CNOT', [], [1, 2])]
OPS_B = []
MEASUREMENT = ('hamiltonian', [(0.121985, [('Z', 0)]), (0.605492, [('Z', 1), ('Z', 2)]), (-0.572276, [('X', 0), ('X', 1)]), (-0.130015, [('Y', 0), ('Y', 2)])])
EXPECTED = 0.3657116291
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
