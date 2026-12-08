"""
Test ID: LOQC_077
Domain: Discrete-Variable Linear Optics — Quandela Perceval / Boson Sampling / LOQC
Subdomain: boson_sampling_permanents
Description: Boson Sampling 3-mode Haar-random unitary with 2 photons [1, 1, 0] -> [0, 1, 1].
"""
import os
import sys
import numpy as np

ROOT_DIR = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", "..", ".."))
if ROOT_DIR not in sys.path:
    sys.path.insert(0, ROOT_DIR)

from simulator_adapter import get_backend

TEST_ID = 'LOQC_077'
DOMAIN = "dv_loqc"
SUBDOMAIN = 'boson_sampling_permanents'
N_MODES = 3
COMPONENTS = [('Unitary', [[[0.1213143017, -0.6743493036, 0.0983566423], [-0.0162507556, -0.1764547457, 0.3233772581], [-0.3431224438, -0.6503350478, 0.0980619755]], [[0.5295371403, -0.0901961549, 0.4819926333], [0.3915154177, -0.2871524973, -0.7926448799], [-0.6584769066, -0.0242726582, -0.124636129]]], [0, 1, 2])]
INPUT_STATE = [1, 1, 0]
OUTPUT_STATE = [0, 1, 1]
EXPECTED = 0.0133253061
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
