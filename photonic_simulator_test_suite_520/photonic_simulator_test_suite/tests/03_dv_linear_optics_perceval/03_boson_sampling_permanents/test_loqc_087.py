"""
Test ID: LOQC_087
Domain: Discrete-Variable Linear Optics — Quandela Perceval / Boson Sampling / LOQC
Subdomain: boson_sampling_permanents
Description: Boson Sampling 4-mode Haar-random unitary with 2 photons [1, 1, 0, 0] -> [0, 1, 1, 0].
"""
import os
import sys
import numpy as np

ROOT_DIR = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", "..", ".."))
if ROOT_DIR not in sys.path:
    sys.path.insert(0, ROOT_DIR)

from simulator_adapter import get_backend

TEST_ID = 'LOQC_087'
DOMAIN = "dv_loqc"
SUBDOMAIN = 'boson_sampling_permanents'
N_MODES = 4
COMPONENTS = [('Unitary', [[[0.5532552903, -0.1054404424, -0.0877077415, -0.4385398227], [0.0992922288, -0.1249570115, -0.3584260137, 0.7449043506], [-0.1728361173, 0.0522171485, -0.8480140987, -0.3545507467], [0.7046112887, 0.1582363603, -0.0897379329, 0.0030357213]], [[-0.0291897493, 0.680869888, 0.1300377357, 0.0378868619], [-0.33486802, 0.326721699, 0.038275443, -0.2661323557], [-0.1739678284, -0.150566921, -0.2574846737, 0.0577351035], [-0.1201948745, -0.5937182929, 0.2280003447, -0.2269134141]]], [0, 1, 2, 3])]
INPUT_STATE = [1, 1, 0, 0]
OUTPUT_STATE = [0, 1, 1, 0]
EXPECTED = 0.0056136745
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
