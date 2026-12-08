"""
Test ID: CVG_120
Domain: Continuous-Variable Gaussian (CVG) — PennyLane default.gaussian / Strawberry Fields
Subdomain: non_commutativity_and_identities
Description: CV Gaussian non-commutativity check |E(AB) - E(BA)| on 2 mode(s).
"""
import os
import sys
import numpy as np

ROOT_DIR = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", "..", ".."))
if ROOT_DIR not in sys.path:
    sys.path.insert(0, ROOT_DIR)

from simulator_adapter import get_backend

TEST_ID = 'CVG_120'
DOMAIN = "cv_gaussian"
SUBDOMAIN = 'non_commutativity_and_identities'
N_MODES = 2
MODE = 'diff'
OPS_A = [('Displacement', [0.853497, -0.636294], [0]), ('Beamsplitter', [0.574521, -0.341553], [0, 1]), ('Squeezing', [0.491756, -0.737336], [0])]
OPS_B = [('Displacement', [0.853497, -0.636294], [0]), ('Squeezing', [0.491756, -0.737336], [0]), ('Beamsplitter', [0.574521, -0.341553], [0, 1])]
MEASUREMENT = ('mean_photon', 1)
EXPECTED = 0.0227116298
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
