"""
Test ID: LOQC_100
Domain: Discrete-Variable Linear Optics — Quandela Perceval / Boson Sampling / LOQC
Subdomain: boson_sampling_permanents
Description: Boson Sampling 5-mode Haar-random unitary with 3 photons [1, 1, 1, 0, 0] -> [0, 2, 1, 0, 0].
"""
import os
import sys
import numpy as np

ROOT_DIR = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", "..", ".."))
if ROOT_DIR not in sys.path:
    sys.path.insert(0, ROOT_DIR)

from simulator_adapter import get_backend

TEST_ID = 'LOQC_100'
DOMAIN = "dv_loqc"
SUBDOMAIN = 'boson_sampling_permanents'
N_MODES = 5
COMPONENTS = [('Unitary', [[[-0.7981518618, 0.0051249401, -0.0629198571, -0.066821342, -0.4990814254], [0.2123904403, 0.2344788117, 0.1682778141, -0.5955770092, 0.121960157], [0.2692715009, 0.3964902228, -0.368470829, -0.3938952076, -0.506125619], [-0.3218210459, 0.1577214012, 0.5375631665, -0.3097229747, 0.323884958], [-0.1126946216, 0.0969181327, -0.0528104427, -0.1738453253, 0.0519325216]], [[-0.003182378, 0.1038046099, -0.0954165835, 0.2078035476, 0.2057885025], [-0.0636735552, 0.3467444675, -0.4558794849, 0.2730675296, 0.308752787], [0.2685365768, -0.1603270218, 0.2564107253, 0.0140523137, -0.2438041404], [0.2233505704, -0.2892603521, 0.2608126607, 0.2251120116, -0.3598548855], [-0.0548277514, -0.716335349, -0.4353041271, -0.4369186495, 0.2137022863]]], [0, 1, 2, 3, 4])]
INPUT_STATE = [1, 1, 1, 0, 0]
OUTPUT_STATE = [0, 2, 1, 0, 0]
EXPECTED = 0.0003007213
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
