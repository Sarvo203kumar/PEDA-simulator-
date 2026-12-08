"""
Stage 2 Test ID : S2_SCALE_019
Pillar          : scaling
Domain          : dv_loqc
Scale / Tag     : scale_loqc_8m_5p
Description     : Boson Sampling permanent stress test: 8 modes, 5 photons (5x5 complex permanent).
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

TEST_ID = 'S2_SCALE_019'
PILLAR = 'scaling'
DOMAIN = 'dv_loqc'
SCALE_TAG = 'scale_loqc_8m_5p'
EXPECTED = 0.0006789861
RTOL = 0.0001
ATOL = 1e-08

N_MODES = 8
COMPONENTS = [('Unitary', [[[-0.1491696122, 0.1215541896, -0.1323643627, 0.1694350911, -0.3225654127, 0.0870243214, -0.2847587288, -0.2123447029], [0.4206551578, 0.3253395248, 0.1363338253, -0.1095758171, -0.4609428401, -0.1045505414, 0.3509341129, -0.1731623866], [0.2424071431, -0.0556076408, -0.1461315149, -0.3375936709, 0.0980405291, 0.2100437157, 0.1292867152, 0.32449001], [0.0979576856, 0.1839517378, 0.4044405095, -0.2294119437, 0.3278682929, -0.1068574539, 0.0645241432, -0.3170449306], [-0.0802596086, 0.1242178657, 0.4346105824, 0.2349636469, 0.2711328127, -0.2147655259, 0.1665932114, -0.0191575139], [0.288197563, 0.0176242078, -0.0767836395, -0.1605519531, 0.0133422727, 0.3699584217, 0.1501714319, -0.2468620265], [0.0898190363, -0.3215443312, 0.1930390689, 0.4077965006, -0.3513062983, -0.045557165, 0.3044762297, 0.3420683224], [0.183604938, -0.0844388309, -0.037795897, 0.2168762261, 0.2903910709, 0.1397700499, -0.0892202333, 0.110011066]], [[-0.3156719291, 0.2771914381, 0.3302917916, -0.2783370409, -0.3869804931, 0.1699760387, -0.3647437412, 0.064908844], [-0.0698155462, -0.2443997841, 0.0274911015, 0.0061303788, -0.3338501027, 0.0694490913, 0.2894155607, -0.2112613018], [0.2179725187, -0.1559914104, 0.3386493589, -0.1191465661, 0.0089379748, 0.5913482544, -0.1500296519, 0.2325453898], [-0.2832858121, 0.4036234123, 0.0129438617, 0.245222954, 0.0202304975, 0.2166886117, 0.1123532423, 0.3915559588], [0.1205906832, -0.3928647377, 0.4821864964, -0.072109631, -0.0801962055, -0.2581250273, -0.316318043, 0.0810617362], [0.248114824, 0.0753687612, -0.237415333, -0.317577883, -0.1147125633, -0.4682508961, -0.2104699797, 0.4040305329], [0.1086023152, 0.4169835385, 0.1757750317, -0.000786868, 0.0435004916, -0.0644235343, 0.1977567673, 0.2967389339], [-0.5300751569, -0.2418201948, 0.0320225087, -0.4903794593, 0.0419277035, -0.0309017983, 0.4341826191, 0.1207833751]]], [0, 1, 2, 3, 4, 5, 6, 7])]
INPUT_STATE = [1, 1, 1, 1, 1, 0, 0, 0]
OUTPUT_STATE = [0, 0, 0, 1, 1, 1, 1, 1]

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
