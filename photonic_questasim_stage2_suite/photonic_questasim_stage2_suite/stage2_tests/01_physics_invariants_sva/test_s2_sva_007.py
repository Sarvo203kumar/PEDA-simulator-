"""
Stage 2 Test ID : S2_SVA_007
Pillar          : invariants
Domain          : cv_gaussian
Scale / Tag     : cvg_purity_16m
Description     : 16-mode deep symplectic Gaussian mesh purity invariant Tr(rho^2) = 1.0.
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

TEST_ID = 'S2_SVA_007'
PILLAR = 'invariants'
DOMAIN = 'cv_gaussian'
SCALE_TAG = 'cvg_purity_16m'
EXPECTED = 1.0000000000
RTOL = 1e-05
ATOL = 1e-06

N_MODES = 16
OPS = [('Displacement', [0.145407, -2.776706], [0]), ('Squeezing', [0.294701, 1.349385], [0]), ('Displacement', [0.332974, 2.374294], [1]), ('Squeezing', [0.187155, 0.47927], [1]), ('Displacement', [0.200807, -2.794238], [2]), ('Squeezing', [0.34909, 1.183409], [2]), ('Displacement', [0.103754, 1.17695], [3]), ('Squeezing', [0.389099, 0.031634], [3]), ('Displacement', [0.529524, -0.070659], [4]), ('Squeezing', [0.108616, 3.069463], [4]), ('Displacement', [0.128869, -1.342875], [5]), ('Squeezing', [0.220538, 2.83157], [5]), ('Displacement', [0.421626, -0.283747], [6]), ('Squeezing', [0.406825, 2.037625], [6]), ('Displacement', [0.22608, 2.188151], [7]), ('Squeezing', [0.112556, -0.997904], [7]), ('Displacement', [0.330236, 2.423694], [8]), ('Squeezing', [0.585622, 3.051756], [8]), ('Displacement', [0.205256, -0.147803], [9]), ('Squeezing', [0.267334, 2.971412], [9]), ('Displacement', [0.192622, 0.214807], [10]), ('Squeezing', [0.296203, -0.867654], [10]), ('Displacement', [0.286871, 0.821201], [11]), ('Squeezing', [0.472734, 2.386054], [11]), ('Displacement', [0.146824, 1.270214], [12]), ('Squeezing', [0.320726, 1.711052], [12]), ('Displacement', [0.629683, -1.423087], [13]), ('Squeezing', [0.100953, -2.551989], [13]), ('Displacement', [0.57472, 2.53883], [14]), ('Squeezing', [0.317459, -1.499883], [14]), ('Displacement', [0.560348, -1.277939], [15]), ('Squeezing', [0.464937, -0.853181], [15]), ('Beamsplitter', [0.579223, 1.017519], [0, 1]), ('Beamsplitter', [0.918347, -2.750711], [2, 3]), ('Beamsplitter', [0.792904, 2.731625], [4, 5]), ('Beamsplitter', [0.151111, -1.44432], [6, 7]), ('Beamsplitter', [0.417706, 2.718966], [8, 9]), ('Beamsplitter', [1.369521, -1.568834], [10, 11]), ('Beamsplitter', [0.907495, -2.622273], [12, 13]), ('Beamsplitter', [0.645667, 2.872235], [14, 15]), ('TwoModeSqueezing', [0.219705, -2.259892], [0, 15]), ('Beamsplitter', [0.793629, 1.423527], [1, 2]), ('Beamsplitter', [1.087666, 0.311658], [3, 4]), ('Beamsplitter', [1.378861, -1.51867], [5, 6]), ('Beamsplitter', [0.645163, 0.745061], [7, 8]), ('Beamsplitter', [0.991094, -1.601751], [9, 10]), ('Beamsplitter', [1.043675, -1.782714], [11, 12]), ('Beamsplitter', [1.227946, -1.215156], [13, 14]), ('TwoModeSqueezing', [0.168349, 1.71363], [0, 15]), ('Beamsplitter', [0.520142, 1.976345], [0, 1]), ('Beamsplitter', [0.457421, 0.284205], [2, 3]), ('Beamsplitter', [1.39433, 2.915857], [4, 5]), ('Beamsplitter', [0.337888, -0.428933], [6, 7]), ('Beamsplitter', [0.755062, 0.42852], [8, 9]), ('Beamsplitter', [0.351647, 1.771281], [10, 11]), ('Beamsplitter', [1.243362, 0.327022], [12, 13]), ('Beamsplitter', [0.543092, -1.032377], [14, 15]), ('TwoModeSqueezing', [0.129056, -2.195781], [0, 15])]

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
