"""
Test ID: LOQC_082
Domain: Discrete-Variable Linear Optics — Quandela Perceval / Boson Sampling / LOQC
Subdomain: boson_sampling_permanents
Description: Boson Sampling 4-mode Haar-random unitary with 3 photons [1, 1, 1, 0] -> [1, 0, 0, 2].
"""
import os
import sys
import numpy as np

ROOT_DIR = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", "..", ".."))
if ROOT_DIR not in sys.path:
    sys.path.insert(0, ROOT_DIR)

from simulator_adapter import get_backend

TEST_ID = 'LOQC_082'
DOMAIN = "dv_loqc"
SUBDOMAIN = 'boson_sampling_permanents'
N_MODES = 4
COMPONENTS = [('Unitary', [[[-0.2681983354, 0.2350348435, -0.3221368488, 0.537366426], [-0.2677268885, -0.3692976781, -0.3092318418, 0.0952490961], [0.2970793565, -0.0822145508, -0.104168434, 0.2527165949], [-0.3179535965, 0.6332290155, 0.0990962364, -0.1476040493]], [[-0.2426996565, -0.0526305678, -0.622446749, 0.1765797122], [0.1572608226, 0.3324254585, 0.3190948266, 0.6709587586], [-0.7571244709, -0.2294631585, 0.446938407, 0.067993664], [0.1008453193, -0.4844683948, 0.301524441, 0.3612798256]]], [0, 1, 2, 3])]
INPUT_STATE = [1, 1, 1, 0]
OUTPUT_STATE = [1, 0, 0, 2]
EXPECTED = 0.0548718058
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
