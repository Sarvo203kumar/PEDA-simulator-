"""
Test ID: LOQC_118
Domain: Discrete-Variable Linear Optics — Quandela Perceval / Boson Sampling / LOQC
Subdomain: loqc_gates_and_heralding
Description: LOQC dual-rail Bell state preparation: Psi+ |10> component (1/18).
"""
import os
import sys
import numpy as np

ROOT_DIR = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", "..", ".."))
if ROOT_DIR not in sys.path:
    sys.path.insert(0, ROOT_DIR)

from simulator_adapter import get_backend

TEST_ID = 'LOQC_118'
DOMAIN = "dv_loqc"
SUBDOMAIN = 'loqc_gates_and_heralding'
N_MODES = 6
COMPONENTS = [('BS_H', [1.57079633], [1, 2]), ('BS_H', [1.57079633], [3, 4]), ('BS_H', [1.91063324], [0, 1]), ('BS_H', [1.91063324], [2, 3]), ('BS_H', [1.91063324], [4, 5]), ('PS', [3.14159265], [4]), ('BS_H', [1.57079633], [3, 4])]
INPUT_STATE = [0, 1, 0, 0, 1, 0]
OUTPUT_STATE = [0, 0, 1, 1, 0, 0]
EXPECTED = 0.0555555560
RTOL = 1e-4
ATOL = 1e-6


def evaluate(backend=None):
    be = get_backend(backend)
    return float(be.run_dv_loqc(N_MODES, COMPONENTS, INPUT_STATE, OUTPUT_STATE))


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
