"""
Test ID: LOQC_078
Domain: Discrete-Variable Linear Optics — Quandela Perceval / Boson Sampling / LOQC
Subdomain: boson_sampling_permanents
Description: Boson Sampling 3-mode Haar-random unitary with 3 photons [1, 1, 1] -> [2, 1, 0].
"""
import os
import sys
import numpy as np

ROOT_DIR = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", "..", ".."))
if ROOT_DIR not in sys.path:
    sys.path.insert(0, ROOT_DIR)

from simulator_adapter import get_backend

TEST_ID = 'LOQC_078'
DOMAIN = "dv_loqc"
SUBDOMAIN = 'boson_sampling_permanents'
N_MODES = 3
COMPONENTS = [('Unitary', [[[-0.5609975835, -0.3250455457, 0.2722511256], [0.3686480385, -0.7401869463, -0.347233657], [-0.1099518527, 0.3013702428, -0.8508802221]], [[-0.6234765563, -0.2057260284, -0.2728739894], [-0.2336221171, 0.3744871152, 0.0288236458], [-0.3065756273, -0.2703347115, -0.0775882919]]], [0, 1, 2])]
INPUT_STATE = [1, 1, 1]
OUTPUT_STATE = [2, 1, 0]
EXPECTED = 0.1177938560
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
