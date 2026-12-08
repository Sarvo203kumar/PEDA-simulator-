"""
Test ID: LOQC_081
Domain: Discrete-Variable Linear Optics — Quandela Perceval / Boson Sampling / LOQC
Subdomain: boson_sampling_permanents
Description: Boson Sampling 4-mode Haar-random unitary with 2 photons [1, 1, 0, 0] -> [0, 0, 0, 2].
"""
import os
import sys
import numpy as np

ROOT_DIR = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", "..", ".."))
if ROOT_DIR not in sys.path:
    sys.path.insert(0, ROOT_DIR)

from simulator_adapter import get_backend

TEST_ID = 'LOQC_081'
DOMAIN = "dv_loqc"
SUBDOMAIN = 'boson_sampling_permanents'
N_MODES = 4
COMPONENTS = [('Unitary', [[[-0.7169082722, 0.5270374839, 0.1716319746, 0.3234132695], [0.2142738691, 0.5032395562, 0.102611115, -0.1657403697], [-0.1100749311, -0.1446182412, 0.6521439736, -0.4495485637], [0.434382492, 0.2596079666, 0.5845473821, 0.2091188183]], [[0.0249996597, -0.1667017376, -0.1615127158, -0.1404262528], [0.2474597529, -0.2898292338, 0.2064274042, 0.6891938478], [-0.2505743569, -0.3509314005, 0.3243220732, -0.2201323172], [0.3386381221, 0.3817425909, -0.1383567218, -0.2809687994]]], [0, 1, 2, 3])]
INPUT_STATE = [1, 1, 0, 0]
OUTPUT_STATE = [0, 0, 0, 2]
EXPECTED = 0.1293080864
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
