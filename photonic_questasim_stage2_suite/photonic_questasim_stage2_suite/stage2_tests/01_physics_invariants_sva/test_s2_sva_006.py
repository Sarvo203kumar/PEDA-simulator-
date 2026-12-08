"""
Stage 2 Test ID : S2_SVA_006
Pillar          : invariants
Domain          : cv_gaussian
Scale / Tag     : cvg_purity_8m
Description     : 8-mode deep symplectic Gaussian mesh purity invariant Tr(rho^2) = 1.0.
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

TEST_ID = 'S2_SVA_006'
PILLAR = 'invariants'
DOMAIN = 'cv_gaussian'
SCALE_TAG = 'cvg_purity_8m'
EXPECTED = 1.0000000000
RTOL = 1e-05
ATOL = 1e-06

N_MODES = 8
OPS = [('Displacement', [0.533178, 2.370442], [0]), ('Squeezing', [0.342165, 2.642966], [0]), ('Displacement', [0.496545, 1.753484], [1]), ('Squeezing', [0.328006, 3.09005], [1]), ('Displacement', [0.676905, 1.047109], [2]), ('Squeezing', [0.222652, -3.07549], [2]), ('Displacement', [0.17518, -2.010277], [3]), ('Squeezing', [0.171231, 3.125616], [3]), ('Displacement', [0.416601, 1.399538], [4]), ('Squeezing', [0.184679, -0.350903], [4]), ('Displacement', [0.572348, -2.191047], [5]), ('Squeezing', [0.596798, -1.014869], [5]), ('Displacement', [0.415486, -0.59317], [6]), ('Squeezing', [0.508212, -0.211302], [6]), ('Displacement', [0.358596, -1.341861], [7]), ('Squeezing', [0.114043, 1.729254], [7]), ('Beamsplitter', [0.315185, -0.778902], [0, 1]), ('Beamsplitter', [0.564641, 2.23733], [2, 3]), ('Beamsplitter', [0.348494, -1.130491], [4, 5]), ('Beamsplitter', [1.286303, -0.245711], [6, 7]), ('TwoModeSqueezing', [0.206381, 2.396018], [0, 7]), ('Beamsplitter', [0.224216, -0.481889], [1, 2]), ('Beamsplitter', [1.087625, -2.158862], [3, 4]), ('Beamsplitter', [1.26572, 1.613672], [5, 6]), ('TwoModeSqueezing', [0.292697, 2.712694], [0, 7]), ('Beamsplitter', [0.323142, 3.050306], [0, 1]), ('Beamsplitter', [0.703986, 0.128302], [2, 3]), ('Beamsplitter', [0.156431, 1.180969], [4, 5]), ('Beamsplitter', [0.472781, -3.068579], [6, 7]), ('TwoModeSqueezing', [0.23796, -1.687927], [0, 7])]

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
