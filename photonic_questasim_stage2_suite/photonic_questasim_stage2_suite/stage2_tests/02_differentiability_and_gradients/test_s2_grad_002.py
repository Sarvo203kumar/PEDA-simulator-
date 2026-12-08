"""
Stage 2 Test ID : S2_GRAD_002
Pillar          : gradients
Domain          : cv_gaussian
Scale / Tag     : cvg_grad_disp_phi
Description     : CV Gaussian differentiability check for disp_phi measuring expval_P.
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

TEST_ID = 'S2_GRAD_002'
PILLAR = 'gradients'
DOMAIN = 'cv_gaussian'
SCALE_TAG = 'cvg_grad_disp_phi'
EXPECTED = 0.3347337129
RTOL = 0.0001
ATOL = 1e-05

N_MODES = 1
THETA = 0.897569
SHIFT = 1.5707963267948966
COEFF = 0.5
MEAS = ('expval_P', 0)

def build_ops(p):
    return [("Displacement", [0.38749, p], [0]), ("Squeezing", [0.3, -0.2], [0]), ("Rotation", [0.5], [0])]

def evaluate(backend=None, adapter_path=None):
    be = get_backend(backend, adapter_path)
    g_shift = COEFF * (be.run_cv_gaussian(N_MODES, build_ops(THETA + SHIFT), MEAS) - be.run_cv_gaussian(N_MODES, build_ops(THETA - SHIFT), MEAS))
    h = 1e-5
    g_fd = (be.run_cv_gaussian(N_MODES, build_ops(THETA + h), MEAS) - be.run_cv_gaussian(N_MODES, build_ops(THETA - h), MEAS)) / (2.0 * h)
    assert abs(g_shift - g_fd) < 1e-5, f"Shift vs FD mismatch: {g_shift} vs {g_fd}"
    return float(g_shift)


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
