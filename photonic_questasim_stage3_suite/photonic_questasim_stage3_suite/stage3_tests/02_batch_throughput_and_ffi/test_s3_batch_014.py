"""
Stage 3 Test ID : S3_BATCH_014
Pillar          : batch_throughput
Domain          : dv_loqc
Scale / Tag     : batch_loqc_hom_x200
Sim Calls       : 200
Description     : DV LOQC 200-call burst throughput & sweep determinism check (batch_loqc_hom_x200).
"""
import math
import os
import sys
import time
import numpy as np

ROOT_DIR = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", ".."))
if ROOT_DIR not in sys.path:
    sys.path.insert(0, ROOT_DIR)

from stage3_adapter_loader import get_backend

TEST_ID = 'S3_BATCH_014'
PILLAR = 'batch_throughput'
DOMAIN = 'dv_loqc'
SCALE_TAG = 'batch_loqc_hom_x200'
SIM_CALLS = 200
EXPECTED = 0.4999999962
RTOL = 0.0001
ATOL = 1e-06

THETAS = [0.0, 0.015708, 0.031416, 0.047124, 0.062832, 0.07854, 0.094248, 0.109956, 0.125664, 0.141372, 0.15708, 0.172788, 0.188496, 0.204204, 0.219911, 0.235619, 0.251327, 0.267035, 0.282743, 0.298451, 0.314159, 0.329867, 0.345575, 0.361283, 0.376991, 0.392699, 0.408407, 0.424115, 0.439823, 0.455531, 0.471239, 0.486947, 0.502655, 0.518363, 0.534071, 0.549779, 0.565487, 0.581195, 0.596903, 0.612611, 0.628319, 0.644026, 0.659734, 0.675442, 0.69115, 0.706858, 0.722566, 0.738274, 0.753982, 0.76969, 0.785398, 0.801106, 0.816814, 0.832522, 0.84823, 0.863938, 0.879646, 0.895354, 0.911062, 0.92677, 0.942478, 0.958186, 0.973894, 0.989602, 1.00531, 1.021018, 1.036726, 1.052434, 1.068142, 1.083849, 1.099557, 1.115265, 1.130973, 1.146681, 1.162389, 1.178097, 1.193805, 1.209513, 1.225221, 1.240929, 1.256637, 1.272345, 1.288053, 1.303761, 1.319469, 1.335177, 1.350885, 1.366593, 1.382301, 1.398009, 1.413717, 1.429425, 1.445133, 1.460841, 1.476549, 1.492257, 1.507964, 1.523672, 1.53938, 1.555088, 1.570796, 1.586504, 1.602212, 1.61792, 1.633628, 1.649336, 1.665044, 1.680752, 1.69646, 1.712168, 1.727876, 1.743584, 1.759292, 1.775, 1.790708, 1.806416, 1.822124, 1.837832, 1.85354, 1.869248, 1.884956, 1.900664, 1.916372, 1.932079, 1.947787, 1.963495, 1.979203, 1.994911, 2.010619, 2.026327, 2.042035, 2.057743, 2.073451, 2.089159, 2.104867, 2.120575, 2.136283, 2.151991, 2.167699, 2.183407, 2.199115, 2.214823, 2.230531, 2.246239, 2.261947, 2.277655, 2.293363, 2.309071, 2.324779, 2.340487, 2.356194, 2.371902, 2.38761, 2.403318, 2.419026, 2.434734, 2.450442, 2.46615, 2.481858, 2.497566, 2.513274, 2.528982, 2.54469, 2.560398, 2.576106, 2.591814, 2.607522, 2.62323, 2.638938, 2.654646, 2.670354, 2.686062, 2.70177, 2.717478, 2.733186, 2.748894, 2.764602, 2.780309, 2.796017, 2.811725, 2.827433, 2.843141, 2.858849, 2.874557, 2.890265, 2.905973, 2.921681, 2.937389, 2.953097, 2.968805, 2.984513, 3.000221, 3.015929, 3.031637, 3.047345, 3.063053, 3.078761, 3.094469, 3.110177, 3.125885]

def evaluate(backend=None, adapter_path=None):
    be = get_backend(backend, adapter_path)
    vals = [be.run_dv_loqc(2, [("BS", [th], [0, 1])], [1, 1], [1, 1]) for th in THETAS]
    v0 = be.run_dv_loqc(2, [("BS", [THETAS[0]], [0, 1])], [1, 1], [1, 1])
    assert abs(v0 - vals[0]) < 1e-12, "DV LOQC DLL state leakage detected!"
    return float(sum(vals) / len(vals))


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
