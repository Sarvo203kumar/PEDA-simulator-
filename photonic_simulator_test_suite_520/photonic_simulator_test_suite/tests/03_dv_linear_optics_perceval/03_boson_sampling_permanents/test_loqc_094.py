"""
Test ID: LOQC_094
Domain: Discrete-Variable Linear Optics — Quandela Perceval / Boson Sampling / LOQC
Subdomain: boson_sampling_permanents
Description: Boson Sampling 5-mode Haar-random unitary with 3 photons [1, 1, 1, 0, 0] -> [1, 0, 2, 0, 0].
"""
import os
import sys
import numpy as np

ROOT_DIR = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", "..", ".."))
if ROOT_DIR not in sys.path:
    sys.path.insert(0, ROOT_DIR)

from simulator_adapter import get_backend

TEST_ID = 'LOQC_094'
DOMAIN = "dv_loqc"
SUBDOMAIN = 'boson_sampling_permanents'
N_MODES = 5
COMPONENTS = [('Unitary', [[[0.0641305072, -0.1333540403, -0.6070946511, -0.1542872293, 0.1332097605], [-0.1635852487, 0.5609915505, 0.263596316, -0.3040533118, -0.3415549279], [-0.0480892647, 0.3063090241, -0.40664743, -0.6861517703, 0.2146681635], [0.0806953557, -0.1937527021, -0.1451509434, -0.1347250367, -0.3788688261], [0.8157358665, 0.2095709346, 0.0308069361, 0.023657032, 0.1408796253]], [[0.1186507089, 0.4678314418, -0.3353063046, 0.468306265, 0.0574921628], [-0.4603704705, 0.2933283346, -0.1673853478, 0.2292053417, -0.0374395284], [0.0582723693, -0.2698918544, 0.1865025245, -0.3217715995, -0.083999784], [-0.156911989, 0.0745796625, 0.3503967668, -0.0711618981, 0.7843223333], [-0.2020935938, -0.3300126766, -0.2767016669, 0.11741153, 0.1708793757]]], [0, 1, 2, 3, 4])]
INPUT_STATE = [1, 1, 1, 0, 0]
OUTPUT_STATE = [1, 0, 2, 0, 0]
EXPECTED = 0.0001535779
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
