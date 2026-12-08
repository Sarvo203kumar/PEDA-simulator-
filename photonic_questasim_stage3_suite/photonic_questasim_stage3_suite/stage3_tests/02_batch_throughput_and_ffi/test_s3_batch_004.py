"""
Stage 3 Test ID : S3_BATCH_004
Pillar          : batch_throughput
Domain          : cv_gaussian
Scale / Tag     : batch_cvg_2m_x200
Sim Calls       : 201
Description     : CV Gaussian 200-call burst throughput & zero-leakage determinism check (batch_cvg_2m_x200).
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

TEST_ID = 'S3_BATCH_004'
PILLAR = 'batch_throughput'
DOMAIN = 'cv_gaussian'
SCALE_TAG = 'batch_cvg_2m_x200'
SIM_CALLS = 201
EXPECTED = 0.2240407524
RTOL = 0.0001
ATOL = 1e-06

PHIS = [-3.141593, -3.110177, -3.078761, -3.047345, -3.015929, -2.984513, -2.953097, -2.921681, -2.890265, -2.858849, -2.827433, -2.796017, -2.764602, -2.733186, -2.70177, -2.670354, -2.638938, -2.607522, -2.576106, -2.54469, -2.513274, -2.481858, -2.450442, -2.419026, -2.38761, -2.356194, -2.324779, -2.293363, -2.261947, -2.230531, -2.199115, -2.167699, -2.136283, -2.104867, -2.073451, -2.042035, -2.010619, -1.979203, -1.947787, -1.916372, -1.884956, -1.85354, -1.822124, -1.790708, -1.759292, -1.727876, -1.69646, -1.665044, -1.633628, -1.602212, -1.570796, -1.53938, -1.507964, -1.476549, -1.445133, -1.413717, -1.382301, -1.350885, -1.319469, -1.288053, -1.256637, -1.225221, -1.193805, -1.162389, -1.130973, -1.099557, -1.068142, -1.036726, -1.00531, -0.973894, -0.942478, -0.911062, -0.879646, -0.84823, -0.816814, -0.785398, -0.753982, -0.722566, -0.69115, -0.659734, -0.628319, -0.596903, -0.565487, -0.534071, -0.502655, -0.471239, -0.439823, -0.408407, -0.376991, -0.345575, -0.314159, -0.282743, -0.251327, -0.219911, -0.188496, -0.15708, -0.125664, -0.094248, -0.062832, -0.031416, 0.0, 0.031416, 0.062832, 0.094248, 0.125664, 0.15708, 0.188496, 0.219911, 0.251327, 0.282743, 0.314159, 0.345575, 0.376991, 0.408407, 0.439823, 0.471239, 0.502655, 0.534071, 0.565487, 0.596903, 0.628319, 0.659734, 0.69115, 0.722566, 0.753982, 0.785398, 0.816814, 0.84823, 0.879646, 0.911062, 0.942478, 0.973894, 1.00531, 1.036726, 1.068142, 1.099557, 1.130973, 1.162389, 1.193805, 1.225221, 1.256637, 1.288053, 1.319469, 1.350885, 1.382301, 1.413717, 1.445133, 1.476549, 1.507964, 1.53938, 1.570796, 1.602212, 1.633628, 1.665044, 1.69646, 1.727876, 1.759292, 1.790708, 1.822124, 1.85354, 1.884956, 1.916372, 1.947787, 1.979203, 2.010619, 2.042035, 2.073451, 2.104867, 2.136283, 2.167699, 2.199115, 2.230531, 2.261947, 2.293363, 2.324779, 2.356194, 2.38761, 2.419026, 2.450442, 2.481858, 2.513274, 2.54469, 2.576106, 2.607522, 2.638938, 2.670354, 2.70177, 2.733186, 2.764602, 2.796017, 2.827433, 2.858849, 2.890265, 2.921681, 2.953097, 2.984513, 3.015929, 3.047345, 3.078761, 3.110177]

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
    # Repeat idx=0 to verify zero DLL state leakage after 200 calls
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
