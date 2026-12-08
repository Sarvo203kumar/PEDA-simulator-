"""
Test ID: LOQC_012
Domain: Discrete-Variable Linear Optics — Quandela Perceval / Boson Sampling / LOQC
Subdomain: mzi_and_dual_rail
Description: 2-mode MZI & phase shifter single-photon routing test.
"""
import os
import sys
import numpy as np

ROOT_DIR = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", "..", ".."))
if ROOT_DIR not in sys.path:
    sys.path.insert(0, ROOT_DIR)

from simulator_adapter import get_backend

TEST_ID = 'LOQC_012'
DOMAIN = "dv_loqc"
SUBDOMAIN = 'mzi_and_dual_rail'
N_MODES = 2
COMPONENTS = [('MZI', [3.870408, 5.737174], [0, 1]), ('MZI', [5.062275, 1.208032], [0, 1]), ('MZI', [3.29553, 0.447148], [0, 1]), ('MZI', [2.570243, 5.962583], [0, 1])]
INPUT_STATE = [0, 1]
OUTPUT_STATE = [1, 0]
EXPECTED = 0.2218756510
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
