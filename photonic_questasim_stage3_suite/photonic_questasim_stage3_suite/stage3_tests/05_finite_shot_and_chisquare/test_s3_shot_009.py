"""
Stage 3 Test ID : S3_SHOT_009
Pillar          : finite_shots
Domain          : dv_loqc
Scale / Tag     : shot_loqc_4m_2p_chi2_4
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

TEST_ID = 'S3_SHOT_009'
PILLAR = 'finite_shots'
DOMAIN = 'dv_loqc'
SCALE_TAG = 'shot_loqc_4m_2p_chi2_4'
SIM_CALLS = 10
EXPECTED = 0.0097980454
RTOL = 0.001
ATOL = 1e-05

N_MODES = 4
COMPONENTS = [('Unitary', [[[0.4151115073, 0.5077846787, 0.1198479026, -0.0920583276], [-0.1033466878, 0.2874630172, -0.2550930693, 0.5994699575], [0.5527302766, -0.2552370734, 0.1123150102, -0.0968210735], [0.2272623929, -0.010361529, 0.0148600912, -0.0383783155]], [[-0.0158401084, -0.7242275954, -0.1272793612, -0.0777325309], [-0.6550507542, 0.0648349316, -0.0166489101, -0.2206253086], [-0.0587143833, 0.2512562841, -0.0131212349, -0.7352584784], [-0.1644784674, -0.0492697708, 0.9439698796, 0.161216984]]], [0, 1, 2, 3])]
IN_S = [1, 1, 0, 0]
ALL_OUTS = [[0, 0, 0, 2], [0, 0, 1, 1], [0, 0, 2, 0], [0, 1, 0, 1], [0, 1, 1, 0], [0, 2, 0, 0], [1, 0, 0, 1], [1, 0, 1, 0], [1, 1, 0, 0], [2, 0, 0, 0]]
REF_PROBS = [0.0003989957, 0.0058901669, 0.0792636328, 0.0024333096, 0.1507343941, 0.0763783346, 0.0721147652, 0.1220819949, 0.2206862101, 0.2700181961]
SHOTS = 20000
SEED = 9109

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
