"""
Stage 3 Test ID : S3_TRAIN_017
Pillar          : variational_training
Domain          : cv_gaussian
Scale / Tag     : train_loop_cvg_target_quadX
Sim Calls       : 42
Description     : CV Gaussian 10-step closed-loop training of Displacement(r,phi) toward target <X>=2.0.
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

TEST_ID = 'S3_TRAIN_017'
PILLAR = 'variational_training'
DOMAIN = 'cv_gaussian'
SCALE_TAG = 'train_loop_cvg_target_quadX'
SIM_CALLS = 42
EXPECTED = 0.0000000132
RTOL = 0.0001
ATOL = 1e-05

def evaluate(backend=None, adapter_path=None):
    be = get_backend(backend, adapter_path)
    th = [0.2, 0.8]
    h = 1e-5; lr = 0.08
    loss = lambda t: (be.run_cv_gaussian(1, [("Displacement", [t[0], t[1]], [0])], ("expval_X", 0)) - 2.0) ** 2
    l0 = loss(th)
    for _ in range(10):
        g0 = (loss([th[0]+h, th[1]]) - loss([th[0]-h, th[1]])) / (2*h)
        g1 = (loss([th[0], th[1]+h]) - loss([th[0], th[1]-h])) / (2*h)
        th = [th[0] - lr*g0, th[1] - lr*g1]
    lf = loss(th)
    assert lf < l0 * 0.25, f"CVG training failed to converge: {l0} -> {lf}"
    return float(lf)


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
