"""
Stage 2 Test ID : S2_GRAD_019
Pillar          : gradients
Domain          : dv_loqc
Scale / Tag     : loqc_grad_clements4m_2
Description     : DV LOQC variational phase/BS gradient dP/dtheta (loqc_grad_clements4m_2).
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

TEST_ID = 'S2_GRAD_019'
PILLAR = 'gradients'
DOMAIN = 'dv_loqc'
SCALE_TAG = 'loqc_grad_clements4m_2'
EXPECTED = 0.0623303777
RTOL = 0.0001
ATOL = 1e-05

N_MODES = 4
INPUT_STATE = [1, 0, 1, 0]
OUTPUT_STATE = [1, 1, 0, 0]
THETA = 0.618439

def build_comps(p):
    return [("MZI", [0.7, 0.2], [0, 1]), ("MZI", [p, -0.4], [2, 3]), ("MZI", [1.1, 0.5], [1, 2]), ("MZI", [0.8, 0.3], [0, 1])]

def evaluate(backend=None, adapter_path=None):
    be = get_backend(backend, adapter_path)
    h1, h2 = 1e-5, 5e-6
    g1 = (be.run_dv_loqc(N_MODES, build_comps(THETA + h1), INPUT_STATE, OUTPUT_STATE) - be.run_dv_loqc(N_MODES, build_comps(THETA - h1), INPUT_STATE, OUTPUT_STATE)) / (2.0 * h1)
    g2 = (be.run_dv_loqc(N_MODES, build_comps(THETA + h2), INPUT_STATE, OUTPUT_STATE) - be.run_dv_loqc(N_MODES, build_comps(THETA - h2), INPUT_STATE, OUTPUT_STATE)) / (2.0 * h2)
    assert abs(g1 - g2) < 1e-5, f"LOQC FD gradient did not converge: {g1} vs {g2}"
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
