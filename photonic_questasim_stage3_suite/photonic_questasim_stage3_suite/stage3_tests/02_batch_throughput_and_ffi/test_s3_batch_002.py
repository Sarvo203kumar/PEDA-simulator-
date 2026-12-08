"""
Stage 3 Test ID : S3_BATCH_002
Pillar          : batch_throughput
Domain          : cv_gaussian
Scale / Tag     : batch_cvg_2m_x100
Sim Calls       : 101
Description     : CV Gaussian 100-call burst throughput & zero-leakage determinism check (batch_cvg_2m_x100).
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

TEST_ID = 'S3_BATCH_002'
PILLAR = 'batch_throughput'
DOMAIN = 'cv_gaussian'
SCALE_TAG = 'batch_cvg_2m_x100'
SIM_CALLS = 101
EXPECTED = 0.2240407524
RTOL = 0.0001
ATOL = 1e-06

PHIS = [-3.141593, -3.078761, -3.015929, -2.953097, -2.890265, -2.827433, -2.764602, -2.70177, -2.638938, -2.576106, -2.513274, -2.450442, -2.38761, -2.324779, -2.261947, -2.199115, -2.136283, -2.073451, -2.010619, -1.947787, -1.884956, -1.822124, -1.759292, -1.69646, -1.633628, -1.570796, -1.507964, -1.445133, -1.382301, -1.319469, -1.256637, -1.193805, -1.130973, -1.068142, -1.00531, -0.942478, -0.879646, -0.816814, -0.753982, -0.69115, -0.628319, -0.565487, -0.502655, -0.439823, -0.376991, -0.314159, -0.251327, -0.188496, -0.125664, -0.062832, 0.0, 0.062832, 0.125664, 0.188496, 0.251327, 0.314159, 0.376991, 0.439823, 0.502655, 0.565487, 0.628319, 0.69115, 0.753982, 0.816814, 0.879646, 0.942478, 1.00531, 1.068142, 1.130973, 1.193805, 1.256637, 1.319469, 1.382301, 1.445133, 1.507964, 1.570796, 1.633628, 1.69646, 1.759292, 1.822124, 1.884956, 1.947787, 2.010619, 2.073451, 2.136283, 2.199115, 2.261947, 2.324779, 2.38761, 2.450442, 2.513274, 2.576106, 2.638938, 2.70177, 2.764602, 2.827433, 2.890265, 2.953097, 3.015929, 3.078761]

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
    # Repeat idx=0 to verify zero DLL state leakage after 100 calls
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
