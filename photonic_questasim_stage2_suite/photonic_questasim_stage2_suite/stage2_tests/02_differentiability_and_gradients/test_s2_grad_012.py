"""
Stage 2 Test ID : S2_GRAD_012
Pillar          : gradients
Domain          : cv_fock
Scale / Tag     : fock_grad_crosskerr_kappa
Description     : CV Fock non-Gaussian gradient check for crosskerr_kappa (cutoff=6).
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

TEST_ID = 'S2_GRAD_012'
PILLAR = 'gradients'
DOMAIN = 'cv_fock'
SCALE_TAG = 'fock_grad_crosskerr_kappa'
EXPECTED = -0.0275452842
RTOL = 0.0001
ATOL = 1e-05

N_MODES = 2
CUTOFF = 6
INIT_FOCK = [0, 0]
THETA = 0.687427
MEAS = ('expval_X', 0)

def build_ops(p):
    return [("Displacement", [0.25, 0.2], [0]), ("Displacement", [0.25, -0.3], [1]), ("CrossKerr", [p], [0, 1]), ("Beamsplitter", [0.6, 0.0], [0, 1])]

def evaluate(backend=None, adapter_path=None):
    be = get_backend(backend, adapter_path)
    h1, h2 = 1e-5, 5e-6
    g1 = (be.run_cv_fock(N_MODES, CUTOFF, INIT_FOCK, build_ops(THETA + h1), MEAS) - be.run_cv_fock(N_MODES, CUTOFF, INIT_FOCK, build_ops(THETA - h1), MEAS)) / (2.0 * h1)
    g2 = (be.run_cv_fock(N_MODES, CUTOFF, INIT_FOCK, build_ops(THETA + h2), MEAS) - be.run_cv_fock(N_MODES, CUTOFF, INIT_FOCK, build_ops(THETA - h2), MEAS)) / (2.0 * h2)
    assert abs(g1 - g2) < 1e-4, f"Fock FD gradient did not converge: g1={g1}, g2={g2}"
    return float(g2)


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
