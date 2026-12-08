"""
Test ID: LOQC_053
Domain: Discrete-Variable Linear Optics — Quandela Perceval / Boson Sampling / LOQC
Subdomain: hom_and_multiphoton
Description: 3-mode Fourier Tritter multi-photon suppression/bunching [1, 1, 0] -> [0, 0, 2].
"""
import os
import sys
import numpy as np

ROOT_DIR = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", "..", ".."))
if ROOT_DIR not in sys.path:
    sys.path.insert(0, ROOT_DIR)

from simulator_adapter import get_backend

TEST_ID = 'LOQC_053'
DOMAIN = "dv_loqc"
SUBDOMAIN = 'hom_and_multiphoton'
N_MODES = 3
COMPONENTS = [('PS', [-2.051058], [0]), ('Unitary', [[[0.57735027, 0.57735027, 0.57735027], [0.57735027, -0.28867513, -0.28867513], [0.57735027, -0.28867513, -0.28867513]], [[0.0, 0.0, 0.0], [0.0, 0.5, -0.5], [0.0, -0.5, 0.5]]], [0, 1, 2])]
INPUT_STATE = [1, 1, 0]
OUTPUT_STATE = [0, 0, 2]
EXPECTED = 0.2222222211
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
