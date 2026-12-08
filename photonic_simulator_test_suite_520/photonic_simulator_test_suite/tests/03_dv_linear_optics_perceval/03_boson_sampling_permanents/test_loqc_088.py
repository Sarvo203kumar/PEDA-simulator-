"""
Test ID: LOQC_088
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

TEST_ID = 'LOQC_088'
DOMAIN = "dv_loqc"
SUBDOMAIN = 'boson_sampling_permanents'
N_MODES = 4
COMPONENTS = [('Unitary', [[[0.4309387709, 0.3871346568, -0.1040958261, 0.0712888848], [0.8018152813, -0.3394839849, 0.0673830714, 0.0987558283], [-0.214539093, 0.017566209, 0.1300992468, 0.4319009547], [-0.1823935236, -0.0369580089, 0.7855208991, -0.1038206781]], [[-0.108530342, -0.5501865958, -0.1259152594, -0.5640582499], [-0.1924417576, 0.1806593982, -0.2618121903, 0.2988852881], [-0.1443350195, -0.6249901967, -0.1748361071, 0.555146061], [-0.1498143764, 0.0851296719, -0.4854757913, -0.2686386787]]], [0, 1, 2, 3])]
INPUT_STATE = [1, 1, 1, 0]
OUTPUT_STATE = [1, 1, 0, 1]
EXPECTED = 0.1194321152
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
