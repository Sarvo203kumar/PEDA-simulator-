"""
Test ID: LOQC_089
Domain: Discrete-Variable Linear Optics — Quandela Perceval / Boson Sampling / LOQC
Subdomain: boson_sampling_permanents
Description: Boson Sampling 4-mode Haar-random unitary with 2 photons [1, 1, 0, 0] -> [0, 0, 2, 0].
"""
import os
import sys
import numpy as np

ROOT_DIR = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", "..", ".."))
if ROOT_DIR not in sys.path:
    sys.path.insert(0, ROOT_DIR)

from simulator_adapter import get_backend

TEST_ID = 'LOQC_089'
DOMAIN = "dv_loqc"
SUBDOMAIN = 'boson_sampling_permanents'
N_MODES = 4
COMPONENTS = [('Unitary', [[[-0.145726216, -0.6017220842, 0.3023892665, -0.4838378778], [0.0409837923, 0.46934114, 0.4638188324, -0.3987577027], [-0.1684543475, -0.0705796564, -0.297246596, -0.3968678221], [-0.3345362125, 0.058513035, 0.2391904583, 0.1237770722]], [[0.3106842531, 0.2028677543, -0.3348059512, 0.2034231724], [0.0837762932, 0.4099445818, 0.4774907685, 0.0288642825], [-0.6081409678, -0.107147694, 0.2069054724, 0.5446614529], [-0.6028384899, 0.434227648, -0.4061562194, -0.3085419559]]], [0, 1, 2, 3])]
INPUT_STATE = [1, 1, 0, 0]
OUTPUT_STATE = [0, 0, 2, 0]
EXPECTED = 0.0131108345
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
