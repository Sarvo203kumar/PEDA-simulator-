"""
Test ID: LOQC_063
Domain: Discrete-Variable Linear Optics — Quandela Perceval / Boson Sampling / LOQC
Subdomain: hom_and_multiphoton
Description: 4-mode Clements MZI mesh 2-photon interference [1, 0, 1, 0] -> [2, 0, 0, 0].
"""
import os
import sys
import numpy as np

ROOT_DIR = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", "..", ".."))
if ROOT_DIR not in sys.path:
    sys.path.insert(0, ROOT_DIR)

from simulator_adapter import get_backend

TEST_ID = 'LOQC_063'
DOMAIN = "dv_loqc"
SUBDOMAIN = 'hom_and_multiphoton'
N_MODES = 4
COMPONENTS = [('MZI', [2.797205, 5.018627], [0, 1]), ('MZI', [2.056186, 1.602439], [2, 3]), ('MZI', [1.260537, 5.963563], [1, 2]), ('MZI', [0.891395, 1.440877], [0, 1])]
INPUT_STATE = [1, 0, 1, 0]
OUTPUT_STATE = [2, 0, 0, 0]
EXPECTED = 0.2015915620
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
