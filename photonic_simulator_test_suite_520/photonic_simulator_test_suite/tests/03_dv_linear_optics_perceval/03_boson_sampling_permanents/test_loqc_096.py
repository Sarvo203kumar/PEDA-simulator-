"""
Test ID: LOQC_096
Domain: Discrete-Variable Linear Optics — Quandela Perceval / Boson Sampling / LOQC
Subdomain: boson_sampling_permanents
Description: Boson Sampling 5-mode Haar-random unitary with 3 photons [1, 1, 1, 0, 0] -> [0, 0, 1, 1, 1].
"""
import os
import sys
import numpy as np

ROOT_DIR = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", "..", ".."))
if ROOT_DIR not in sys.path:
    sys.path.insert(0, ROOT_DIR)

from simulator_adapter import get_backend

TEST_ID = 'LOQC_096'
DOMAIN = "dv_loqc"
SUBDOMAIN = 'boson_sampling_permanents'
N_MODES = 5
COMPONENTS = [('Unitary', [[[-0.0296762542, -0.1816254129, -0.0481518718, -0.3573480867, 0.3904142579], [0.1661556998, 0.1280405121, 0.4599476698, 0.1455632832, 0.1456642273], [0.1018955561, -0.2978281358, 0.0360661959, -0.2830457949, -0.3493059691], [-0.4517072647, -0.1245764218, 0.0836811496, 0.2425442514, 0.4220091976], [-0.1097809515, -0.2610397204, 0.0486742898, 0.5338903312, -0.3041481769]], [[-0.4503000763, 0.1264556137, 0.6815266301, -0.0120443876, 0.017526638], [-0.3037457347, -0.7331719136, -0.0038300593, -0.2643942099, 0.048143758], [0.5294810225, -0.4371869578, 0.4159133904, 0.219785436, -0.0686525248], [0.4116431555, -0.0439006394, 0.1020376388, -0.0777191946, 0.590499741], [0.014342875, 0.1779422332, 0.35716691, -0.5502153008, -0.2787794575]]], [0, 1, 2, 3, 4])]
INPUT_STATE = [1, 1, 1, 0, 0]
OUTPUT_STATE = [0, 0, 1, 1, 1]
EXPECTED = 0.0231308000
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
