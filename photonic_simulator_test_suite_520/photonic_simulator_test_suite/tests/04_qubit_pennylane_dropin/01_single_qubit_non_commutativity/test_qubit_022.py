"""
Test ID: QUBIT_022
Domain: Qubit-Level PennyLane Drop-In — default.qubit Compatible
Subdomain: single_qubit_non_commutativity
Description: Single-qubit non-commuting expectation difference |<c1|X|c1> - <c2|X|c2>|.
"""
import os
import sys
import numpy as np

ROOT_DIR = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", "..", ".."))
if ROOT_DIR not in sys.path:
    sys.path.insert(0, ROOT_DIR)

from simulator_adapter import get_backend

TEST_ID = 'QUBIT_022'
DOMAIN = "qubit"
SUBDOMAIN = 'single_qubit_non_commutativity'
N_WIRES = 1
MODE = 'diff'
OPS_A = [('Hadamard', [], [0]), ('RY', [4.122601], [0]), ('RZ', [0.828087], [0])]
OPS_B = [('Hadamard', [], [0]), ('RZ', [0.828087], [0]), ('RY', [4.122601], [0])]
MEASUREMENT = ('expval', [('X', 0)])
EXPECTED = 0.0000000000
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
