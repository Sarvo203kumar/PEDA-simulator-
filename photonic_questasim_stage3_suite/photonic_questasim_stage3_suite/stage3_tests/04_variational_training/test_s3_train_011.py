"""
Stage 3 Test ID : S3_TRAIN_011
Pillar          : variational_training
Domain          : cv_fock
Scale / Tag     : gradvec_fock_1m_8p
Sim Calls       : 16
Description     : CV Fock 1-mode non-Gaussian full 8-parameter gradient vector L2 norm.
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

TEST_ID = 'S3_TRAIN_011'
PILLAR = 'variational_training'
DOMAIN = 'cv_fock'
SCALE_TAG = 'gradvec_fock_1m_8p'
SIM_CALLS = 16
EXPECTED = 1.0404933345
RTOL = 0.0001
ATOL = 1e-05

N_MODES = 1
CUTOFF = 10
INIT_FOCK = [1]
THETA = [0.3, -0.5, 0.15, 0.2, 0.5, 0.12, 0.4, 0.2]
MEAS = ('fock_prob', [2])

def build_ops(th):
    return [("Displacement", [th[0], th[1]], [0]), ("Squeezing", [th[2], th[3]], [0]), ("Kerr", [th[4]], [0]), ("CubicPhase", [th[5]], [0]), ("Rotation", [th[6]], [0]), ("Displacement", [th[7], 0.0], [0])]

def evaluate(backend=None, adapter_path=None):
    be = get_backend(backend, adapter_path)
    h = 1e-5
    grads = []
    for j in range(len(THETA)):
        tp = list(THETA); tp[j] += h
        tm = list(THETA); tm[j] -= h
        grads.append((be.run_cv_fock(N_MODES, CUTOFF, INIT_FOCK, build_ops(tp), MEAS) - be.run_cv_fock(N_MODES, CUTOFF, INIT_FOCK, build_ops(tm), MEAS)) / (2.0 * h))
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
