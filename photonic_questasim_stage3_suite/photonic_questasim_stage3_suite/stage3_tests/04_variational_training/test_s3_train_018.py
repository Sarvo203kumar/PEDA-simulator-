"""
Stage 3 Test ID : S3_TRAIN_018
Pillar          : variational_training
Domain          : cv_gaussian
Scale / Tag     : train_loop_cvg_bs_routing
Sim Calls       : 22
Description     : CV Gaussian 2-mode beamsplitter 10-step closed-loop photon routing optimization.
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

TEST_ID = 'S3_TRAIN_018'
PILLAR = 'variational_training'
DOMAIN = 'cv_gaussian'
SCALE_TAG = 'train_loop_cvg_bs_routing'
SIM_CALLS = 22
EXPECTED = 0.9984564815
RTOL = 0.0001
ATOL = 1e-05

def evaluate(backend=None, adapter_path=None):
    be = get_backend(backend, adapter_path)
    th = 0.3
    h = 1e-5; lr = 0.2
    obj = lambda t: be.run_cv_gaussian(2, [("Displacement", [1.0, 0.0], [0]), ("Beamsplitter", [t, 0.0], [0, 1])], ("mean_photon", 1))
    v0 = obj(th)
    for _ in range(10):
        g = (obj(th + h) - obj(th - h)) / (2*h)
        th += lr * g
    vf = obj(th)
    assert vf > v0 + 0.3, f"CVG routing optimization failed: {v0} -> {vf}"
    return float(vf)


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
