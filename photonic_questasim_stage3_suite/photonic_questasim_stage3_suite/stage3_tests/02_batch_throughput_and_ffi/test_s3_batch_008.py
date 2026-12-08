"""
Stage 3 Test ID : S3_BATCH_008
Pillar          : batch_throughput
Domain          : cv_fock
Scale / Tag     : batch_fock_1m_x60
Sim Calls       : 60
Description     : CV Fock 60-call burst sweep throughput & determinism check (batch_fock_1m_x60).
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

TEST_ID = 'S3_BATCH_008'
PILLAR = 'batch_throughput'
DOMAIN = 'cv_fock'
SCALE_TAG = 'batch_fock_1m_x60'
SIM_CALLS = 60
EXPECTED = 0.7586970197
RTOL = 0.0001
ATOL = 1e-06

KAPPAS = [0.1, 0.125, 0.15, 0.175, 0.2, 0.225, 0.25, 0.275, 0.3, 0.325, 0.35, 0.375, 0.4, 0.425, 0.45, 0.475, 0.5, 0.525, 0.55, 0.575, 0.6, 0.625, 0.65, 0.675, 0.7, 0.725, 0.75, 0.775, 0.8, 0.825, 0.85, 0.875, 0.9, 0.925, 0.95, 0.975, 1.0, 1.025, 1.05, 1.075, 1.1, 1.125, 1.15, 1.175, 1.2, 1.225, 1.25, 1.275, 1.3, 1.325, 1.35, 1.375, 1.4, 1.425, 1.45, 1.475, 1.5, 1.525, 1.55, 1.575]

def evaluate(backend=None, adapter_path=None):
    be = get_backend(backend, adapter_path)
    vals = [be.run_cv_fock(1, 10, [0], [("Displacement", [0.4, 0.2], [0]), ("Kerr", [kp], [0]), ("Displacement", [0.25, -0.3], [0])], ("expval_X", 0)) for kp in KAPPAS]
    v0_chk = be.run_cv_fock(1, 10, [0], [("Displacement", [0.4, 0.2], [0]), ("Kerr", [KAPPAS[0]], [0]), ("Displacement", [0.25, -0.3], [0])], ("expval_X", 0))
    assert abs(v0_chk - vals[0]) < 1e-12, "CV Fock DLL state leakage detected!"
    return float(sum(vals) / len(vals))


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
