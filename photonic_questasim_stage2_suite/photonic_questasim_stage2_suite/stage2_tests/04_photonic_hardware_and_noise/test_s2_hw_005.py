"""
Stage 2 Test ID : S2_HW_005
Pillar          : hardware
Domain          : cv_fock
Scale / Tag     : hw_loss_fock_3p_10.0dB
Description     : Waveguide 10.0 dB insertion loss on |3> Fock state survival P = eta^3.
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

TEST_ID = 'S2_HW_005'
PILLAR = 'hardware'
DOMAIN = 'cv_fock'
SCALE_TAG = 'hw_loss_fock_3p_10.0dB'
EXPECTED = 0.0010000000
RTOL = 0.0001
ATOL = 1e-06

N_MODES = 2
CUTOFF = 6
INIT_FOCK = [3, 0]
OPS = [('Beamsplitter', [1.24904577, 0.0], [0, 1])]

def evaluate(backend=None, adapter_path=None):
    be = get_backend(backend, adapter_path)
    return float(be.run_cv_fock(N_MODES, CUTOFF, INIT_FOCK, OPS, ("fock_prob", [3, 0])))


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
