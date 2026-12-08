"""
Test ID: LOQC_095
Domain: Discrete-Variable Linear Optics — Quandela Perceval / Boson Sampling / LOQC
Subdomain: boson_sampling_permanents
Description: Boson Sampling 5-mode Haar-random unitary with 2 photons [1, 1, 0, 0, 0] -> [0, 0, 0, 2, 0].
"""
import os
import sys
import numpy as np

ROOT_DIR = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", "..", ".."))
if ROOT_DIR not in sys.path:
    sys.path.insert(0, ROOT_DIR)

from simulator_adapter import get_backend

TEST_ID = 'LOQC_095'
DOMAIN = "dv_loqc"
SUBDOMAIN = 'boson_sampling_permanents'
N_MODES = 5
COMPONENTS = [('Unitary', [[[-0.442656981, -0.5113141424, 0.5271867891, -0.2159849912, 0.1745571079], [-0.1782958989, 0.1161171023, 0.0499850413, -0.0805890871, 0.0307280239], [0.0729269209, -0.0217356008, -0.2017875844, -0.2311244058, 0.1524570564], [0.019572791, -0.3980969659, -0.4278079174, 0.1218698409, -0.4128722949], [-0.2490611255, -0.4646218024, -0.3652554095, 0.3783687068, -0.0019537212]], [[0.3092737754, 0.1614762844, -0.1953688087, -0.1349760824, -0.0972350825], [-0.7526472522, 0.432201728, -0.2180034237, -0.1251042824, -0.3582419295], [0.201322687, -0.1212598866, 0.419290889, -0.0936635616, -0.7981333578], [0.026813334, -0.0117170736, -0.1698655044, -0.6656375394, 0.0040545415], [-0.0339788436, 0.3500477717, 0.2684634504, 0.4997063482, -0.0070614566]]], [0, 1, 2, 3, 4])]
INPUT_STATE = [1, 1, 0, 0, 0]
OUTPUT_STATE = [0, 0, 0, 2, 0]
EXPECTED = 0.0003496107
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
