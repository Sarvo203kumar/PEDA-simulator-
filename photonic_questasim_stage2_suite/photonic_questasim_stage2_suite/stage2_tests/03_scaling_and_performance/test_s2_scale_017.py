"""
Stage 2 Test ID : S2_SCALE_017
Pillar          : scaling
Domain          : dv_loqc
Scale / Tag     : scale_loqc_6m_4p
Description     : Boson Sampling permanent stress test: 6 modes, 4 photons (4x4 complex permanent).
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

TEST_ID = 'S2_SCALE_017'
PILLAR = 'scaling'
DOMAIN = 'dv_loqc'
SCALE_TAG = 'scale_loqc_6m_4p'
EXPECTED = 0.0002314426
RTOL = 0.0001
ATOL = 1e-08

N_MODES = 6
COMPONENTS = [('Unitary', [[[-0.068673359, 0.1074403148, 0.1428756014, 0.2525880569, -0.4059109585, -0.2866660706], [-0.0340896285, -0.1098195928, 0.33091976, 0.2802296259, -0.2922549875, 0.1139612053], [0.0131477385, 0.091157622, -0.1234153746, 0.3643963702, 0.4611985143, -0.4522436991], [-0.1015036396, 0.2260351995, -0.2410041562, -0.5975167942, -0.0568468773, 0.0960282484], [-0.3690745455, 0.2250039321, 0.0506140162, -0.1556821035, 0.1397891976, 0.3974260528], [-0.1172846437, -0.0702714813, 0.0787420422, 0.175465091, -0.4452119905, 0.3388556376]], [[-0.7330060303, 0.2328139634, -0.0115116831, 0.2413362117, -0.0015448751, -0.0520287206], [0.4671788439, 0.3833381807, -0.3743653113, 0.2750415096, -0.2493500615, 0.2390899099], [0.1609082921, 0.5362417996, 0.2100361728, -0.1651389482, -0.0901111379, -0.182537923], [0.0284280295, 0.5727771221, 0.1330692188, 0.244781562, 0.2425325718, 0.2138072081], [-0.1708271176, 0.1713226209, -0.2887999561, -0.1734616458, -0.4323759314, -0.4998933681], [0.1491269906, 0.1236888024, 0.7088669117, -0.2483261039, -0.0080057113, -0.1718168833]]], [0, 1, 2, 3, 4, 5])]
INPUT_STATE = [1, 1, 1, 1, 0, 0]
OUTPUT_STATE = [0, 0, 1, 1, 1, 1]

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
