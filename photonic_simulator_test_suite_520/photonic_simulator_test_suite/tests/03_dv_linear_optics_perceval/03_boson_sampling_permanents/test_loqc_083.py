"""
Test ID: LOQC_083
Domain: Discrete-Variable Linear Optics — Quandela Perceval / Boson Sampling / LOQC
Subdomain: boson_sampling_permanents
Description: Boson Sampling 4-mode Haar-random unitary with 2 photons [1, 1, 0, 0] -> [0, 0, 0, 2].
"""
import os
import sys
import numpy as np

ROOT_DIR = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", "..", ".."))
if ROOT_DIR not in sys.path:
    sys.path.insert(0, ROOT_DIR)

from simulator_adapter import get_backend

TEST_ID = 'LOQC_083'
DOMAIN = "dv_loqc"
SUBDOMAIN = 'boson_sampling_permanents'
N_MODES = 4
COMPONENTS = [('Unitary', [[[-0.5978214491, -0.2176224016, 0.0031002766, -0.5507708048], [-0.1143278269, 0.6071846481, 0.227246247, -0.0176166801], [0.1123797236, -0.0113221656, -0.2613115493, 0.0280752239], [-0.2130090856, -0.3776283206, 0.4536141962, 0.4778959805]], [[0.3885904738, 0.2093744559, 0.1615546766, 0.2663677562], [-0.2362366419, 0.1959931195, 0.6866118448, -0.0254532452], [0.5876074181, -0.4028954483, 0.4150126407, -0.4881884373], [0.139441045, 0.4434639169, 0.0672958826, -0.3965359849]]], [0, 1, 2, 3])]
INPUT_STATE = [1, 1, 0, 0]
OUTPUT_STATE = [0, 0, 0, 2]
EXPECTED = 0.0439798507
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
