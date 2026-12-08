"""
Test ID: LOQC_084
Domain: Discrete-Variable Linear Optics — Quandela Perceval / Boson Sampling / LOQC
Subdomain: boson_sampling_permanents
Description: Boson Sampling 4-mode Haar-random unitary with 3 photons [1, 1, 1, 0] -> [1, 1, 0, 1].
"""
import os
import sys
import numpy as np

ROOT_DIR = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", "..", ".."))
if ROOT_DIR not in sys.path:
    sys.path.insert(0, ROOT_DIR)

from simulator_adapter import get_backend

TEST_ID = 'LOQC_084'
DOMAIN = "dv_loqc"
SUBDOMAIN = 'boson_sampling_permanents'
N_MODES = 4
COMPONENTS = [('Unitary', [[[0.437963833, -0.3440558606, 0.012232649, 0.056297418], [-0.2346033685, -0.3939902872, -0.0826596511, 0.2899787335], [0.5438656729, -0.4277143692, -0.1732216416, -0.1866228243], [0.2147710685, 0.3827559711, -0.6820089619, -0.3352488402]], [[-0.2553003225, -0.5611368609, 0.0630695132, -0.5499669208], [0.4677351644, 0.2295208585, 0.58234886, -0.2970293353], [0.3219353149, -0.0523157115, 0.0603184658, 0.588573814], [-0.153738976, 0.163291667, 0.3887537879, -0.1685642219]]], [0, 1, 2, 3])]
INPUT_STATE = [1, 1, 1, 0]
OUTPUT_STATE = [1, 1, 0, 1]
EXPECTED = 0.0364845463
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
