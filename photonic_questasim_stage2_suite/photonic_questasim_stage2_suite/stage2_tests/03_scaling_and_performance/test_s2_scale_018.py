"""
Stage 2 Test ID : S2_SCALE_018
Pillar          : scaling
Domain          : dv_loqc
Scale / Tag     : scale_loqc_7m_5p
Description     : Boson Sampling permanent stress test: 7 modes, 5 photons (5x5 complex permanent).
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

TEST_ID = 'S2_SCALE_018'
PILLAR = 'scaling'
DOMAIN = 'dv_loqc'
SCALE_TAG = 'scale_loqc_7m_5p'
EXPECTED = 0.0007051968
RTOL = 0.0001
ATOL = 1e-08

N_MODES = 7
COMPONENTS = [('Unitary', [[[-0.54048884, -0.0521643085, 0.0387799991, 0.2400543494, 0.0098774283, -0.3401874246, -0.1240199037], [0.1992956162, 0.4687187524, -0.1891412796, 0.1203097608, -0.0106336087, -0.0779164996, -0.534596534], [-0.0513289416, 0.1215514585, -0.4285053878, 0.252540026, -0.048293019, -0.0390769945, -0.0837219373], [-0.1072129989, 0.0184537039, -0.0464673319, 0.2293776293, 0.6304169031, 0.2938408255, -0.0103015443], [-0.0204274468, 0.1076795378, 0.2265029178, 0.4705139261, -0.3946033004, -0.1831429677, -0.2400856001], [0.3627815756, -0.4361682157, -0.2634817925, -0.2369271197, -0.2414418696, -0.1103160403, -0.1895602666], [-0.1884965267, -0.2172561648, 0.0193680551, -0.0347866636, -0.3754433643, 0.3625032881, -0.0485437785]], [[0.5404972729, 0.2996060701, 0.1372674596, 0.0110177174, 0.0380120909, -0.0755428855, 0.3268000068], [-0.096453796, -0.1917307851, -0.0898624905, 0.2518338881, -0.2713524656, 0.0168281962, 0.4548435617], [-0.2658555125, 0.3498464824, 0.3353927986, -0.4744549172, -0.2111198566, 0.3453660394, -0.1726610932], [0.0998208562, -0.2438806668, 0.3480727731, 0.3128358956, 0.1765244847, 0.348277277, -0.0927178969], [0.1320425732, -0.4258568743, 0.0050823488, -0.0511987176, 0.1516286136, 0.0677833154, -0.4892692834], [0.2689925047, -0.0653579928, 0.5401358336, 0.2404400915, -0.110891124, -0.0594690631, -0.0645956586], [0.1207844723, 0.1393122631, -0.3217314145, 0.2929723075, -0.2428381549, 0.5987626056, 0.0115340313]]], [0, 1, 2, 3, 4, 5, 6])]
INPUT_STATE = [1, 1, 1, 1, 1, 0, 0]
OUTPUT_STATE = [0, 0, 1, 1, 1, 1, 1]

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
