"""
Test ID: LOQC_091
Domain: Discrete-Variable Linear Optics — Quandela Perceval / Boson Sampling / LOQC
Subdomain: boson_sampling_permanents
Description: Boson Sampling 5-mode Haar-random unitary with 2 photons [1, 1, 0, 0, 0] -> [2, 0, 0, 0, 0].
"""
import os
import sys
import numpy as np

ROOT_DIR = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", "..", ".."))
if ROOT_DIR not in sys.path:
    sys.path.insert(0, ROOT_DIR)

from simulator_adapter import get_backend

TEST_ID = 'LOQC_091'
DOMAIN = "dv_loqc"
SUBDOMAIN = 'boson_sampling_permanents'
N_MODES = 5
COMPONENTS = [('Unitary', [[[-0.3384764269, 0.2819986104, 0.3869642707, -0.6289711656, -0.2107612838], [-0.2763464607, 0.2174307364, -0.5453509517, 0.1829221499, -0.3525445572], [0.386970027, 0.737785205, -0.2991902334, -0.2659494279, 0.2879796696], [-0.458404583, 0.2455108922, 0.0885368744, -0.0428083679, 0.1626837835], [0.5132596286, 0.0968971855, 0.3146186149, 0.169600603, -0.1124459929]], [[-0.1087433463, -0.1994288066, 0.1140365506, -0.1832101501, 0.3434775701], [-0.3196349682, 0.0408188121, -0.2768321289, 0.2430108571, 0.4262366452], [0.1967160883, 0.0364096021, -0.1248213105, -0.0183271007, -0.0825341428], [-0.1736369079, 0.4086558515, 0.3199236659, 0.4872825059, -0.3956103119], [-0.0539602528, 0.2223638879, 0.3859283248, 0.3731063948, 0.4962617143]]], [0, 1, 2, 3, 4])]
INPUT_STATE = [1, 1, 0, 0, 0]
OUTPUT_STATE = [2, 0, 0, 0, 0]
EXPECTED = 0.0301557423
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
