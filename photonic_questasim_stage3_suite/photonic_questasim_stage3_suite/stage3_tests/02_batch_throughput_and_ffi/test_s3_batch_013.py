"""
Stage 3 Test ID : S3_BATCH_013
Pillar          : batch_throughput
Domain          : dv_loqc
Scale / Tag     : batch_loqc_hom_x150
Sim Calls       : 150
Description     : DV LOQC 150-call burst throughput & sweep determinism check (batch_loqc_hom_x150).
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

TEST_ID = 'S3_BATCH_013'
PILLAR = 'batch_throughput'
DOMAIN = 'dv_loqc'
SCALE_TAG = 'batch_loqc_hom_x150'
SIM_CALLS = 150
EXPECTED = 0.4999999953
RTOL = 0.0001
ATOL = 1e-06

THETAS = [0.0, 0.020944, 0.041888, 0.062832, 0.083776, 0.10472, 0.125664, 0.146608, 0.167552, 0.188496, 0.20944, 0.230383, 0.251327, 0.272271, 0.293215, 0.314159, 0.335103, 0.356047, 0.376991, 0.397935, 0.418879, 0.439823, 0.460767, 0.481711, 0.502655, 0.523599, 0.544543, 0.565487, 0.586431, 0.607375, 0.628319, 0.649262, 0.670206, 0.69115, 0.712094, 0.733038, 0.753982, 0.774926, 0.79587, 0.816814, 0.837758, 0.858702, 0.879646, 0.90059, 0.921534, 0.942478, 0.963422, 0.984366, 1.00531, 1.026254, 1.047198, 1.068142, 1.089085, 1.110029, 1.130973, 1.151917, 1.172861, 1.193805, 1.214749, 1.235693, 1.256637, 1.277581, 1.298525, 1.319469, 1.340413, 1.361357, 1.382301, 1.403245, 1.424189, 1.445133, 1.466077, 1.487021, 1.507964, 1.528908, 1.549852, 1.570796, 1.59174, 1.612684, 1.633628, 1.654572, 1.675516, 1.69646, 1.717404, 1.738348, 1.759292, 1.780236, 1.80118, 1.822124, 1.843068, 1.864012, 1.884956, 1.9059, 1.926843, 1.947787, 1.968731, 1.989675, 2.010619, 2.031563, 2.052507, 2.073451, 2.094395, 2.115339, 2.136283, 2.157227, 2.178171, 2.199115, 2.220059, 2.241003, 2.261947, 2.282891, 2.303835, 2.324779, 2.345723, 2.366666, 2.38761, 2.408554, 2.429498, 2.450442, 2.471386, 2.49233, 2.513274, 2.534218, 2.555162, 2.576106, 2.59705, 2.617994, 2.638938, 2.659882, 2.680826, 2.70177, 2.722714, 2.743658, 2.764602, 2.785545, 2.806489, 2.827433, 2.848377, 2.869321, 2.890265, 2.911209, 2.932153, 2.953097, 2.974041, 2.994985, 3.015929, 3.036873, 3.057817, 3.078761, 3.099705, 3.120649]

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
