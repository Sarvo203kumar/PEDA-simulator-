"""
Stage 2 Test ID : S2_SVA_001
Pillar          : invariants
Domain          : cv_gaussian
Scale / Tag     : cvg_heisenberg_r=0.6
Description     : Heisenberg uncertainty minimum saturation sqrt(Var(X)*Var(P))=1.0 at r=0.6.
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

TEST_ID = 'S2_SVA_001'
PILLAR = 'invariants'
DOMAIN = 'cv_gaussian'
SCALE_TAG = 'cvg_heisenberg_r=0.6'
EXPECTED = 1.0000000000
RTOL = 1e-05
ATOL = 1e-06

N_MODES = 1
OPS = [('Squeezing', [0.6, 0.0], [0]), ('Displacement', [1.391223, -0.285887], [0])]

def evaluate(backend=None, adapter_path=None):
    be = get_backend(backend, adapter_path)
    vx = be.run_cv_gaussian(N_MODES, OPS, ("var_X", 0))
    vp = be.run_cv_gaussian(N_MODES, OPS, ("var_P", 0))
    assert vx > 0 and vp > 0, "Negative quadrature variance violates physicality!"
    prod = math.sqrt(vx * vp)
    assert prod >= 1.0 - 1e-7, f"Heisenberg uncertainty violated: sqrt(Vx*Vp)={prod}"
    return float(prod)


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
