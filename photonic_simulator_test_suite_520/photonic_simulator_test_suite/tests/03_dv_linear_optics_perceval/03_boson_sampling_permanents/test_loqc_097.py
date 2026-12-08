"""
Test ID: LOQC_097
Domain: Discrete-Variable Linear Optics — Quandela Perceval / Boson Sampling / LOQC
Subdomain: boson_sampling_permanents
Description: Boson Sampling 5-mode Haar-random unitary with 2 photons [1, 1, 0, 0, 0] -> [0, 0, 0, 2, 0].
"""
import os
import sys
import numpy as np

ROOT_DIR = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", "..", ".."))
if ROOT_DIR not in sys.path:
    sys.path.insert(0, ROOT_DIR)

from simulator_adapter import get_backend

TEST_ID = 'LOQC_097'
DOMAIN = "dv_loqc"
SUBDOMAIN = 'boson_sampling_permanents'
N_MODES = 5
COMPONENTS = [('Unitary', [[[0.3718488963, 0.2270247017, 0.5359489377, 0.3588061775, 0.2421325204], [0.3464251663, 0.1370339965, -0.1660790557, 0.058531147, -0.2294369326], [0.0685388407, 0.045411845, 0.275747661, 0.0375295644, -0.1156865588], [-0.2331842632, -0.2169377635, -0.4653667228, 0.1524419425, 0.2080863725], [0.2531730368, -0.0487695599, -0.0752800878, 0.2366896561, 0.0649297068]], [[-0.3039269454, -0.3925032492, 0.1841791376, -0.2343685783, -0.0172021801], [0.5397198946, -0.182881672, -0.190470114, -0.3482634143, -0.5433712298], [0.3197410428, 0.2723160405, -0.3202711028, -0.4488158457, 0.6496244822], [-0.0027801171, -0.1412816354, 0.4614999432, -0.6031104431, 0.1369883261], [-0.3641946271, 0.7723715018, -0.0339092411, -0.2139376505, -0.3024985515]]], [0, 1, 2, 3, 4])]
INPUT_STATE = [1, 1, 0, 0, 0]
OUTPUT_STATE = [0, 0, 0, 2, 0]
EXPECTED = 0.0072897189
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
