"""
Test ID: CVG_127
Domain: Continuous-Variable Gaussian (CVG) — PennyLane default.gaussian / Strawberry Fields
Subdomain: non_commutativity_and_identities
Description: CV Gaussian inverse gate cancellation U^dag U = I identity check (mean_photon).
"""
import os
import sys
import numpy as np

ROOT_DIR = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", "..", ".."))
if ROOT_DIR not in sys.path:
    sys.path.insert(0, ROOT_DIR)

from simulator_adapter import get_backend

TEST_ID = 'CVG_127'
DOMAIN = "cv_gaussian"
SUBDOMAIN = 'non_commutativity_and_identities'
N_MODES = 2
MODE = 'single'
OPS_A = [('Displacement', [0.319042, 2.890081], [0]), ('Rotation', [-1.843237], [0]), ('Beamsplitter', [1.066452, -0.660623], [0, 1]), ('Beamsplitter', [-1.066452, -0.660623], [0, 1]), ('Rotation', [1.843237], [0]), ('Displacement', [-0.319042, 2.890081], [0])]
OPS_B = []
MEASUREMENT = ('mean_photon', 0)
EXPECTED = 0.0000000000
RTOL = 1e-4
ATOL = 1e-6


def evaluate(backend=None):
    be = get_backend(backend)
    val_a = be.run_cv_gaussian(N_MODES, OPS_A, MEASUREMENT)
    if MODE == "single":
        return float(val_a)
    val_b = be.run_cv_gaussian(N_MODES, OPS_B, MEASUREMENT)
    return float(abs(val_a - val_b))


def test_case(backend=None):
    actual = evaluate(backend)
    assert np.isclose(actual, EXPECTED, rtol=RTOL, atol=ATOL), (
        f"{TEST_ID} failed: actual={actual:.8f}, expected={EXPECTED:.8f}"
    )


if __name__ == "__main__":
    be_name = sys.argv[1] if len(sys.argv) > 1 else None
    actual = evaluate(be_name)
    ok = np.isclose(actual, EXPECTED, rtol=RTOL, atol=ATOL)
    print(f"[{'PASS' if ok else 'FAIL'}] {TEST_ID} | actual={actual:.8f} | expected={EXPECTED:.8f}")
    sys.exit(0 if ok else 1)
