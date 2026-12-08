"""
Stage 2 Test ID : S2_SVA_014
Pillar          : invariants
Domain          : dv_loqc
Scale / Tag     : loqc_sum1_2m_3p
Description     : DV LOQC exhaustive Fock-sector probability conservation sum(P) = 1.0 (2 modes, 3 photons, 4 states).
"""
import math
import os
import sys
import time
import numpy as np

ROOT_DIR = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", ".."))
if ROOT_DIR not in sys.path:
    sys.path.insert(0, ROOT_DIR)

from stage2_adapter_loader import get_backend

TEST_ID = 'S2_SVA_014'
PILLAR = 'invariants'
DOMAIN = 'dv_loqc'
SCALE_TAG = 'loqc_sum1_2m_3p'
EXPECTED = 1.0000000003
RTOL = 1e-05
ATOL = 1e-06

N_MODES = 2
COMPONENTS = [('Unitary', [[[0.5818363619, 0.6622600644], [-0.6995082306, 0.5339255914]], [[0.3351456118, -0.3324988332], [-0.2446060144, -0.4071604057]]], [0, 1])]
INPUT_STATE = [2, 1]
ALL_OUTPUTS = [[0, 3], [1, 2], [2, 1], [3, 0]]

def evaluate(backend=None, adapter_path=None):
    be = get_backend(backend, adapter_path)
    total = 0.0
    for out_s in ALL_OUTPUTS:
        p = be.run_dv_loqc(N_MODES, COMPONENTS, INPUT_STATE, out_s)
        assert p >= -1e-12, f"Negative probability {p} for {out_s}"
        total += p
    return float(total)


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
