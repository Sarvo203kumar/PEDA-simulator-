"""
Test ID: LOQC_090
Domain: Discrete-Variable Linear Optics — Quandela Perceval / Boson Sampling / LOQC
Subdomain: boson_sampling_permanents
Description: Boson Sampling 4-mode Haar-random unitary with 3 photons [1, 1, 1, 0] -> [1, 2, 0, 0].
"""
import os
import sys
import numpy as np

ROOT_DIR = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", "..", ".."))
if ROOT_DIR not in sys.path:
    sys.path.insert(0, ROOT_DIR)

from simulator_adapter import get_backend

TEST_ID = 'LOQC_090'
DOMAIN = "dv_loqc"
SUBDOMAIN = 'boson_sampling_permanents'
N_MODES = 4
COMPONENTS = [('Unitary', [[[-0.430452146, 0.034542194, 0.466798925, 0.2927370546], [-0.0747250425, -0.9247848653, -0.135330073, 0.0153221296], [-0.017746623, 0.2526239536, -0.2750861188, 0.405596948], [0.3624654442, 0.0913177822, 0.1306223875, -0.0426478507]], [[-0.341651226, -0.0589297074, 0.355425699, 0.5132210724], [0.1356030014, -0.2410186189, 0.2075786278, 0.032758041], [0.3406569546, -0.0199506692, 0.7081162838, -0.2789463696], [0.6528936224, -0.0972690919, -0.0143167178, 0.6367593661]]], [0, 1, 2, 3])]
INPUT_STATE = [1, 1, 1, 0]
OUTPUT_STATE = [1, 2, 0, 0]
EXPECTED = 0.0044338310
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
