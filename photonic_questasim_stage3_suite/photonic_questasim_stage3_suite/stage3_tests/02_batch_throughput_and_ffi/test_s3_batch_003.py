"""
Stage 3 Test ID : S3_BATCH_003
Pillar          : batch_throughput
Domain          : cv_gaussian
Scale / Tag     : batch_cvg_2m_x150
Sim Calls       : 151
Description     : CV Gaussian 150-call burst throughput & zero-leakage determinism check (batch_cvg_2m_x150).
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

TEST_ID = 'S3_BATCH_003'
PILLAR = 'batch_throughput'
DOMAIN = 'cv_gaussian'
SCALE_TAG = 'batch_cvg_2m_x150'
SIM_CALLS = 151
EXPECTED = 0.2240407524
RTOL = 0.0001
ATOL = 1e-06

PHIS = [-3.141593, -3.099705, -3.057817, -3.015929, -2.974041, -2.932153, -2.890265, -2.848377, -2.806489, -2.764602, -2.722714, -2.680826, -2.638938, -2.59705, -2.555162, -2.513274, -2.471386, -2.429498, -2.38761, -2.345723, -2.303835, -2.261947, -2.220059, -2.178171, -2.136283, -2.094395, -2.052507, -2.010619, -1.968731, -1.926843, -1.884956, -1.843068, -1.80118, -1.759292, -1.717404, -1.675516, -1.633628, -1.59174, -1.549852, -1.507964, -1.466077, -1.424189, -1.382301, -1.340413, -1.298525, -1.256637, -1.214749, -1.172861, -1.130973, -1.089085, -1.047198, -1.00531, -0.963422, -0.921534, -0.879646, -0.837758, -0.79587, -0.753982, -0.712094, -0.670206, -0.628319, -0.586431, -0.544543, -0.502655, -0.460767, -0.418879, -0.376991, -0.335103, -0.293215, -0.251327, -0.20944, -0.167552, -0.125664, -0.083776, -0.041888, 0.0, 0.041888, 0.083776, 0.125664, 0.167552, 0.20944, 0.251327, 0.293215, 0.335103, 0.376991, 0.418879, 0.460767, 0.502655, 0.544543, 0.586431, 0.628319, 0.670206, 0.712094, 0.753982, 0.79587, 0.837758, 0.879646, 0.921534, 0.963422, 1.00531, 1.047198, 1.089085, 1.130973, 1.172861, 1.214749, 1.256637, 1.298525, 1.340413, 1.382301, 1.424189, 1.466077, 1.507964, 1.549852, 1.59174, 1.633628, 1.675516, 1.717404, 1.759292, 1.80118, 1.843068, 1.884956, 1.926843, 1.968731, 2.010619, 2.052507, 2.094395, 2.136283, 2.178171, 2.220059, 2.261947, 2.303835, 2.345723, 2.38761, 2.429498, 2.471386, 2.513274, 2.555162, 2.59705, 2.638938, 2.680826, 2.722714, 2.764602, 2.806489, 2.848377, 2.890265, 2.932153, 2.974041, 3.015929, 3.057817, 3.099705]

def evaluate(backend=None, adapter_path=None):
    be = get_backend(backend, adapter_path)
    acc = 0.0
    first_val = None
    for idx, p in enumerate(PHIS):
        ops = [("Displacement", [0.6, p], [0]), ("Squeezing", [0.35, -p], [1]), ("Beamsplitter", [0.7, p * 0.5], [0, 1])]
        v = be.run_cv_gaussian(2, ops, ("mean_photon", 1))
        if idx == 0:
            first_val = v
        acc += v
    # Repeat idx=0 to verify zero DLL state leakage after 150 calls
    v_chk = be.run_cv_gaussian(2, [("Displacement", [0.6, PHIS[0]], [0]), ("Squeezing", [0.35, -PHIS[0]], [1]), ("Beamsplitter", [0.7, PHIS[0] * 0.5], [0, 1])], ("mean_photon", 1))
    assert abs(v_chk - first_val) < 1e-12, f"DLL state leakage detected: {v_chk} vs {first_val}"
    return float(acc / len(PHIS))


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
