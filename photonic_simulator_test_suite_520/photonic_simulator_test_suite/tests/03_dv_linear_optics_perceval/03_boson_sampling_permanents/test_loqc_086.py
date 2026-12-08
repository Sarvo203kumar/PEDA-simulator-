"""
Test ID: LOQC_086
Domain: Discrete-Variable Linear Optics — Quandela Perceval / Boson Sampling / LOQC
Subdomain: boson_sampling_permanents
Description: Boson Sampling 4-mode Haar-random unitary with 3 photons [1, 1, 1, 0] -> [2, 0, 1, 0].
"""
import os
import sys
import numpy as np

ROOT_DIR = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", "..", ".."))
if ROOT_DIR not in sys.path:
    sys.path.insert(0, ROOT_DIR)

from simulator_adapter import get_backend

TEST_ID = 'LOQC_086'
DOMAIN = "dv_loqc"
SUBDOMAIN = 'boson_sampling_permanents'
N_MODES = 4
COMPONENTS = [('Unitary', [[[0.4049333553, 0.110136622, -0.4099432657, -0.428486614], [-0.1319014072, 0.5240904079, -0.4099752648, 0.066982638], [-0.0986695281, 0.1871085814, 0.4822966884, 0.2469989693], [-0.2907322924, -0.183216039, -0.3465982308, 0.5207508451]], [[-0.378559184, -0.0503447155, -0.199383204, -0.5353964275], [0.2848820722, 0.5344010198, 0.3899930447, -0.1285614705], [-0.6886488574, 0.372270881, 0.1094244297, -0.1919363254], [-0.1602122193, -0.4668155755, 0.3275735478, -0.3737722234]]], [0, 1, 2, 3])]
INPUT_STATE = [1, 1, 1, 0]
OUTPUT_STATE = [2, 0, 1, 0]
EXPECTED = 0.0132952291
RTOL = 1e-4
ATOL = 1e-6


def evaluate(backend=None):
    be = get_backend(backend)
    return float(be.run_dv_loqc(N_MODES, COMPONENTS, INPUT_STATE, OUTPUT_STATE))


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
