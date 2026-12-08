"""
Stage 3 Test ID : S3_TRAIN_008
Pillar          : variational_training
Domain          : cv_gaussian
Scale / Tag     : gradvec_cvg_4m_16p
Sim Calls       : 32
Description     : 4-mode CV Gaussian QNN full 16-parameter gradient vector L2 norm.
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

TEST_ID = 'S3_TRAIN_008'
PILLAR = 'variational_training'
DOMAIN = 'cv_gaussian'
SCALE_TAG = 'gradvec_cvg_4m_16p'
SIM_CALLS = 32
EXPECTED = 1.3470245726
RTOL = 0.0001
ATOL = 1e-05

N_MODES = 4
THETA = [0.2913, -0.1105, 0.2442, 0.6574, 0.265, 1.242, 0.2291, 0.4729, 0.5387, 0.8087, 0.3848, 0.576, 0.6743, 0.8938, 0.3069, 0.566]
MEAS = ('mean_photon', 3)

def build_ops(th):
    o = []
    for m in range(N_MODES):
        o.append(("Displacement", [th[4*m], th[4*m+1]], [m]))
        o.append(("Squeezing", [th[4*m+2], 0.2], [m]))
    for m in range(N_MODES):
        o.append(("Beamsplitter", [th[4*m+3], 0.1], [m, (m + 1) % N_MODES]))
    return o

def evaluate(backend=None, adapter_path=None):
    be = get_backend(backend, adapter_path)
    h = 1e-5
    grads = []
    for j in range(len(THETA)):
        tp = list(THETA); tp[j] += h
        tm = list(THETA); tm[j] -= h
        grads.append((be.run_cv_gaussian(N_MODES, build_ops(tp), MEAS) - be.run_cv_gaussian(N_MODES, build_ops(tm), MEAS)) / (2.0 * h))
    return float(np.linalg.norm(grads))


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
