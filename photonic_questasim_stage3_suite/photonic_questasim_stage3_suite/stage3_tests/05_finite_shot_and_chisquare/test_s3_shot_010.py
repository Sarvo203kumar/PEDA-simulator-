"""
Stage 3 Test ID : S3_SHOT_010
Pillar          : finite_shots
Domain          : dv_loqc
Scale / Tag     : shot_loqc_4m_2p_chi2_5
Sim Calls       : 10
Description     : 4-mode 2-photon Boson Sampling 20,000-shot Pearson chi-square & TVD check.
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

TEST_ID = 'S3_SHOT_010'
PILLAR = 'finite_shots'
DOMAIN = 'dv_loqc'
SCALE_TAG = 'shot_loqc_4m_2p_chi2_5'
SIM_CALLS = 10
EXPECTED = 0.0100361662
RTOL = 0.001
ATOL = 1e-05

N_MODES = 4
COMPONENTS = [('Unitary', [[[-0.5976391984, -0.4248782224, 0.511129426, -0.1579336813], [0.1653747924, -0.592700692, 0.223427959, 0.3985229773], [-0.1100161609, -0.3915013127, -0.5526331257, -0.0319131978], [0.0537634558, 0.0119361688, 0.341598604, -0.3412455418]], [[-0.2772171807, 0.1143225626, -0.2904455716, 0.042800738], [0.4249066121, 0.2643812175, 0.4026596803, 0.0062109734], [-0.1723504327, 0.0896979373, -0.0591189591, -0.6978222551], [0.5598078561, -0.4730283707, -0.1294031671, -0.4581954144]]], [0, 1, 2, 3])]
IN_S = [1, 1, 0, 0]
ALL_OUTS = [[0, 0, 0, 2], [0, 0, 1, 1], [0, 0, 2, 0], [0, 1, 0, 1], [0, 1, 1, 0], [0, 2, 0, 0], [1, 0, 0, 1], [1, 0, 1, 0], [1, 1, 0, 0], [2, 0, 0, 0]]
REF_PROBS = [0.1416270315, 0.0507614303, 0.0134889227, 0.1532110285, 0.00621732, 0.1751267673, 0.0529471348, 0.1191706295, 0.1194041064, 0.1680456291]
SHOTS = 20000
SEED = 9110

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
