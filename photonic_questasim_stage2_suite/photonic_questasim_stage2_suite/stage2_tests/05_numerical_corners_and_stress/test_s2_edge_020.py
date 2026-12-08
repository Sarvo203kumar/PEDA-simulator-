"""
Stage 2 Test ID : S2_EDGE_020
Pillar          : corners
Domain          : cv_fock
Scale / Tag     : edge_cross_engine_cvg_fock_2m
Description     : Cross-engine parity check |E_cv_gaussian - E_cv_fock| < 1e-6 on 2-mode Gaussian circuit.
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

TEST_ID = 'S2_EDGE_020'
PILLAR = 'corners'
DOMAIN = 'cv_fock'
SCALE_TAG = 'edge_cross_engine_cvg_fock_2m'
EXPECTED = 0.0000000000
RTOL = 0.0001
ATOL = 1e-05

N_MODES = 2
CUTOFF = 10
INIT_FOCK = [0, 0]
OPS = [('Displacement', [0.3, 0.2], [0]), ('Displacement', [0.25, -0.4], [1]), ('Beamsplitter', [0.65, 0.45], [0, 1])]
MEAS = ('expval_X', 1)

def evaluate(backend=None, adapter_path=None):
    be = get_backend(backend, adapter_path)
    v_cvg = be.run_cv_gaussian(N_MODES, OPS, MEAS)
    v_fock = be.run_cv_fock(N_MODES, CUTOFF, INIT_FOCK, OPS, MEAS)
    return float(abs(v_cvg - v_fock))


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
