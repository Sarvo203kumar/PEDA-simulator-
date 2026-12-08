"""
Test ID: LOQC_074
Domain: Discrete-Variable Linear Optics — Quandela Perceval / Boson Sampling / LOQC
Subdomain: boson_sampling_permanents
Description: Boson Sampling 3-mode Haar-random unitary with 3 photons [1, 1, 1] -> [2, 0, 1].
"""
import os
import sys
import numpy as np

ROOT_DIR = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", "..", ".."))
if ROOT_DIR not in sys.path:
    sys.path.insert(0, ROOT_DIR)

from simulator_adapter import get_backend

TEST_ID = 'LOQC_074'
DOMAIN = "dv_loqc"
SUBDOMAIN = 'boson_sampling_permanents'
N_MODES = 3
COMPONENTS = [('Unitary', [[[0.4279775454, 0.1602885889, -0.2148122926], [0.4967734667, -0.768544508, 0.1219438822], [0.0584880233, -0.1906116814, -0.2904941046]], [[0.4677295882, 0.2493841173, -0.6812011907], [0.0312480492, -0.3821665201, -0.0256410207], [0.5889678143, 0.3729214493, 0.6244245507]]], [0, 1, 2])]
INPUT_STATE = [1, 1, 1]
OUTPUT_STATE = [2, 0, 1]
EXPECTED = 0.0660686783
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
