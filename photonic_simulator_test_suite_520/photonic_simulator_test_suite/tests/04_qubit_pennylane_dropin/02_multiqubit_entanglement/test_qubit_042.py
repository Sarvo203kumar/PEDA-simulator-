"""
Test ID: QUBIT_042
Domain: Qubit-Level PennyLane Drop-In — default.qubit Compatible
Subdomain: multiqubit_entanglement
Description: 2-qubit Bell + controlled rotation circuit measuring expval.
"""
import os
import sys
import numpy as np

ROOT_DIR = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", "..", ".."))
if ROOT_DIR not in sys.path:
    sys.path.insert(0, ROOT_DIR)

from simulator_adapter import get_backend

TEST_ID = 'QUBIT_042'
DOMAIN = "qubit"
SUBDOMAIN = 'multiqubit_entanglement'
N_WIRES = 2
MODE = 'single'
OPS_A = [('Hadamard', [], [0]), ('CNOT', [], [0, 1]), ('CRX', [-1.695954], [0, 1]), ('CRY', [1.270095], [1, 0])]
OPS_B = []
MEASUREMENT = ('expval', [('Y', 0), ('Y', 1)])
EXPECTED = -0.5325376042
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
