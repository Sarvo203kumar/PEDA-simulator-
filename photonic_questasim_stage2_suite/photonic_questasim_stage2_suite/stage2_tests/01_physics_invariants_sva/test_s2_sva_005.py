"""
Stage 2 Test ID : S2_SVA_005
Pillar          : invariants
Domain          : cv_gaussian
Scale / Tag     : cvg_purity_4m
Description     : 4-mode deep symplectic Gaussian mesh purity invariant Tr(rho^2) = 1.0.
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

TEST_ID = 'S2_SVA_005'
PILLAR = 'invariants'
DOMAIN = 'cv_gaussian'
SCALE_TAG = 'cvg_purity_4m'
EXPECTED = 1.0000000000
RTOL = 1e-05
ATOL = 1e-06

N_MODES = 4
OPS = [('Displacement', [0.334624, -0.777303], [0]), ('Squeezing', [0.394243, 1.65609], [0]), ('Displacement', [0.438083, -2.371], [1]), ('Squeezing', [0.447208, 0.847753], [1]), ('Displacement', [0.242608, 2.415445], [2]), ('Squeezing', [0.32208, 2.298363], [2]), ('Displacement', [0.290148, -1.698082], [3]), ('Squeezing', [0.274113, 1.365968], [3]), ('Beamsplitter', [0.916795, -2.813927], [0, 1]), ('Beamsplitter', [0.359649, -1.191983], [2, 3]), ('TwoModeSqueezing', [0.310669, -1.824752], [0, 3]), ('Beamsplitter', [0.771657, 1.80828], [1, 2]), ('TwoModeSqueezing', [0.132334, -0.724171], [0, 3]), ('Beamsplitter', [0.595424, 2.546732], [0, 1]), ('Beamsplitter', [0.795401, 1.683926], [2, 3]), ('TwoModeSqueezing', [0.364879, 0.164874], [0, 3])]

def evaluate(backend=None, adapter_path=None):
    be = get_backend(backend, adapter_path)
    p = be.run_cv_gaussian(N_MODES, OPS, ("purity", None))
    assert p <= 1.0 + 1e-6, f"Unphysical purity > 1: {p}"
    return float(p)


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
