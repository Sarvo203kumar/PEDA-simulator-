"""
Stage 3 Test ID : S3_NOISE_017
Pillar          : noise_and_mixed
Domain          : cv_fock
Scale / Tag     : noise_fock_kerr_loss_0.5dB
Sim Calls       : 1
Description     : Non-Gaussian Kerr state decoherence under 0.5 dB photon loss (meas=mean_photon).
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

TEST_ID = 'S3_NOISE_017'
PILLAR = 'noise_and_mixed'
DOMAIN = 'cv_fock'
SCALE_TAG = 'noise_fock_kerr_loss_0.5dB'
SIM_CALLS = 1
EXPECTED = 0.1804783133
RTOL = 0.0001
ATOL = 1e-06

OPS = [('Displacement', [0.45, 0.3], [0]), ('Kerr', [1.1], [0]), ('Beamsplitter', [0.33606124, 0.0], [0, 1])]
MEAS = ('mean_photon', 0)

def evaluate(backend=None, adapter_path=None):
    return float(get_backend(backend, adapter_path).run_cv_fock(2, 7, [0, 0], OPS, MEAS))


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
