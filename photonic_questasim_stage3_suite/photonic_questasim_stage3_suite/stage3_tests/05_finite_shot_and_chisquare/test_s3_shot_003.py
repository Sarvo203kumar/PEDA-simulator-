"""
Stage 3 Test ID : S3_SHOT_003
Pillar          : finite_shots
Domain          : qubit
Scale / Tag     : shot_qubit_3q_chi2_3
Sim Calls       : 8
Description     : 3-qubit 20,000-shot Pearson chi-square goodness-of-fit & TVD verification.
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

TEST_ID = 'S3_SHOT_003'
PILLAR = 'finite_shots'
DOMAIN = 'qubit'
SCALE_TAG = 'shot_qubit_3q_chi2_3'
SIM_CALLS = 8
EXPECTED = 0.0053969727
RTOL = 0.001
ATOL = 1e-05

N_WIRES = 3
OPS = [('RY', [0.7], [0]), ('RY', [1.0], [1]), ('RY', [1.3], [2]), ('CNOT', [], [0, 1]), ('CNOT', [], [1, 2])]
BITSTRINGS = ['000', '001', '010', '011', '100', '101', '110', '111']
REF_PROBS = [0.4306945953, 0.2489030273, 0.074284215, 0.128539256, 0.0171273163, 0.0098980598, 0.0331652835, 0.0573882468]
SHOTS = 20000
SEED = 9003

def evaluate(backend=None, adapter_path=None):
    be = get_backend(backend, adapter_path)
    probs = np.array([be.run_qubit(N_WIRES, OPS, ("prob_bitstring", bs)) for bs in BITSTRINGS], dtype=float)
    assert abs(float(np.sum(probs)) - 1.0) < 1e-6, f"Probabilities do not sum to 1: {np.sum(probs)}"
    probs = np.clip(probs, 0.0, 1.0)
    probs /= np.sum(probs)
    srng = np.random.default_rng(SEED)
    counts = srng.multinomial(SHOTS, probs)
    p_hat = counts / float(SHOTS)
    ref_p = np.array(REF_PROBS, dtype=float)
    exp_c = ref_p * SHOTS
    mask = exp_c >= 5.0
    chi2_red = float(np.sum(((counts[mask] - exp_c[mask]) ** 2) / exp_c[mask]) / max(int(np.sum(mask)) - 1, 1))
    assert chi2_red < 3.5, f"Pearson chi2/dof too high: {chi2_red:.3f}"
    return float(0.5 * np.sum(np.abs(p_hat - ref_p)))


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
