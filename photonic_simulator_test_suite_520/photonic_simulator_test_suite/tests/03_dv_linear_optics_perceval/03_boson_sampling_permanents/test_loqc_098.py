"""
Test ID: LOQC_098
Domain: Discrete-Variable Linear Optics — Quandela Perceval / Boson Sampling / LOQC
Subdomain: boson_sampling_permanents
Description: Boson Sampling 5-mode Haar-random unitary with 3 photons [1, 1, 1, 0, 0] -> [0, 1, 0, 0, 2].
"""
import os
import sys
import numpy as np

ROOT_DIR = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", "..", ".."))
if ROOT_DIR not in sys.path:
    sys.path.insert(0, ROOT_DIR)

from simulator_adapter import get_backend

TEST_ID = 'LOQC_098'
DOMAIN = "dv_loqc"
SUBDOMAIN = 'boson_sampling_permanents'
N_MODES = 5
COMPONENTS = [('Unitary', [[[-0.1998986081, -0.2158800144, 0.1228354178, -0.3397619951, 0.0613131964], [0.5097602959, 0.5104506287, -0.0576974629, -0.3005534981, 0.3674279213], [-0.2234006618, 0.3430836819, -0.1658945224, 0.3307647435, -0.0628744971], [0.0355021134, 0.0046306733, -0.2075022994, -0.6204119697, -0.4798859593], [-0.2403976701, 0.3732035237, 0.2087844394, -0.0189988293, 0.2922865859]], [[0.0139784432, -0.5812182522, -0.3039809797, -0.1488102919, 0.5714816813], [-0.3704319595, -0.0497788723, -0.1200281378, 0.2811829999, 0.1332347947], [0.269020627, 0.0870369421, -0.7501041551, 0.2190269528, 0.0304900692], [0.1989515681, -0.1901915891, -0.0925048725, 0.246870035, -0.441817693], [0.5846850724, -0.227566224, 0.4351881651, 0.2990419629, 0.0329680036]]], [0, 1, 2, 3, 4])]
INPUT_STATE = [1, 1, 1, 0, 0]
OUTPUT_STATE = [0, 1, 0, 0, 2]
EXPECTED = 0.0001704115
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
