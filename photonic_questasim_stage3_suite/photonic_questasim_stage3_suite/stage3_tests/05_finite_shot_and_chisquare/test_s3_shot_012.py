"""
Stage 3 Test ID : S3_SHOT_012
Pillar          : finite_shots
Domain          : cv_gaussian
Scale / Tag     : shot_cvg_homodyne_100k_2
Sim Calls       : 2
Description     : CV Gaussian 100,000-shot homodyne quadrature sampling mean & variance convergence.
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

TEST_ID = 'S3_SHOT_012'
PILLAR = 'finite_shots'
DOMAIN = 'cv_gaussian'
SCALE_TAG = 'shot_cvg_homodyne_100k_2'
SIM_CALLS = 2
EXPECTED = 0.1633058217
RTOL = 0.0001
ATOL = 1e-05

OPS = [('Displacement', [0.3097, 1.5772], [0]), ('Squeezing', [0.2715, -1.5226], [0])]
SEED = 9212

def evaluate(backend=None, adapter_path=None):
    be = get_backend(backend, adapter_path)
    mu = be.run_cv_gaussian(1, OPS, ("expval_X", 0))
    var = be.run_cv_gaussian(1, OPS, ("var_X", 0))
    assert var > 0.0, "Non-positive quadrature variance!"
    draws = np.random.default_rng(SEED).normal(mu, math.sqrt(var), size=100000)
    est_mean = float(np.mean(draws))
    est_var = float(np.var(draws))
    assert abs(est_mean - mu) < 5.0 * math.sqrt(var / 100000.0), "Homodyne mean outside 5-sigma!"
    assert abs(est_var - var) / var < 0.05, "Homodyne variance outside 5% tolerance!"
    return est_mean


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
