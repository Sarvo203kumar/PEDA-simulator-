"""
Test ID: LOQC_085
Domain: Discrete-Variable Linear Optics — Quandela Perceval / Boson Sampling / LOQC
Subdomain: boson_sampling_permanents
Description: Boson Sampling 4-mode Haar-random unitary with 2 photons [1, 1, 0, 0] -> [1, 0, 1, 0].
"""
import os
import sys
import numpy as np

ROOT_DIR = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", "..", ".."))
if ROOT_DIR not in sys.path:
    sys.path.insert(0, ROOT_DIR)

from simulator_adapter import get_backend

TEST_ID = 'LOQC_085'
DOMAIN = "dv_loqc"
SUBDOMAIN = 'boson_sampling_permanents'
N_MODES = 4
COMPONENTS = [('Unitary', [[[0.207537972, -0.2253905832, 0.3894841267, -0.40384771], [0.1972670321, -0.3398660912, 0.2291097631, 0.2938329693], [0.045159982, 0.1713031937, 0.621497023, 0.1019899077], [-0.1908113189, -0.4547579431, -0.0747429743, -0.2661980152]], [[0.5827072867, -0.4867691194, 0.1096997474, -0.0530115579], [0.0993840223, 0.4270087409, 0.2363412363, -0.6772568434], [-0.3513342453, 0.0236662219, 0.5734319913, 0.3451596881], [-0.6377339626, -0.4215445689, 0.085148731, -0.2977979536]]], [0, 1, 2, 3])]
INPUT_STATE = [1, 1, 0, 0]
OUTPUT_STATE = [1, 0, 1, 0]
EXPECTED = 0.0516431273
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
