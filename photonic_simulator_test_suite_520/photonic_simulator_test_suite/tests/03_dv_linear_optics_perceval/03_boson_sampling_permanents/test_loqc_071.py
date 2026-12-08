"""
Test ID: LOQC_071
Domain: Discrete-Variable Linear Optics — Quandela Perceval / Boson Sampling / LOQC
Subdomain: boson_sampling_permanents
Description: Boson Sampling 3-mode Haar-random unitary with 2 photons [1, 1, 0] -> [0, 1, 1].
"""
import os
import sys
import numpy as np

ROOT_DIR = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", "..", ".."))
if ROOT_DIR not in sys.path:
    sys.path.insert(0, ROOT_DIR)

from simulator_adapter import get_backend

TEST_ID = 'LOQC_071'
DOMAIN = "dv_loqc"
SUBDOMAIN = 'boson_sampling_permanents'
N_MODES = 3
COMPONENTS = [('Unitary', [[[-0.1019488573, 0.3555108061, 0.0775257812], [0.363092596, 0.2613599594, -0.384569106], [-0.23555615, 0.2784471051, -0.7510139174]], [[-0.0215275241, -0.8489360085, -0.3688529106], [0.7938709498, -0.0497023835, 0.1387801473], [-0.414233, -0.0678791172, 0.3560365892]]], [0, 1, 2])]
INPUT_STATE = [1, 1, 0]
OUTPUT_STATE = [0, 1, 1]
EXPECTED = 0.0152747990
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
