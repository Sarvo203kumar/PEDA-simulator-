"""
Test ID: LOQC_092
Domain: Discrete-Variable Linear Optics — Quandela Perceval / Boson Sampling / LOQC
Subdomain: boson_sampling_permanents
Description: Boson Sampling 5-mode Haar-random unitary with 3 photons [1, 1, 1, 0, 0] -> [0, 0, 2, 1, 0].
"""
import os
import sys
import numpy as np

ROOT_DIR = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", "..", ".."))
if ROOT_DIR not in sys.path:
    sys.path.insert(0, ROOT_DIR)

from simulator_adapter import get_backend

TEST_ID = 'LOQC_092'
DOMAIN = "dv_loqc"
SUBDOMAIN = 'boson_sampling_permanents'
N_MODES = 5
COMPONENTS = [('Unitary', [[[-0.4136646295, 0.1325399967, -0.7369994088, -0.1679509901, 0.3254543319], [-0.3913805886, -0.579968771, 0.3598140253, -0.1875966553, 0.3875987983], [-0.3109755926, -0.0749538479, 0.0080775955, -0.512427665, -0.5934854158], [-0.0755053135, 0.5769484944, 0.3625072336, -0.5489121633, 0.2047932112], [-0.5827580233, 0.0238720948, 0.115672802, 0.2639253951, -0.3713200534]], [[-0.0678181411, -0.2232130849, -0.0508732962, 0.2199794139, -0.1691630026], [-0.0293164211, 0.2395965293, -0.1419609533, 0.0423468653, -0.339637858], [-0.3735763492, 0.1518526079, 0.2322778303, 0.195550539, 0.1673089847], [0.2668375545, -0.1383390695, 0.1805307996, -0.1623841868, -0.193579682], [0.1321692171, -0.3969689682, -0.2705982908, -0.4338938048, -0.0486567938]]], [0, 1, 2, 3, 4])]
INPUT_STATE = [1, 1, 1, 0, 0]
OUTPUT_STATE = [0, 0, 2, 1, 0]
EXPECTED = 0.0183386760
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
