"""
Stage 3 Test ID : S3_SHOT_019
Pillar          : finite_shots
Domain          : cv_fock
Scale / Tag     : shot_fock_pnr_chi2_4
Sim Calls       : 10
Description     : CV Fock non-Gaussian PNR 20,000-shot Pearson chi-square & TVD verification.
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

TEST_ID = 'S3_SHOT_019'
PILLAR = 'finite_shots'
DOMAIN = 'cv_fock'
SCALE_TAG = 'shot_fock_pnr_chi2_4'
SIM_CALLS = 10
EXPECTED = 0.0035602090
RTOL = 0.001
ATOL = 1e-05

CUTOFF = 10
OPS = [('Displacement', [0.4318, -0.7211], [0]), ('Kerr', [1.0629], [0]), ('Squeezing', [0.2177, 0.2], [0])]
REF_PROBS = [0.783155453, 0.1490245098, 0.0566453872, 0.0063959365, 0.004250076, 0.0002043929, 0.0002934781, 8.095e-06, 2.18032e-05, 8.684e-07]
SHOTS = 20000
SEED = 9319

def evaluate(backend=None, adapter_path=None):
    be = get_backend(backend, adapter_path)
    probs = np.array([be.run_cv_fock(1, CUTOFF, [0], OPS, ("fock_prob", [n])) for n in range(CUTOFF)], dtype=float)
    assert abs(float(np.sum(probs)) - 1.0) < 1e-4, f"Fock PNR distribution norm loss: {np.sum(probs)}"
    probs = np.clip(probs, 0.0, 1.0); probs /= np.sum(probs)
    counts = np.random.default_rng(SEED).multinomial(SHOTS, probs)
    ref_p = np.array(REF_PROBS, dtype=float)
    exp_c = ref_p * SHOTS
    mask = exp_c >= 5.0
    chi2_red = float(np.sum(((counts[mask] - exp_c[mask]) ** 2) / exp_c[mask]) / max(int(np.sum(mask)) - 1, 1))
    assert chi2_red < 3.5, f"Fock PNR chi2/dof failed: {chi2_red:.3f}"
    return float(0.5 * np.sum(np.abs(counts / float(SHOTS) - ref_p)))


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
