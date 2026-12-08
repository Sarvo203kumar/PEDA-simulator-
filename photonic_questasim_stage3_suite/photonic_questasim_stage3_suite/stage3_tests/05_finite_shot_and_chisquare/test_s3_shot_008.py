"""
Stage 3 Test ID : S3_SHOT_008
Pillar          : finite_shots
Domain          : dv_loqc
Scale / Tag     : shot_loqc_3m_3p_chi2_3
Sim Calls       : 10
Description     : 3-mode 3-photon Boson Sampling 20,000-shot Pearson chi-square & TVD check.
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

TEST_ID = 'S3_SHOT_008'
PILLAR = 'finite_shots'
DOMAIN = 'dv_loqc'
SCALE_TAG = 'shot_loqc_3m_3p_chi2_3'
SIM_CALLS = 10
EXPECTED = 0.0082184361
RTOL = 0.001
ATOL = 1e-05

N_MODES = 3
COMPONENTS = [('Unitary', [[[0.0383391445, 0.1174466288, 0.5461771542], [-0.4140126139, 0.6222854213, 0.113675214], [0.0795686034, 0.3895630367, -0.39609739]], [[-0.6517819174, -0.2370296188, 0.4532374736], [0.079919493, 0.624675007, 0.1783994562], [-0.6241680139, -0.0283880208, -0.5427934654]]], [0, 1, 2])]
IN_S = [1, 1, 1]
ALL_OUTS = [[0, 0, 3], [0, 1, 2], [0, 2, 1], [0, 3, 0], [1, 0, 2], [1, 1, 1], [1, 2, 0], [2, 0, 1], [2, 1, 0], [3, 0, 0]]
REF_PROBS = [0.1636386228, 0.1097974134, 0.1589248119, 0.0371126487, 0.0153919925, 0.0441370422, 0.0916833103, 0.0556434656, 0.233511354, 0.0901593386]
SHOTS = 20000
SEED = 9108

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
