"""
Test ID: LOQC_093
Domain: Discrete-Variable Linear Optics — Quandela Perceval / Boson Sampling / LOQC
Subdomain: boson_sampling_permanents
Description: Boson Sampling 5-mode Haar-random unitary with 2 photons [1, 1, 0, 0, 0] -> [0, 0, 0, 0, 2].
"""
import os
import sys
import numpy as np

ROOT_DIR = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", "..", ".."))
if ROOT_DIR not in sys.path:
    sys.path.insert(0, ROOT_DIR)

from simulator_adapter import get_backend

TEST_ID = 'LOQC_093'
DOMAIN = "dv_loqc"
SUBDOMAIN = 'boson_sampling_permanents'
N_MODES = 5
COMPONENTS = [('Unitary', [[[0.457772541, 0.1314570237, -0.1421619965, 0.0649956918, -0.5087585858], [-0.3893793094, 0.3898296609, 0.0256119311, 0.6884115265, -0.0967199431], [-0.4041552265, 0.3858025971, -0.5244318823, -0.3341758057, -0.0865671776], [-0.2625263124, -0.3937504708, -0.3731057848, 0.2675972084, -0.0433325976], [0.3534861932, 0.3855239083, 0.1203851231, 0.0484274741, 0.2202599864]], [[-0.1785699362, 0.3189960783, 0.198301481, -0.3586127387, 0.433960005], [-0.2724996222, -0.134388415, -0.1626427168, -0.2910412349, -0.0949815599], [0.0460181472, 0.4986282508, -0.1405936777, 0.0938961307, -0.1195319891], [0.0442287648, -0.0962281617, -0.1852294113, 0.3374728687, 0.6355569847], [0.4140011278, 0.0230518891, -0.6561646472, -0.0150219068, 0.2415792671]]], [0, 1, 2, 3, 4])]
INPUT_STATE = [1, 1, 0, 0, 0]
OUTPUT_STATE = [0, 0, 0, 0, 2]
EXPECTED = 0.0884070033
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
