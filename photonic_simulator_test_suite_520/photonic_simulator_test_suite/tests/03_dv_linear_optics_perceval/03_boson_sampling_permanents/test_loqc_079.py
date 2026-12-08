"""
Test ID: LOQC_079
Domain: Discrete-Variable Linear Optics — Quandela Perceval / Boson Sampling / LOQC
Subdomain: boson_sampling_permanents
Description: Boson Sampling 3-mode Haar-random unitary with 2 photons [1, 1, 0] -> [1, 1, 0].
"""
import os
import sys
import numpy as np

ROOT_DIR = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", "..", ".."))
if ROOT_DIR not in sys.path:
    sys.path.insert(0, ROOT_DIR)

from simulator_adapter import get_backend

TEST_ID = 'LOQC_079'
DOMAIN = "dv_loqc"
SUBDOMAIN = 'boson_sampling_permanents'
N_MODES = 3
COMPONENTS = [('Unitary', [[[0.6806655185, 0.509575762, 0.2979885154], [-0.3925025957, 0.5801560805, -0.1121777389], [0.0691272233, 0.1431390857, -0.8973061654]], [[-0.3031479407, -0.2727542511, 0.1481090271], [0.4038285144, -0.5546557083, -0.1614198429], [-0.3505445025, -0.0349975846, 0.2132322571]]], [0, 1, 2])]
INPUT_STATE = [1, 1, 0]
OUTPUT_STATE = [1, 1, 0]
EXPECTED = 0.0766116808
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
