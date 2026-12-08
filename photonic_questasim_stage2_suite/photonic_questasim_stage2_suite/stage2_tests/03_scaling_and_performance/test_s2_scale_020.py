"""
Stage 2 Test ID : S2_SCALE_020
Pillar          : scaling
Domain          : dv_loqc
Scale / Tag     : scale_loqc_8m_6p
Description     : Boson Sampling permanent stress test: 8 modes, 6 photons (6x6 complex permanent).
"""
import math
import os
import sys
import time
import numpy as np

ROOT_DIR = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", ".."))
if ROOT_DIR not in sys.path:
    sys.path.insert(0, ROOT_DIR)

from stage2_adapter_loader import get_backend

TEST_ID = 'S2_SCALE_020'
PILLAR = 'scaling'
DOMAIN = 'dv_loqc'
SCALE_TAG = 'scale_loqc_8m_6p'
EXPECTED = 0.0000352573
RTOL = 0.0001
ATOL = 1e-08

N_MODES = 8
COMPONENTS = [('Unitary', [[[-0.2066740926, 0.066405765, -0.383144219, 0.0679289895, 0.0213551437, 0.1378818587, 0.2265959046, 0.0007332945], [-0.1146288215, 0.1945702827, 0.137821173, 0.6026696119, -0.037350813, 0.00609726, 0.1828193051, -0.0081291789], [0.2851104799, -0.1234618502, 0.0829371827, -0.0922012972, 0.3320445648, -0.0176098503, 0.0848671961, 0.0638342099], [0.0113832023, 0.4092200042, -0.1184681975, -0.1542463127, -0.0368575666, -0.1104585456, 0.1203630353, 0.1841079919], [0.2766274009, 0.2703087555, -0.0333043626, 0.2507376178, -0.3137641091, -0.1321353199, 0.3742036137, -0.13818762], [0.6586597682, 0.2873574073, -0.2212102598, -0.1829831229, -0.0296623734, -0.1419601919, -0.065341196, -0.0237332726], [0.1534982022, 0.154672828, -0.0320814612, 0.4020810244, 0.3494168829, 0.1452831522, -0.2047519777, -0.2164383572], [0.3530350969, 0.0384319207, 0.0542811938, 0.278900797, -0.0274781843, -0.1050632618, -0.268999879, -0.0966464046]], [[0.1136376059, -0.286857106, -0.6237618337, 0.2520686869, 0.2767370814, 0.3134869904, -0.025402888, 0.0856025575], [-0.2765047232, 0.0694180063, -0.0183848872, 0.362355348, 0.0858784228, -0.5058241762, -0.1865395587, 0.144681472], [-0.1677858459, 0.2894657919, -0.3886081507, -0.0466060522, -0.398284509, 0.1048244611, -0.5436772025, 0.1895099237], [0.0228512659, 0.3506808497, 0.3277940311, -0.0426697215, 0.4251185179, 0.2548453676, -0.2110797088, 0.4578698057], [0.0651301806, -0.1509569028, 0.2133133821, 0.0361047417, -0.2505650553, 0.3849267465, -0.2488092402, -0.4058405339], [-0.0343768951, -0.1545593414, -0.2343455823, -0.1371076614, 0.2701524472, -0.4333932115, 0.0350998652, -0.1203336637], [-0.196205174, 0.4316514393, -0.0997261887, -0.1242187935, 0.1731713827, 0.3133766022, 0.3426429665, -0.2491093714], [0.2054623647, -0.2590639626, 0.0320296651, 0.1723652629, -0.2743965755, 0.1855063529, 0.2807765552, 0.6091437748]]], [0, 1, 2, 3, 4, 5, 6, 7])]
INPUT_STATE = [1, 1, 1, 1, 1, 1, 0, 0]
OUTPUT_STATE = [0, 0, 1, 1, 1, 1, 1, 1]

def evaluate(backend=None, adapter_path=None):
    be = get_backend(backend, adapter_path)
    return float(be.run_dv_loqc(N_MODES, COMPONENTS, INPUT_STATE, OUTPUT_STATE))


def test_case(backend=None, adapter_path=None):
    actual = evaluate(backend=backend, adapter_path=adapter_path)
    assert np.isfinite(actual), f"{TEST_ID}: non-finite output {actual}"
    assert np.isclose(actual, EXPECTED, rtol=RTOL, atol=ATOL), (
        f"{TEST_ID} failed: actual={actual:.10f}, expected={EXPECTED:.10f}, err={abs(actual-EXPECTED):.3e}"
    )


if __name__ == "__main__":
    be_name = sys.argv[1] if len(sys.argv) > 1 else None
    t_s = time.perf_counter()
    actual = evaluate(backend=be_name)
    dt_ms = (time.perf_counter() - t_s) * 1000.0
    ok = bool(np.isfinite(actual) and np.isclose(actual, EXPECTED, rtol=RTOL, atol=ATOL))
    print(f"[{'PASS' if ok else 'FAIL'}] {TEST_ID} ({SCALE_TAG}) | actual={actual:.8f} | expected={EXPECTED:.8f} | {dt_ms:.2f} ms")
    sys.exit(0 if ok else 1)
