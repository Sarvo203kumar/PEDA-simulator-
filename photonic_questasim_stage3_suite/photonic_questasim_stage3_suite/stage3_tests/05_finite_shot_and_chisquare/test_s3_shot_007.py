"""
Stage 3 Test ID : S3_SHOT_007
Pillar          : finite_shots
Domain          : dv_loqc
Scale / Tag     : shot_loqc_3m_2p_chi2_2
Sim Calls       : 6
Description     : 3-mode 2-photon Boson Sampling 20,000-shot Pearson chi-square & TVD check.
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

TEST_ID = 'S3_SHOT_007'
PILLAR = 'finite_shots'
DOMAIN = 'dv_loqc'
SCALE_TAG = 'shot_loqc_3m_2p_chi2_2'
SIM_CALLS = 6
EXPECTED = 0.0045838664
RTOL = 0.001
ATOL = 1e-05

N_MODES = 3
COMPONENTS = [('Unitary', [[[-0.7556165033, -0.1652012127, 0.5084549743], [-0.1834095324, 0.5156090405, -0.4360825336], [0.4171647808, 0.4881494024, 0.6825544554]], [[0.3324539356, -0.1288708723, -0.1268561283], [0.2575875301, -0.6658689122, 0.02464834], [0.210953156, -0.092611703, 0.2621544591]]], [0, 1, 2])]
IN_S = [1, 1, 0]
ALL_OUTS = [[0, 0, 2], [0, 1, 1], [0, 2, 0], [1, 0, 1], [1, 1, 0], [2, 0, 0]]
REF_PROBS = [0.1078944477, 0.0847242443, 0.1418331899, 0.1648813153, 0.4408338592, 0.0598329437]
SHOTS = 20000
SEED = 9107

def evaluate(backend=None, adapter_path=None):
    be = get_backend(backend, adapter_path)
    probs = np.array([be.run_dv_loqc(N_MODES, COMPONENTS, IN_S, os_) for os_ in ALL_OUTS], dtype=float)
    assert abs(float(np.sum(probs)) - 1.0) < 1e-5, f"Boson sampling sector sum != 1: {np.sum(probs)}"
    probs = np.clip(probs, 0.0, 1.0); probs /= np.sum(probs)
    counts = np.random.default_rng(SEED).multinomial(SHOTS, probs)
    ref_p = np.array(REF_PROBS, dtype=float)
    exp_c = ref_p * SHOTS
    mask = exp_c >= 5.0
    chi2_red = float(np.sum(((counts[mask] - exp_c[mask]) ** 2) / exp_c[mask]) / max(int(np.sum(mask)) - 1, 1))
    assert chi2_red < 3.5, f"Boson sampling chi2/dof failed: {chi2_red:.3f}"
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
