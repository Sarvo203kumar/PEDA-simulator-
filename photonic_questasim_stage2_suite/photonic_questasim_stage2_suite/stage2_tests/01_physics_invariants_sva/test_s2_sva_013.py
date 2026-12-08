"""
Stage 2 Test ID : S2_SVA_013
Pillar          : invariants
Domain          : cv_fock
Scale / Tag     : fock_n_conserve_2_2
Description     : CV Fock total photon-number conservation <n0>+<n1> = 4 across BS + CrossKerr.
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

TEST_ID = 'S2_SVA_013'
PILLAR = 'invariants'
DOMAIN = 'cv_fock'
SCALE_TAG = 'fock_n_conserve_2_2'
EXPECTED = 4.0000000000
RTOL = 1e-05
ATOL = 1e-06

N_MODES = 2
CUTOFF = 7
INIT_FOCK = [2, 2]
OPS = [('Beamsplitter', [1.223124, 0.099539], [0, 1]), ('Rotation', [1.156936], [0]), ('CrossKerr', [1.340854], [0, 1]), ('Beamsplitter', [0.622344, -0.5068], [0, 1])]

def evaluate(backend=None, adapter_path=None):
    be = get_backend(backend, adapter_path)
    n0 = be.run_cv_fock(N_MODES, CUTOFF, INIT_FOCK, OPS, ("mean_photon", 0))
    n1 = be.run_cv_fock(N_MODES, CUTOFF, INIT_FOCK, OPS, ("mean_photon", 1))
    return float(n0 + n1)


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
