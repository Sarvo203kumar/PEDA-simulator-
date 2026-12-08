"""
Test ID: LOQC_099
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

TEST_ID = 'LOQC_099'
DOMAIN = "dv_loqc"
SUBDOMAIN = 'boson_sampling_permanents'
N_MODES = 5
COMPONENTS = [('Unitary', [[[0.0079539488, -0.0559971418, -0.0251486544, 0.4251599301, 0.506413], [-0.1313966373, -0.4184092799, 0.0150115145, 0.1974645573, 0.2391719587], [-0.2535135874, -0.256190192, 0.1347543752, -0.5289597655, 0.297133818], [-0.7723245861, -0.34819389, 0.0001666984, 0.1723426833, -0.2539309105], [-0.2920385736, 0.3443567016, -0.4965244434, 0.2635173499, -0.2837442437]], [[0.0416539178, 0.0910424922, 0.3970109034, 0.6041291267, 0.1622962229], [0.2818053011, -0.3497594052, -0.7027335973, 0.0984373795, 0.0773141626], [0.2558018256, -0.1049909242, 0.2594882465, 0.0907945002, -0.5760349868], [-0.2578393935, 0.3425777901, 0.0441925718, -0.0061920615, 0.0475477968], [0.1535113067, -0.5072879299, 0.1170794925, 0.1355029611, -0.294393947]]], [0, 1, 2, 3, 4])]
INPUT_STATE = [1, 1, 0, 0, 0]
OUTPUT_STATE = [2, 0, 0, 0, 0]
EXPECTED = 0.0000410894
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
